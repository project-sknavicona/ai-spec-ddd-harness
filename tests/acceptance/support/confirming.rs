//! 審査・承認のコマンドを動かす例の案件。一時フォルダーの git のリポジトリに置く。
//!
//! 人の端末かの確認は、はいと答える関数に差し替える。判定は、フォルダーを観測した値と確認の記録を渡して、verdict を呼ぶ。
//! 記録の日時は秒までなので、続けて行うと同じ日時になる。日時の前後が要るテストは、[`Confirming::signed`] か [`Confirming::date`] を使う。

use std::io::Cursor;

use sdh::attestation::application::receipts::current_receipt;
use sdh::attestation::domain::acceptance_id::AcceptanceId;
use sdh::attestation::domain::outcome::AcceptanceResult;
use sdh::attestation::domain::receipt::Receipt;
use sdh::attestation::infrastructure::receipt_files;
use sdh::confirmation::application::judging::Judging;
use sdh::confirmation::application::project::ConfirmedProject;
use sdh::confirmation::domain::resolution::{Resolution, ResolutionRecords};
use sdh::confirmation::domain::signoff::{SignedBy, Signoff};
use sdh::confirmation::infrastructure::record_files::RecordFiles;
use sdh::confirmation::presentation::console::Console;
use sdh::confirmation::presentation::{accept, delegate, panel, resolve, restart, review, sign, undo};
use sdh::foundation::infrastructure::git;
use sdh::specification::application::bundles;
use sdh::specification::application::load::{LoadedSpec, load};
use sdh::specification::domain::bundle::{BundleName, Stage, bundle_names};
use sdh::verdict::application::judge::judge;
use sdh::verdict::application::{decision_points, impact};
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffState, SignoffStatus};
use sdh::verdict::domain::decision_point::DecisionPoint;
use sdh::verdict::domain::impact::Impact;
use sdh::verdict::domain::impact::origin::ImpactOrigin;
use sdh::verdict::domain::input::JudgeInput;
use sdh::verdict::domain::report::Report;

use super::judging::input_on_disk;
use super::spec_project::{SpecProject, real_ids};
use super::{Output, Workspace, strings};

pub const VERSION: &str = "0.9.19";
/// 例の案件を書いてコミットした人。
pub const AUTHOR: &str = "dev@example.com";
/// 書いた人以外の、承認する人。
pub const APPROVER: &str = "reviewer@example.com";

/// 要判断事項の理由を聞かれたときに答える、十分な数の行。
pub fn reasons() -> String {
    "理由\n".repeat(60)
}

pub fn bundle(name: &str) -> BundleName {
    BundleName::parse(name).unwrap()
}

/// フォルダーを観測した値と確認の記録を渡す、本物の判定。
pub struct DiskJudging;

impl DiskJudging {
    fn input(loaded: &LoadedSpec, today: Option<&str>) -> JudgeInput {
        let project = ConfirmedProject::new(loaded);
        JudgeInput {
            bundles: bundle_names(&loaded.spec).iter().filter_map(|name| bundles::collect(loaded, name).ok()).collect(),
            receipt: Some(current_receipt(&loaded.root)),
            signoffs: project.signoff_states(),
            signoff_methods: project.signoff_methods(),
            waivers: project.waiver_entries(),
            left_findings: project.left_findings(),
            today: today.map(str::to_string),
            ..input_on_disk(&loaded.root)
        }
    }
}

impl Judging for DiskJudging {
    fn report(&self, loaded: &LoadedSpec, today: Option<&str>) -> Report {
        judge(&DiskJudging::input(loaded, today))
    }

    fn decision_points(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Result<Vec<DecisionPoint>, String> {
        let input = DiskJudging::input(loaded, None);
        decision_points::decision_points(&input, &judge(&input), bundle)
    }

    fn impact(&self, loaded: &LoadedSpec, report: &Report, change: &str) -> Result<Impact, String> {
        impact::impact(&DiskJudging::input(loaded, None), report, ImpactOrigin::Element(change))
    }
}

/// 審査・承認のコマンドを動かす案件。
pub struct Confirming(pub Workspace);

impl Confirming {
    /// フォルダーに書き出し、[`AUTHOR`] がコミットする。
    pub fn new(project: &SpecProject) -> Confirming {
        let workspace = project.on_disk();
        workspace.init_git(AUTHOR).commit_all("仕様");
        Confirming(workspace)
    }

    /// ファイルを書き、[`AUTHOR`] がコミットする。AC の ID は `AC@` と書く。
    pub fn commit(&self, rel: &str, content: &str) {
        self.0.write(rel, real_ids(content));
        self.commit_as(AUTHOR);
    }

    /// すべての変更を、email の人がコミットする。
    pub fn commit_as(&self, email: &str) {
        self.0.git(&["config", "user.email", email]);
        self.0.commit_all("変更");
    }

    /// 書いてある文字列 1 か所を置き換える。コミットはしない。
    pub fn replace(&self, rel: &str, from: &str, to: &str) {
        let text = self.0.read(rel);
        assert_eq!(text.matches(from).count(), 1, "{rel} の {from} が 1 か所ではない");
        self.0.write(rel, text.replace(from, to));
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.0.join(rel).exists()
    }

    /// 確認の記録のファイル（受容・委任・見直しを含む）と中身。
    pub fn records(&self) -> Vec<(String, String)> {
        let dirs = ["examinations", "approvals", "panels", "reviews", "resolutions", "acceptances", "delegations", "restarts"];
        let is_record = |f: &String| dirs.iter().any(|d| f.starts_with(&format!("spec/{d}")));
        self.0.files().into_iter().filter(is_record).map(|f| (f.clone(), self.0.read(&f))).collect()
    }

    /// who が人の端末で実行する。args の先頭はサブコマンドの名前。
    pub fn run(&self, who: &str, args: &[&str], stdin: &str) -> Output {
        self.run_where(who, args, stdin, &|| Ok(()))
    }

    /// 人の端末かの確認を check_human にして実行する。
    pub fn run_where(&self, who: &str, args: &[&str], stdin: &str, check_human: &dyn Fn() -> Result<(), String>) -> Output {
        self.0.git(&["config", "user.email", who]);
        self.call(args, stdin, check_human)
    }

    /// git の設定を変えずに実行する。git のリポジトリでない案件でも使える。
    pub fn call(&self, args: &[&str], stdin: &str, check_human: &dyn Fn() -> Result<(), String>) -> Output {
        self.call_judged(args, stdin, check_human, &DiskJudging)
    }

    /// 判定を judging に差し替えて実行する。
    pub fn call_judged(&self, args: &[&str], stdin: &str, check_human: &dyn Fn() -> Result<(), String>, judging: &dyn Judging) -> Output {
        let (name, rest) = args.split_first().unwrap();
        let rest = strings(&[&["--root", self.0.path().to_str().unwrap()], rest].concat());
        let (mut stdin, mut stdout, mut stderr) = (Cursor::new(stdin.as_bytes()), vec![], vec![]);
        let console = &mut Console { stdin: &mut stdin, stdout: &mut stdout, stderr: &mut stderr, check_human };
        let code = match *name {
            "examine" => sign::sign(SignoffKind::Examination, &rest, VERSION, judging, console),
            "approve" => sign::sign(SignoffKind::Approval, &rest, VERSION, judging, console),
            "accept" => accept::accept(&rest, judging, console),
            "undo" => undo::undo(&rest, console),
            "restart" => restart::restart(&rest, console),
            "delegate" => delegate::delegate(&rest, console),
            "resolve" => resolve::resolve(&rest, judging, console),
            "review" => review::review(&rest, VERSION, console),
            "panel" => panel::panel(&rest, VERSION, judging, console),
            _ => panic!("{name} は確認のコマンドではない"),
        };
        let text = |bytes| String::from_utf8(bytes).unwrap();
        let output = Output { code, stdout: text(stdout), stderr: text(stderr) };
        println!("実際: {args:?} 終了コード={code}\n{}{}", output.stdout, output.stderr);
        output
    }

    /// 読み込んだ仕様と記録で、値を求める。
    pub fn with<T>(&self, ask: impl FnOnce(&ConfirmedProject) -> T) -> T {
        let loaded = load(self.0.path()).unwrap_or_else(|_| panic!("spec/ がありません"));
        ask(&ConfirmedProject::new(&loaded))
    }

    pub fn state(&self, name: &str) -> SignoffState {
        let state = self.with(|p| p.evaluate(&bundle(name)).to_state(&bundle(name)));
        println!("実際: {name} の状態={state:?}");
        state
    }

    /// 状態が有効か。
    pub fn is_valid(&self, name: &str) -> bool {
        self.state(name).status == SignoffStatus::Valid
    }

    /// 見直しの後に確認した回数。
    pub fn rounds(&self, stage: Stage) -> i64 {
        let used = self.with(|p| p.rounds_used(stage));
        println!("実際: {} の回数={used}", stage.name());
        used
    }

    /// 工程ごとの確認の回数。
    pub fn all_rounds(&self) -> [i64; 5] {
        [Stage::Field, Stage::Strategy, Stage::Model, Stage::Feature, Stage::Verify].map(|stage| self.rounds(stage))
    }

    /// 今の内容を確認した記録を、日時と人を決めて用意する。
    pub fn signed(&self, kind: SignoffKind, name: &str, by: &str, at: &str) -> Signoff {
        let name = bundle(name);
        let record = self.with(|p| {
            let signed = SignedBy { by: by.into(), at: at.into(), tool_version: VERSION.into() };
            Signoff::new(kind, &name, &signed, p.snapshot(&name).unwrap(), p.next_round(name.stage()))
        });
        self.save(&record);
        record
    }

    pub fn save(&self, record: &Signoff) {
        self.files().save_signoff(&bundle(&record.bundle), record).unwrap();
    }

    pub fn files(&self) -> RecordFiles {
        RecordFiles::new(self.0.path())
    }

    /// 工程成果物を、工程の順に、それぞれの工程の種類で確認した記録を用意する。日時は 2026-01-01 の 1 時・2 時…にする。
    pub fn confirmed(&self, names: &[&str]) -> &Confirming {
        for (i, name) in names.iter().enumerate() {
            self.signed(own_kind(name), name, APPROVER, &format!("2026-01-01T0{}:00:00Z", i + 1));
        }
        self
    }

    /// 記録の日時を書き換える。
    pub fn date(&self, rel: &str, at: &str) {
        let text = self.0.read(rel);
        let lines = text.lines().map(|line| if line.starts_with("at: ") { format!("at: \"{at}\"\n") } else { format!("{line}\n") });
        self.0.write(rel, lines.collect::<String>());
    }

    /// 要判断事項。
    pub fn points(&self, name: &str) -> Vec<DecisionPoint> {
        self.with(|p| DiskJudging.decision_points(p.loaded, &bundle(name)).unwrap())
    }

    /// 今残っている要判断事項のすべてに、そのままでよいとした前の対処を用意する。
    pub fn settle(&self, names: &[&str]) -> &Confirming {
        for name in names {
            let points = self.points(name);
            if !points.is_empty() {
                let accepted = |p: &DecisionPoint| Resolution::accepted(&p.key, &p.title, "前の理由", APPROVER, "2025-12-01T00:00:00Z", "approve");
                let mut records = ResolutionRecords::empty(&bundle(name));
                records.add(&bundle(name), points.iter().map(accepted).collect());
                self.files().save_resolutions(&bundle(name), &records).unwrap();
            }
        }
        self
    }

    /// 今のコミットの受領証を用意する。受入基準の番号（`0001-01` の形）と結果。
    pub fn receipt(&self, results: &[(&str, &str)], dirty: bool) {
        let result = |(id, name): &(&str, &str)| (AcceptanceId::new(&real_ids(&format!("AC@{id}"))), AcceptanceResult::from_name(name));
        let commit = git::head(self.0.path());
        let receipt = Receipt { commit, dirty, command: strings(&["cargo", "test"]), results: results.iter().map(result).collect(), ..Receipt::default() };
        println!("実際: 受領証={}", receipt_files::save(self.0.path(), &receipt).unwrap());
    }

    /// 工程成果物の AI レビューを記録する。findings は、先頭のレビュアーの指摘（YAML の 1 行の書き方）。
    pub fn reviewed(&self, name: &str, findings: &str) -> Output {
        self.0.write(".git/review.yaml", review_input(name, findings));
        let from = self.0.join(".git/review.yaml");
        self.run(AUTHOR, &["review", "--from", from.to_str().unwrap(), name], "")
    }

    /// 票のファイルを書いて、合議にかける。
    pub fn panel(&self, name: &str, votes: &str) -> Output {
        self.0.write(".git/votes.yaml", votes);
        let from = self.0.join(".git/votes.yaml");
        self.run(AUTHOR, &["panel", "--from", from.to_str().unwrap(), name], "")
    }

    /// 案件のすべての要判断事項に理由を書いた票。賛成が approvals 票。
    pub fn votes(&self, name: &str, approvals: usize) -> String {
        let items: String = self.points(name).iter().map(|p| format!("  - {{ key: \"{}\", reason: 理由 }}\n", p.key)).collect();
        let items = if items.is_empty() { items } else { format!("items:\n{items}") };
        votes(approvals) + &items
    }
}

pub fn own_kind(name: &str) -> SignoffKind {
    if matches!(name, "field" | "strategy") { SignoffKind::Examination } else { SignoffKind::Approval }
}

/// 工程成果物に要るレビュアー。
pub fn reviewers(name: &str) -> &'static [&'static str] {
    match name.split(':').next().unwrap() {
        "model" => &["spec-reviewer", "domain-reviewer", "flow-reviewer"],
        "feature" => &["spec-reviewer", "domain-reviewer"],
        "verify" => &["code-reviewer", "domain-reviewer"],
        _ => &["spec-reviewer"],
    }
}

/// 要るレビュアーがそろった、AI レビューの結果。findings は、先頭のレビュアーの指摘。
pub fn review_input(name: &str, findings: &str) -> String {
    let one = |(i, reviewer): (usize, &&str)| format!("  - {{ reviewer: {reviewer}, findings: [{}] }}\n", if i == 0 { findings } else { "" });
    format!("reviews:\n{}", reviewers(name).iter().enumerate().map(one).collect::<String>())
}

/// 5 票。先頭から approvals 票が賛成。
pub fn votes(approvals: usize) -> String {
    let one = |(i, stance): (usize, &str)| {
        let vote = if i < approvals { "approve" } else { "reject" };
        format!("  - {{ panelist: p{i}, stance: {stance}, vote: {vote}, reason: 票の理由{i} }}\n")
    };
    format!("votes:\n{}", ["advocate", "advocate", "neutral", "skeptic", "skeptic"].into_iter().enumerate().map(one).collect::<String>())
}

/// 記録の YAML の、最上位のキー。書いた順。
pub fn top_keys(yaml: &str) -> Vec<&str> {
    yaml.lines().filter(|l| !l.starts_with([' ', '-'])).filter_map(|l| l.split_once(':')).map(|(key, _)| key).collect()
}

/// 最後の行。
pub fn last_line(text: &str) -> &str {
    text.lines().last().unwrap_or_default()
}

pub const MODEL: &str = "spec/contexts/main/model.yaml";
pub const FEATURE: &str = "spec/features/FEAT-0001.yaml";

/// 五つの工程の内容がそろい、エラーの無い案件。field には要判断事項が無い。
pub fn full_project() -> SpecProject {
    SpecProject::new()
        .with(
            "spec/field.yaml",
            "format: sdh/field@1\ncontexts: [main]\nlaws: [builtin/*, project/*]\nexternal_contracts: []\ncode:\n  include: [src/**]\n  readers:\n    - { lang: go, by: telescope }\n  contexts:\n    - { match: \"src/main/domain/**\", context: main, layer: domain }\n",
        )
        .with("spec/flows/FLOW-0001.yaml", "format: sdh/flow@1\nid: FLOW-0001\ntitle: t\ncarries: Money\nsteps: [{ context: main }]\n")
        .with(MODEL, "format: sdh/model@1\ncontext: main\naggregates:\n  - { name: Loan }\nvalue_objects:\n  - { name: Money }\n")
        .with("spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\ntitle: 延滞\nas: 司書\nwant: 一覧で見たい\nso_that: 漏れを防げる\n")
        .with("spec/observations/OBS-0001.yaml", "format: sdh/observation@1\nid: OBS-0001\ntitle: 問い合わせ\nsource: 窓口\n")
        .touching("{ elements: [Loan] }")
}

/// 要判断事項 F6 と F8 が残る field.yaml を持つ [`full_project`]。
pub fn undecided_field() -> SpecProject {
    full_project().replacing("spec/field.yaml", "external_contracts: []\n", "out_of_field: [{ item: 決済, reason: r }]\n")
}

/// 要判断事項が 1 件（M4：同じ理由でまとめて決めた不変条件）残る model.yaml。
pub const UNDECIDED_MODEL: &str = "format: sdh/model@1
context: main
aggregates:
  - name: Loan
    invariants:
      - { id: INV-0001, statement: 返却日は貸出日より後, rationale: 旧版と同じ }
      - { id: INV-0002, statement: 延長は 1 回まで, rationale: 旧版と同じ }
      - { id: INV-0003, statement: 貸出は 5 冊まで, rationale: 旧版と同じ }
value_objects:
  - { name: Money }
";

/// 変更要求の YAML。
pub fn change(id: &str, affects: &str, extra: &str) -> String {
    format!("format: sdh/change@1\nid: {id}\ntitle: t\nsources: [OBS-0001]\nkind: modify\ncause: correction\naffects: [{affects}]\nrationale: r\n{extra}")
}
