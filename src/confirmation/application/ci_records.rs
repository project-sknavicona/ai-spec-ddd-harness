//! 方針 CiRecords（POL-0603-CI-RECORDS）：範囲の中で追加・変更した審査・承認の記録を、CI で検査する。
//! 合議の記録の確かめ直しは、工程の制御（フック）でも使う。
//!
//! 作者のメールアドレスは書き換えられるので、署名付きのコミットの必須化や、記録のファイルの所有者のレビューと組み合わせて使う。

use std::collections::BTreeSet;

use super::project::ConfirmedProject;
use crate::confirmation::domain::ci_record::{CiProblem, condition_change_problem, is_restored, is_solo, solo_problems};
use crate::confirmation::domain::delegation::{Delegation, DelegationRecords};
use crate::confirmation::domain::panel::{PANEL_BY, Panel};
use crate::confirmation::domain::same_person::SamePerson;
use crate::confirmation::domain::signoff::{Signoff, Stale, kind_of_stage, signoff_dir};
use crate::confirmation::infrastructure::record_files::named_file;
use crate::foundation::domain::git::{GitCommand, prefix, under};
use crate::foundation::domain::yaml_decode::from_str;
use crate::foundation::domain::yaml_write::emit;
use crate::foundation::infrastructure::{files, git};
use crate::specification::domain::bundle::{BundleName, Stage, name_in_record_file};
use crate::specification::domain::record_place::{APPROVALS_DIR, DELEGATIONS_FILE, EXAMINATIONS_DIR, PANELS_DIR};
use crate::verdict::domain::confirmed::SignoffKind;

/// 検査する範囲と、案件。
pub struct CiRecords<'a> {
    pub project: &'a ConfirmedProject<'a>,
    /// 案件のフォルダーで git を実行する関数
    pub git: &'a GitCommand<'a>,
    /// 範囲の基点。空なら全履歴
    pub base: &'a str,
    /// 範囲の先端
    pub head: &'a str,
}

impl CiRecords<'_> {
    /// 範囲の中の記録の誤り。見つかった順。
    pub fn problems(&self) -> Vec<CiProblem> {
        let files = match self.changed_records() {
            Ok(files) => files,
            Err(reason) => return vec![CiProblem { file: String::new(), message: format!("git の履歴を読めません: {reason}") }],
        };
        let problems_in = |file: String| self.problems_of(&file).into_iter().map(move |message| CiProblem { file: file.clone(), message });
        files.into_iter().flat_map(problems_in).chain(self.delegation_problems()).collect()
    }

    pub(super) fn range(&self) -> String {
        if self.base.is_empty() { self.head.to_string() } else { format!("{}..{}", self.base, self.head) }
    }

    /// 範囲の中で変わった記録。案件のルートからのパス。
    fn changed_records(&self) -> Result<Vec<String>, String> {
        // -c：マージコミットの中で変えた記録も受け取る。付けないと、マージコミットのファイルは 1 つも出ない
        // 原則の合議の記録は使えないので、置かれていれば誤りにする
        let principles_panel = named_file(PANELS_DIR, Stage::Principles.name());
        let log = (self.git)(&["log", "-c", "--format=", "--name-only", "-z", &self.range(), "--", APPROVALS_DIR, EXAMINATIONS_DIR, &principles_panel])?;
        let (prefix, mut seen) = (prefix(self.git), BTreeSet::new());
        let records = log.split(['\0', '\n']).filter_map(|path| under(&prefix, path.trim())).filter(|path| path.ends_with(".yaml"));
        Ok(records.filter(|path| seen.insert(path.to_string())).map(str::to_string).collect())
    }

    /// 記録 1 つの誤り。範囲の中で削除した記録と、取り消しで復元した記録は検査しない。
    fn problems_of(&self, file: &str) -> Vec<String> {
        let is_examination = file.starts_with(&format!("{EXAMINATIONS_DIR}/"));
        let kind = if is_examination { SignoffKind::Examination } else { SignoffKind::Approval };
        let name = name_in_record_file(file);
        if name == Stage::Principles.name() && !is_examination {
            let is_removed = !files::join(&self.project.loaded.root, file).exists();
            return if is_removed { vec![] } else { vec!["原則は人が審査で確定します。原則の承認の記録と合議の記録は使えません".into()] };
        }
        let record = match self.project.records.signoff_at(&named_file(signoff_dir(kind), &name)) {
            Ok(Some(record)) => record,
            Ok(None) => return vec![],
            Err(reason) => return vec![reason],
        };
        if self.is_restored(file) {
            return vec![];
        }
        if !record.is_of(kind, &name) {
            return vec!["記録の形（format・kind・bundle）が、保存場所と合っていません。sdh コマンド以外で書かれた疑いがあります".into()];
        }
        let bundle = BundleName::parse(&name);
        let stale = match &bundle {
            Ok(bundle) => self.project.stale_reason(bundle, &record),
            // 工程成果物の名前として読めない記録（前の版の、機能ごとの記録など）
            Err(reason) => self.project.outdated(&record).or_else(|| Some(Stale::because(reason))),
        };
        let mut problems: Vec<String> = stale.iter().map(|stale| format!("{name} の{}は有効ではありません（{}）", kind.text(), stale.reason)).collect();
        if record.by == PANEL_BY {
            if bundle.is_ok_and(|bundle| kind_of_stage(bundle.stage()) != kind) {
                let other = if kind == SignoffKind::Approval { SignoffKind::Examination } else { SignoffKind::Approval };
                problems.push(format!("{name} の AI の合議の記録は、{}の記録でなければなりません", other.text()));
            }
            let grounds = self.project.panel_record_problems(&record, Some(self.git));
            problems.extend(grounds.iter().map(|problem| format!("{name} を AI の合議で確認していますが、{problem}")));
        } else {
            problems.extend(self.person_problems(kind, bundle.ok().as_ref(), &record, file));
        }
        problems
    }

    /// 記録が、取り消しで復元した前の版か。
    /// 復元した記録は、追加したときに検査してある。内容が変わっていれば、失効として sdh status に出る。
    fn is_restored(&self, file: &str) -> bool {
        let Ok(log) = (self.git)(&["log", "--format=%H", self.head, "--", file]) else { return false };
        let blob = |commit: &str| {
            let id = (self.git)(&["rev-parse", "--verify", "-q", &format!("{commit}:./{file}")]).ok()?.trim().to_string();
            (!id.is_empty()).then_some(id)
        };
        is_restored(&log.lines().map(str::trim).filter(|commit| !commit.is_empty()).map(blob).collect::<Vec<_>>())
    }

    /// 人の記録の誤り：コミットした人、一人で通す条件、承認した内容の作者。
    fn person_problems(&self, kind: SignoffKind, bundle: Option<&BundleName>, record: &Signoff, file: &str) -> Vec<String> {
        let line = (self.git)(&["log", "-1", "--format=%H %ae", self.head, "--", file]).unwrap_or_default();
        let [commit, committer] = line.split_whitespace().collect::<Vec<_>>()[..] else {
            return vec!["記録をコミットした人を、git の履歴から読めません".into()];
        };
        let mut problems = vec![];
        if !SamePerson::is(&record.by, committer) {
            problems.push(format!("記録の by（{}）と、記録をコミットした人（{committer}）が違います", record.by));
        }
        if let Some(bundle) = bundle.filter(|bundle| is_solo(kind, bundle)) {
            problems.extend(solo_problems(&self.project.loaded.spec, bundle, &self.project.method(bundle), &record.by));
            let reviews = self.project.review_problems(bundle);
            problems.extend(reviews.iter().map(|problem| format!("{bundle} を一人で通していますが、{problem}")));
            let authors = (self.git)(&["log", "--format=%ae", &self.range(), "--", "spec/harness.yaml"]).unwrap_or_default();
            problems.extend(condition_change_problem(bundle, &record.by, &authors));
        }
        if kind == SignoffKind::Approval {
            problems.extend(record.files.iter().filter(|f| !f.is_derived()).filter_map(|f| self.self_approval(record, commit, &f.path)));
        }
        problems
    }

    /// 承認した人が、ファイルを最後に書いた人でもある誤り。作者は、記録のコミットまでの履歴で決める。
    fn self_approval(&self, record: &Signoff, commit: &str, path: &str) -> Option<String> {
        let author = (self.git)(&["log", "-1", "--format=%ae", commit, "--", path]).ok()?;
        let author = author.trim();
        (!author.is_empty() && SamePerson::is(author, &record.by))
            .then(|| format!("{path} を最後に書いた人（{author}）が、{} を承認しています。承認は書いた人以外しかできません", record.bundle))
    }
}

/// 委任（ストーリーと日時が同じもの）が、委任の記録に初めて現れたコミットの作者。履歴に無ければ None。
/// 日時の文字列だけで探すと、日時と by を写してストーリーだけを変えた委任を、人のコミットしたものとみなしてしまう。
fn first_committer(git: &GitCommand, delegation: &Delegation) -> Result<Option<String>, String> {
    let log = git(&["log", "--topo-order", "--reverse", "--format=%H %ae", "--", DELEGATIONS_FILE]).map_err(|e| format!("git の履歴を読めません: {e}"))?;
    for line in log.lines() {
        // 作者のメールアドレスが空のコミットも飛ばさない。飛ばすと、後の人が足したものとみなしてしまう
        let (commit, author) = line.split_once(' ').unwrap_or((line, ""));
        // そのコミットで記録が削除されていれば、読めない
        let Ok(text) = git(&["show", &format!("{commit}:./{DELEGATIONS_FILE}")]) else { continue };
        match from_str::<DelegationRecords>(&text) {
            Ok(records) if records.made_for(&delegation.story, &delegation.at).is_some() => return Ok(Some(author.to_string())),
            // 親のコミットを先に見ているので、ここで日時があるのは、このコミットが足したとき
            Err(reason) if text.contains(&delegation.at) => {
                return Err(format!("{commit} の {DELEGATIONS_FILE} を読めないので、委任（{}）をコミットした人を確かめられません: {reason}", delegation.at));
            }
            _ => {}
        }
    }
    Ok(None)
}

impl ConfirmedProject<'_> {
    /// 合議で書いた審査・承認の記録を、合議の票と委任から確かめ直したときの誤り。正しければ空。
    /// git を渡すと、委任をコミットした人が、任せた人かも調べる。
    pub fn panel_record_problems(&self, record: &Signoff, git: Option<&GitCommand>) -> Vec<String> {
        let file = named_file(PANELS_DIR, &record.bundle);
        let panel = match self.records.panel_at(&file) {
            Ok(Some(panel)) => panel,
            Ok(None) => return vec![format!("AI の合議の記録（{file}）がありません")],
            Err(reason) => return vec![reason],
        };
        let mut problems = panel.problems_as_ground(record);
        let delegations = match self.delegations() {
            Ok(delegations) => delegations,
            Err(reason) => {
                problems.push(reason);
                return problems;
            }
        };
        let Some(delegation) = delegations.made_for(&panel.story, &panel.delegation).or_else(|| delegations.made_at(&panel.delegation)) else {
            problems.push(format!("合議の根拠にした委任（{}）が、{DELEGATIONS_FILE} にありません", panel.delegation));
            return problems;
        };
        let confirmed_at = |bundle: &BundleName| self.latest_signoff(bundle).map(|latest| latest.at);
        problems.extend(delegation.problems_as_ground(&self.loaded.spec, &panel.story, &record.bundle, &record.at, &confirmed_at));
        // 委任を AI が書き足していないことを、最初にコミットした人で確かめる
        match git.map(|git| first_committer(git, delegation)) {
            None => {}
            Some(Err(reason)) => problems.push(reason),
            Some(Ok(None)) => problems.push(format!("委任（{}）をコミットした履歴がありません", delegation.at)),
            // 作者が空なら、by も空でも違う人とみなす
            Some(Ok(Some(first))) if !SamePerson::wrote(&first, &delegation.by) => {
                problems.push(format!("委任（{}）の by（{}）と、委任をコミットした人（{first}）が違います", delegation.at, delegation.by));
            }
            Some(Ok(Some(_))) => {}
        }
        problems
    }

    /// path の記録を sdh panel が書いたとみなせるか。合議の記録は委任から、審査・承認の記録は合議の票と委任から、委任の記録は最後のコミットと合議の記録から確かめ直す。
    /// 人の記録は偽にする。委任の記録のほかは、git を見ない。
    pub fn is_panel_record(&self, path: &str) -> bool {
        if path.starts_with(&format!("{PANELS_DIR}/")) {
            return self.records.panel_at(path).ok().flatten().is_some_and(|panel| self.is_delegated_panel(path, &panel));
        }
        if path == DELEGATIONS_FILE {
            return self.is_deadline_start_by_panel();
        }
        let is_signoff = [EXAMINATIONS_DIR, APPROVALS_DIR].iter().any(|dir| path.starts_with(&format!("{dir}/")));
        let Some(record) = is_signoff.then(|| self.records.signoff_at(path).ok().flatten()).flatten() else { return false };
        let is_own_place = named_file(signoff_dir(record.signoff_kind()), &record.bundle) == path;
        record.by == PANEL_BY && record.via.is_empty() && is_own_place && self.panel_record_problems(&record, None).is_empty()
    }

    /// 委任の記録の変更が、sdh panel が書いた期限の始まりだけか。
    /// 最後のコミットの内容に、いちばん新しい委任の confirmed_at だけが足され、その日時が、その委任を根拠に通った合議の記録と同じときだけ認める。
    fn is_deadline_start_by_panel(&self) -> bool {
        let root = &self.loaded.root;
        let committed = |file: &str| git::file_at(root, "HEAD", file).ok().flatten();
        let decoded = |content: Vec<u8>| from_str::<DelegationRecords>(&String::from_utf8_lossy(&content)).ok();
        let (Ok(current), Some(mut expected)) = (self.records.delegations(), committed(DELEGATIONS_FILE).and_then(decoded)) else { return false };
        let (Some(started), Some(latest)) = (current.latest(), expected.delegations.last_mut()) else { return false };
        if !latest.is_until_completed() || !latest.confirmed_at.is_empty() || started.confirmed_at.is_empty() {
            return false;
        }
        latest.confirmed_at = started.confirmed_at.clone();
        // 書き出す形まで同じかを見て、読むときに捨てる項目が足されていないことも確かめる
        let is_only_start = std::fs::read(files::join(root, DELEGATIONS_FILE)).is_ok_and(|content| content == emit(&expected.to_yaml()).into_bytes());
        let is_ground = |panel: &Panel| started.is_ground_of(panel) && panel.at == started.confirmed_at;
        is_only_start
            && started.last_bundles(&self.loaded.spec).iter().any(|bundle| {
                let past = committed(&bundle.record_file(PANELS_DIR)).and_then(|content| from_str::<Panel>(&String::from_utf8_lossy(&content)).ok());
                self.records.panel(bundle).ok().flatten().into_iter().chain(past).any(|panel| is_ground(&panel))
            })
    }

    /// path の記録を sdh panel が書いたか確かめるときに、YAML として読めない記録があれば、そのパスと理由。
    /// 記録そのもの、根拠の合議の記録、委任の順に調べる。読めた人の記録では、根拠を調べない。
    pub fn unreadable_record(&self, path: &str) -> Option<String> {
        let is_in = |dir: &str| path.starts_with(&format!("{dir}/"));
        let panel = |file: &str| self.records.panel_at(file).err().map(|reason| unreadable(file, &reason));
        let delegations = || self.records.delegations().err().map(|reason| unreadable(DELEGATIONS_FILE, &reason));
        if is_in(PANELS_DIR) {
            return panel(path).or_else(delegations);
        }
        if !is_in(EXAMINATIONS_DIR) && !is_in(APPROVALS_DIR) {
            return None;
        }
        match self.records.signoff_at(path) {
            Err(reason) => Some(unreadable(path, &reason)),
            Ok(Some(record)) if record.by == PANEL_BY => panel(&named_file(PANELS_DIR, &record.bundle)).or_else(delegations),
            Ok(_) => None,
        }
    }

    /// path にある合議の記録が、任されている間に書いたものか。
    fn is_delegated_panel(&self, path: &str, panel: &Panel) -> bool {
        let is_ground = |d: &Delegation| d.at == panel.delegation && d.story == panel.story && d.is_usable_at(&panel.at);
        let is_own_place = named_file(PANELS_DIR, &panel.bundle) == path;
        panel.is_of(&panel.bundle) && is_own_place && self.delegations().is_ok_and(|records| records.delegations.iter().any(is_ground))
    }
}

/// 読めない理由に、ファイルのパスを付ける。文法の誤りの理由には、もう付いている。
fn unreadable(file: &str, reason: &str) -> String {
    if reason.starts_with(file) { reason.to_string() } else { format!("{file} を読めません: {reason}") }
}
