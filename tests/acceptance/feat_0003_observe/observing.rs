//! 例の案件を観測し、観測事実を短い文字列にして比べるための共通処理。

use sdh::foundation::domain::json::{JsonValue, compact};
use sdh::foundation::domain::json_read;
use sdh::observation::application::observe::{ObservationResult, observe};
use sdh::observation::presentation;
use sdh::specification::application::load::load;

use crate::support::spec_project::{HARNESS, real_ids};
use crate::support::{Output, Workspace, strings};

/// a の domain 層と infrastructure 層、b の domain 層がある、いちばん多く使う対応。
pub const A_AND_B: &str = r#"
    - { match: "src/a/domain/**", context: a, layer: domain }
    - { match: "src/a/infra/**", context: a, layer: infrastructure }
    - { match: "src/b/domain/**", context: b, layer: domain }"#;

/// 観測の結果。行は `sdh observe` の標準出力から、未観測は判定に渡す値から読む。
pub struct Observed {
    pub output: Output,
    pub rows: Vec<JsonValue>,
    pub result: ObservationResult,
}

/// 検査範囲がすべてのファイルの field.yaml。readers は `{ … }` の中身。
pub fn field(readers: &[&str], contexts: &str) -> String {
    let readers: String = readers.iter().map(|r| format!("\n    - {{ {r} }}")).collect();
    format!("format: sdh/field@1\ncontexts: [a, b]\nlaws: [builtin/*]\ncode:\n  include: [\"**\"]\n  readers:{readers}\n  contexts:{contexts}\n")
}

/// コンテキスト a・b だけを持つ案件。`AC@` は受入基準の ID の書き方に直す。
pub fn project(field: &str, files: &[(&str, &str)]) -> Workspace {
    let w = Workspace::empty();
    w.write("spec/harness.yaml", HARNESS).write("spec/field.yaml", field);
    w.write("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - name: a\n  - name: b\n");
    for (path, content) in files {
        w.write(path, real_ids(content));
    }
    w
}

/// 言語 lang のコードを、いつもの対応で観測する。
pub fn see(lang: &str, files: &[(&str, &str)]) -> Observed {
    telescope(&project(&field(&[&format!("lang: {lang}, by: telescope")], A_AND_B), files))
}

pub fn telescope(w: &Workspace) -> Observed {
    observed(w, &["--origin", "telescope"])
}

pub fn run(w: &Workspace, args: &[&str]) -> Output {
    let args = [&strings(&["--root", w.path().to_str().unwrap()])[..], &strings(args)].concat();
    let (mut out, mut err) = (vec![], vec![]);
    let code = presentation::observe::observe(&args, "0.9.19", &mut out, &mut err);
    Output { code, stdout: String::from_utf8(out).unwrap(), stderr: String::from_utf8(err).unwrap() }
}

pub fn observed(w: &Workspace, args: &[&str]) -> Observed {
    let output = run(w, args);
    println!("実際: 終了コード={} 標準エラー={:?}", output.code, output.stderr);
    assert_eq!(output.code, 0);
    let rows = output.stdout.lines().map(|line| json_read::parse(line).unwrap()).collect();
    Observed { output, rows, result: observe(&load(w.path()).unwrap(), "0.9.19") }
}

/// 観測事実の項目 key の値。source・digest・observer は evidence の中、kind・axis・subject・id は行の直下、ほかは value のキー。
/// value は値の全体、keys は値のキーの一覧。これらと同じ名前の value のキーは、前に `.` を付ける。
pub fn item(row: &JsonValue, key: &str) -> String {
    let content = row.get("content").unwrap();
    let value = content.get("value").unwrap();
    let found = match key {
        "id" | "kind" | "axis" | "subject" | "predicate" => row.get(key),
        "source" | "digest" | "observer" | "origin" => content.get("evidence").unwrap().get(key),
        "value" => return compact(value),
        "keys" => match value {
            JsonValue::Object(items) => return items.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(","),
            _ => return "-".into(),
        },
        _ => value.get(key.trim_start_matches('.')),
    };
    match found {
        None => "-".into(),
        Some(v) => v.as_str().map_or_else(|| compact(v), str::to_string),
    }
}

impl Observed {
    /// 述語 predicate の観測事実を、keys（空白で区切る）の値を空白でつないだ文字列にする。小さい順。
    pub fn list(&self, predicate: &str, keys: &str) -> Vec<String> {
        let of = |row: &JsonValue| keys.split(' ').map(|key| item(row, key)).collect::<Vec<_>>().join(" ");
        let mut out: Vec<String> = self.rows.iter().filter(|row| item(row, "predicate") == predicate).map(of).collect();
        out.sort();
        println!("実際: {predicate}（{keys}）={out:?}");
        out
    }

    /// 述語 predicate の観測事実が、並びを除いて want だけであることを確かめる。
    pub fn expect(&self, predicate: &str, keys: &str, want: &[&str]) {
        let mut want: Vec<String> = want.iter().map(|w| real_ids(w)).collect();
        want.sort();
        assert_eq!(self.list(predicate, keys), want, "{predicate}（{keys}）");
    }

    pub fn has(&self, predicate: &str, keys: &str, want: &str) {
        let want = real_ids(want);
        assert!(self.list(predicate, keys).contains(&want), "{predicate}（{keys}）に {want} が無い");
    }

    /// 未観測を「what｜reason」にしたもの。
    pub fn unobserved(&self) -> Vec<String> {
        let out = self.result.unobserved.iter().map(|u| format!("{}｜{}", u.what, u.reason)).collect();
        println!("実際: 未観測={out:?}");
        out
    }

    /// 未観測が、並びを除いて want だけであることを確かめる。
    pub fn expect_unobserved(&self, want: &[&str]) {
        let mut found = self.unobserved();
        found.sort();
        let mut want = strings(want);
        want.sort();
        assert_eq!(found, want);
    }
}
