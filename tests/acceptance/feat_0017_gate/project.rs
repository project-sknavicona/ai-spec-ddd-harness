//! フックを試す例の案件と、フックに渡す値。審査・承認の状態は、値で決めて渡す。

use std::collections::BTreeMap;
use std::path::Path;

use sdh::foundation::domain::json::{JsonValue, compact};
use sdh::foundation::domain::json_read;
use sdh::gate::application::gate_inputs::{GateInputs, MergedContent};
use sdh::gate::domain::stage_order::ConfirmedStages;
use sdh::gate::presentation::hook::hook;
use sdh::specification::application::load::LoadedSpec;
use sdh::specification::domain::bundle::{BundleName, Stage};
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffState, SignoffStatus};
use sdh::verdict::domain::finding::Finding;

use crate::support::confirming::collector;
use crate::support::spec_project::{HARNESS, feature, real_ids};
use crate::support::{Output, Workspace, strings};

pub const FIELD: &str = "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\ncode:\n  include: [src/**]\n";
const MAP: &str = "format: sdh/context-map@1\ncontexts:\n  - name: a\n";

/// field.yaml の include が src/**、機能仕様が無く、審査・承認の記録も無い案件。
pub fn plain() -> Workspace {
    let w = Workspace::empty();
    w.write("spec/harness.yaml", HARNESS).write("spec/field.yaml", FIELD).write("spec/strategic/context-map.yaml", MAP);
    w
}

/// 機能仕様が 1 つある案件。
pub fn with_feature() -> Workspace {
    let w = plain();
    w.write("spec/features/FEAT-0001.yaml", real_ids(&feature("FEAT-0001", "")));
    w
}

/// 工程 1 つの確認の状態。
#[derive(Clone, Copy)]
pub struct Confirmation {
    pub status: SignoffStatus,
    pub kind: SignoffKind,
    pub has_record: bool,
    pub rounds: i64,
}

/// 審査・承認の状態。書いていない工程は、記録が無い。
#[derive(Default)]
pub struct Confirmed(BTreeMap<&'static str, Confirmation>);

impl Confirmed {
    /// 工程の確認が有効。
    pub fn valid(self, stage: &'static str, kind: SignoffKind) -> Confirmed {
        self.with(stage, Confirmation { status: SignoffStatus::Valid, kind, has_record: true, rounds: 1 })
    }

    /// 工程を rounds 回確認した後に、確認が失効した。
    pub fn stale(self, stage: &'static str, kind: SignoffKind, rounds: i64) -> Confirmed {
        self.with(stage, Confirmation { status: SignoffStatus::Stale, kind, has_record: true, rounds })
    }

    fn with(mut self, stage: &'static str, confirmation: Confirmation) -> Confirmed {
        self.0.insert(stage, confirmation);
        self
    }

    fn of(&self, bundle: &BundleName) -> Option<&Confirmation> {
        self.0.get(bundle.to_string().as_str())
    }
}

impl ConfirmedStages for &Confirmed {
    fn state(&self, bundle: &BundleName) -> SignoffState {
        let usual = if matches!(bundle.stage(), Stage::Field | Stage::Strategy) { SignoffKind::Examination } else { SignoffKind::Approval };
        let (kind, status) = self.of(bundle).map_or((usual, SignoffStatus::Missing), |c| (c.kind, c.status));
        SignoffState { bundle: bundle.clone(), kind, status, reason: String::new(), record: None, changed: vec![] }
    }

    fn has_record(&self, bundle: &BundleName) -> bool {
        self.of(bundle).is_some_and(|c| c.has_record)
    }

    fn rounds_used(&self, stage: Stage) -> i64 {
        self.of(&BundleName::of_stage(stage)).map_or(0, |c| c.rounds)
    }

    /// 目安は既定の 2 回。
    fn round_limit(&self) -> i64 {
        2
    }
}

impl GateInputs for Confirmed {
    fn confirmed<'s>(&'s self, _: &'s LoadedSpec) -> Box<dyn ConfirmedStages + 's> {
        Box::new(self)
    }

    /// 合議の記録として正しいかは、本物の処理で確かめる。
    fn is_panel_record(&self, loaded: &LoadedSpec, path: &str) -> bool {
        collector().is_panel_record(loaded, path)
    }

    fn unreadable_record(&self, _: &LoadedSpec, _: &str) -> Option<String> {
        None
    }

    /// 記録の合わせ方は、本物の処理で求める。
    fn merged_records(&self, root: &Path) -> Option<BTreeMap<String, MergedContent>> {
        collector().merged_records(root)
    }

    fn new_findings(&self, _: &Path) -> Option<Vec<Finding>> {
        panic!("作業の終わりの検査は、入口から呼んで確かめる")
    }
}

/// sdh hook を、標準入力を渡して呼ぶ。
pub fn run(args: &[&str], confirmed: &Confirmed, stdin: &str) -> Output {
    let (mut out, mut err) = (vec![], vec![]);
    let code = hook(&strings(args), confirmed, &mut stdin.as_bytes(), &mut out, &mut err);
    let output = Output { code, stdout: String::from_utf8(out).unwrap(), stderr: String::from_utf8(err).unwrap() };
    println!("実際: hook {args:?} 入力={stdin} 終了コード={} 標準出力={} 標準エラー={}", output.code, output.stdout, output.stderr);
    output
}

/// 1 つのツールの入力。
pub struct Tool<'a> {
    pub name: &'a str,
    pub argument: &'a str,
    pub value: &'a str,
    pub session: &'a str,
}

pub fn write_to(path: &str) -> Tool<'_> {
    Tool { name: "Write", argument: "file_path", value: path, session: "" }
}

pub fn bash(command: &str) -> Tool<'_> {
    Tool { name: "Bash", argument: "command", value: command, session: "" }
}

impl Tool<'_> {
    /// cwd を作業フォルダーにした、フックの入力の JSON。
    pub fn json(&self, cwd: &Path) -> String {
        let text = |value: &str| JsonValue::str(value);
        compact(&JsonValue::object([
            ("session_id", text(self.session)),
            ("cwd", text(cwd.to_str().unwrap())),
            ("tool_name", text(self.name)),
            ("tool_input", JsonValue::object([(self.argument, text(self.value))])),
        ]))
    }

    /// 案件のルートを作業フォルダーにして、実行の前のフックを呼ぶ。
    pub fn before(&self, w: &Workspace, confirmed: &Confirmed) -> Output {
        run(&["pre-tool-use"], confirmed, &self.json(w.path()))
    }

    /// 案件のルートを作業フォルダーにして、実行の後のフックを呼ぶ。
    pub fn after(&self, w: &Workspace, confirmed: &Confirmed) -> Output {
        run(&["post-tool-use"], confirmed, &self.json(w.path()))
    }
}

/// 標準出力の JSON の、入れ子の項目の文字列。無ければ None。
pub fn text_at(output: &Output, path: &[&str]) -> Option<String> {
    let json = json_read::parse(output.stdout.trim()).ok()?;
    path.iter().try_fold(&json, |value, key| value.get(key))?.as_str().map(str::to_string)
}

/// 拒否の理由。拒否していなければ None。
pub fn denied(output: &Output) -> Option<String> {
    let at = |key| text_at(output, &["hookSpecificOutput", key]);
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    (at("permissionDecision")? == "deny").then(|| at("permissionDecisionReason").expect("理由の無い拒否"))
}

/// 差し戻しの理由。差し戻していなければ None。
pub fn blocked(output: &Output) -> Option<String> {
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    (text_at(output, &["decision"])? == "block").then(|| text_at(output, &["reason"]).expect("理由の無い差し戻し"))
}

pub fn assert_silent(output: &Output) {
    assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (0, "", ""));
}
