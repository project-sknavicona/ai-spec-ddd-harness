//! 人の審査・承認の手続き：確認してよいかを調べ、差分のもとを選び、記録を書く。
//! 質問と表示は presentation の `sign` にある。

use std::collections::{BTreeMap, BTreeSet};

use super::project::ConfirmedProject;
use super::refusal::Refusal;
use crate::confirmation::domain::resolution::Resolution;
use crate::confirmation::domain::same_person::SamePerson;
use crate::confirmation::domain::signoff::{RecordedFile, SignedBy, Signoff, kind_of_stage, sorted_by_path};
use crate::confirmation::domain::solo::{Method, is_trusted, policy};
use crate::foundation::infrastructure::git;
use crate::specification::application::bundles;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::confirmed::SignoffKind;

/// 確認してよいと分かった、1 回の確認。
#[derive(Debug, Clone)]
pub struct Signing {
    pub bundle: BundleName,
    pub kind: SignoffKind,
    /// 承認の工程を、書いた本人の審査で通すか
    pub is_solo: bool,
    /// まとめて確認する前の工程と、その記録の種類。工程の順
    pub fold: Vec<(Stage, SignoffKind)>,
    /// 確認する人
    pub who: String,
    /// 確認するファイル。まとめる前の工程のものを含む。パスの順
    pub files: Vec<String>,
}

/// 書いた記録。
pub struct SavedSigning {
    /// 書いた順のパス
    pub paths: Vec<String>,
    /// 見直しの後、何回目の確認か。変更要求では None
    pub round: Option<i64>,
}

/// 記録する内容のハッシュ値。
pub struct SigningSnapshot {
    /// まとめる前の工程ごとの内容。工程の順
    fold: Vec<Vec<RecordedFile>>,
    own: Vec<RecordedFile>,
}

impl Signing {
    /// まとめる前の工程。
    pub fn folded_stages(&self) -> Vec<Stage> {
        self.fold.iter().map(|(stage, _)| *stage).collect()
    }

    /// 1 回の確認に入る工程成果物。まとめる前の工程が先。
    pub fn bundles(&self) -> Vec<BundleName> {
        self.fold.iter().map(|(stage, _)| BundleName::of_stage(*stage)).chain([self.bundle.clone()]).collect()
    }
}

impl ConfirmedProject<'_> {
    /// 確認してよいかを、判定の結果が要らない範囲で調べる。
    pub fn start_signing(&self, kind: SignoffKind, bundle: &BundleName) -> Result<Signing, Refusal> {
        let method = self.method(bundle);
        self.refuse_wrong_kind(kind, bundle, &method)?;
        self.refuse_repeat(kind, bundle)?;
        let is_solo = kind != kind_of_stage(bundle.stage());
        if let (true, Method::ApprovalNeeded(reasons)) = (is_solo, &method) {
            let text = format!(
                "工程成果物 {bundle} は承認で確認します（sdh approve {bundle}）。一人で通す条件（spec/harness.yaml の review.solo）を満たしていません"
            );
            return Err(Refusal::not_allowed(text).with_items(reasons));
        }
        let fold = self.folded_kinds(kind, bundle)?;
        let mut files = bundles::collect(self.loaded, bundle).map_err(Refusal::unusable)?.files;
        files.extend(fold.iter().flat_map(|(stage, _)| self.files_of(&BundleName::of_stage(*stage))));
        let files: Vec<String> = files.into_iter().collect::<BTreeSet<_>>().into_iter().collect();
        let who = git::user_email(&self.loaded.root);
        if who.is_empty() {
            return Err(Refusal::unusable("確認した人が分かりません。git config user.email を設定してください"));
        }
        if is_solo {
            self.refuse_untrusted(bundle, &who)?;
        }
        if kind == SignoffKind::Approval {
            self.refuse_author(&files, &who)?;
        }
        self.check_verify_receipt(bundle)?;
        Ok(Signing { bundle: bundle.clone(), kind, is_solo, fold, who, files })
    }

    /// 工程に合わない種類の確認を拒否する。承認の工程の審査は、一人で通す条件の記載があるときだけ受け付ける。
    fn refuse_wrong_kind(&self, kind: SignoffKind, bundle: &BundleName, method: &Method) -> Result<(), Refusal> {
        let own = kind_of_stage(bundle.stage());
        let may_be_solo = kind == SignoffKind::Examination && matches!(method, Method::Solo | Method::ApprovalNeeded(_));
        if kind == own || may_be_solo {
            return Ok(());
        }
        Err(Refusal::unusable(format!("工程成果物 {bundle} は{}で確認します（sdh {} {bundle}）", own.text(), own.command())))
    }

    /// 同じ種類の確認が有効なら、確認し直さない（INV-0607-NO-REPEAT）。記録し直すと、内容が同じなのに回数だけが増えるため。
    fn refuse_repeat(&self, kind: SignoffKind, bundle: &BundleName) -> Result<(), Refusal> {
        let current = self.evaluate(bundle);
        if !current.is_valid() || current.kind != kind {
            return Ok(());
        }
        let when = current.record.map(|r| format!("（{}・{}）", day_of(&r.at), r.by)).unwrap_or_default();
        Err(Refusal::not_allowed(format!(
            "工程成果物 {bundle} の{}は有効です{when}。記録の後に内容が変わっていないので、確認し直すことはありません（sdh status）",
            kind.text()
        )))
    }

    /// まとめる前の工程と、その記録の種類。審査の工程は審査、承認の工程は今の確認と同じ種類にする。
    fn folded_kinds(&self, kind: SignoffKind, bundle: &BundleName) -> Result<Vec<(Stage, SignoffKind)>, Refusal> {
        let fold = self.plan_fold(bundle.stage()).map_err(|first| {
            let state = self.evaluate(&BundleName::of_stage(first));
            Refusal::not_allowed(format!(
                "前の工程 {} の{}が有効ではありません。先に確認してください（sdh status）",
                first.name(),
                state.kind.text()
            ))
        })?;
        let kind_for = |stage: Stage| {
            let is_examined = kind_of_stage(stage) == SignoffKind::Examination;
            if is_examined || (kind == SignoffKind::Examination && self.method(&BundleName::of_stage(stage)) == Method::Solo) {
                Ok((stage, SignoffKind::Examination))
            } else if kind == SignoffKind::Approval {
                Ok((stage, SignoffKind::Approval))
            } else {
                Err(Refusal::not_allowed(format!(
                    "前の工程 {} は承認が要るので、一人で通す確認にはまとめられません。書いた人以外の承認を受けてください（sdh approve {bundle}）",
                    stage.name()
                )))
            }
        };
        fold.into_iter().map(kind_for).collect()
    }

    /// 一人で通せるのは、信頼する作者で、AI レビューの記録に問題が無いときだけにする。
    fn refuse_untrusted(&self, bundle: &BundleName, who: &str) -> Result<(), Refusal> {
        if !policy(&self.loaded.spec).is_some_and(|solo| is_trusted(solo, who)) {
            return Err(Refusal::not_allowed(format!(
                "{who} は、信頼する作者の一覧（spec/harness.yaml の review.solo.trusted）に入っていません。書いた人以外の承認を受けてください（sdh approve {bundle}）"
            )));
        }
        let problems = self.review_problems(bundle);
        if problems.is_empty() {
            return Ok(());
        }
        Err(Refusal::not_ready(format!("{bundle} を一人で通すには、AI レビューの記録が要ります")).with_items(&problems))
    }

    /// 書いた人の承認と、コミットしていない内容の承認を拒否する（INV-0602-NOT-SELF）。
    fn refuse_author(&self, files: &[String], who: &str) -> Result<(), Refusal> {
        let root = &self.loaded.root;
        for file in files {
            if git::is_dirty(root, file) {
                return Err(Refusal::not_allowed(format!("{file} にコミットしていない変更があります。書いた人以外が、コミットした内容を承認します")));
            }
            if SamePerson::wrote(&git::last_author(root, file), who) {
                return Err(Refusal::not_allowed(format!("{file} を最後に書いたのはあなた（{who}）です。承認は書いた人以外しかできません")));
            }
        }
        Ok(())
    }

    /// 記録する内容のハッシュ値を求める。
    pub fn signing_snapshot(&self, signing: &Signing) -> Result<SigningSnapshot, Refusal> {
        let own = self.snapshot(&signing.bundle).map_err(Refusal::unusable)?;
        let fold = signing.fold.iter().map(|(stage, _)| self.snapshot(&BundleName::of_stage(*stage))).collect::<Result<_, _>>();
        Ok(SigningSnapshot { fold: fold.map_err(Refusal::unusable)?, own })
    }

    /// 差分のもとにする、前回の確認のファイル。前回の記録が無ければ空。同じファイルが重なれば、先のものを使う。
    pub fn previous_files(&self, signing: &Signing) -> Vec<RecordedFile> {
        if !signing.fold.is_empty() {
            let records = signing.bundles().into_iter().filter_map(|bundle| self.latest_signoff(&bundle));
            return first_of_each_path(records.flat_map(|record| record.files));
        }
        let bundle = &signing.bundle;
        let record = |kind| self.records.signoff(kind, bundle).ok().flatten();
        // 承認の工程には、審査と承認のどちらの記録もあり得る。同じ種類の記録が無ければ、もう一方と比較する
        let other = match signing.kind {
            SignoffKind::Approval => Some(SignoffKind::Examination),
            SignoffKind::Examination if signing.is_solo => Some(SignoffKind::Approval),
            SignoffKind::Examination => None,
        };
        if let Some(record) = record(signing.kind).or_else(|| record(other?)) {
            return record.files;
        }
        // 初めての戦術設計の確認では、検査範囲と戦略設計を審査した時点と比較する
        let earlier = if bundle.stage() == Stage::Model { &[Stage::Field, Stage::Strategy][..] } else { &[] };
        let examined = |stage: &Stage| self.records.signoff(SignoffKind::Examination, &BundleName::of_stage(*stage)).ok().flatten();
        earlier.iter().filter_map(examined).flat_map(|record| record.files).collect()
    }

    /// 確認の記録と、対処の記録を書く。前の工程の記録を先に書く。
    pub fn save_signing(
        &self,
        signing: &Signing,
        snapshot: SigningSnapshot,
        signed: &SignedBy,
        answers: Vec<(BundleName, Vec<Resolution>)>,
    ) -> Result<SavedSigning, String> {
        // 書く前に、すべての回数を求める。先に書いた記録で、回数が変わらないようにするため
        let round = self.next_round(signing.bundle.stage());
        let mut paths = vec![];
        for ((stage, kind), files) in signing.fold.iter().zip(snapshot.fold) {
            let earlier = BundleName::of_stage(*stage);
            let record = Signoff::new(*kind, &earlier, signed, files, Some(self.folded_round(*stage))).folded_into(&signing.bundle);
            paths.push(self.records.save_signoff(&earlier, &record)?);
        }
        let record = Signoff::new(signing.kind, &signing.bundle, signed, sorted_by_path(snapshot.own), round);
        paths.push(self.records.save_signoff(&signing.bundle, &record)?);
        for (bundle, resolutions) in answers {
            paths.push(self.add_resolutions(&bundle, resolutions)?);
        }
        paths.extend(self.start_deadline_by_person(&signing.bundle, &signed.at)?);
        Ok(SavedSigning { paths, round: round.map(|r| r.number) })
    }

    /// 対処を記録に足し、記録のパスを返す。
    pub fn add_resolutions(&self, bundle: &BundleName, new: Vec<Resolution>) -> Result<String, String> {
        let mut records = self.records.resolutions(bundle)?;
        records.add(bundle, new);
        self.records.save_resolutions(bundle, &records)
    }
}

impl SigningSnapshot {
    /// 画面に示すファイル。まとめる前の工程があれば、合わせてパスの順に並べる。
    pub fn shown(&self) -> Vec<RecordedFile> {
        if self.fold.is_empty() {
            return self.own.clone();
        }
        sorted_by_path(first_of_each_path(self.own.iter().chain(self.fold.iter().flatten()).cloned()))
    }
}

/// 同じパスが重なれば、先のものだけを残す。
fn first_of_each_path(files: impl IntoIterator<Item = RecordedFile>) -> Vec<RecordedFile> {
    let mut by_path = BTreeMap::new();
    for file in files {
        by_path.entry(file.path.clone()).or_insert(file);
    }
    by_path.into_values().collect()
}

/// 日時の、日付の部分。
pub fn day_of(at: &str) -> String {
    at.chars().take(10).collect()
}
