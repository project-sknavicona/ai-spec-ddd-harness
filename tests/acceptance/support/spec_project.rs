//! 仕様だけの例の案件。メモリーの中に置き、形の誤りを値で調べる。
//!
//! 例の案件に書く受入基準の ID は、このリポジトリのテストの ID と間違えないよう `AC@0001-01` と書く。
//! ファイルに入れるときに `AC-` に直し、比べるときも同じ書き方のまま比べられる。

use sdh::specification::domain::position::Problem;
use sdh::specification::domain::project_files::FilesInMemory;
use sdh::specification::domain::reference_check::check_references;
use sdh::specification::domain::spec::Spec;

use sdh::specification::presentation::{external, init, migrate, new, story};

use super::{Output, Workspace, strings};

/// `AC@` を、受入基準の ID の書き方に直す。
pub fn real_ids(text: &str) -> String {
    text.replace("AC@", "AC-")
}

pub const HARNESS: &str = "format: sdh/harness@1\n";
pub const FIELD: &str = "format: sdh/field@1\ncontexts: [main]\nlaws: [builtin/*, project/*]\n";
pub const CONTEXT_MAP: &str = "format: sdh/context-map@1\ncontexts:\n  - name: main\n";

pub struct SpecProject {
    files: FilesInMemory,
    pub tool_version: String,
}

impl SpecProject {
    /// 誤りの無い、いちばん小さい案件（コンテキストは main だけ）。
    pub fn new() -> SpecProject {
        SpecProject { files: FilesInMemory::default(), tool_version: "0.9.19".into() }
            .with("spec/harness.yaml", HARNESS)
            .with("spec/field.yaml", FIELD)
            .with("spec/strategic/context-map.yaml", CONTEXT_MAP)
    }

    /// ファイルを足すか、書き換える。
    pub fn with(mut self, path: &str, content: &str) -> SpecProject {
        self.files.0.insert(path.to_string(), real_ids(content).into_bytes());
        self
    }

    /// ファイルを消す。
    pub fn remove(&mut self, path: &str) {
        assert!(self.files.0.remove(path).is_some(), "{path} がありません");
    }

    /// 書いてある文字列を 1 か所だけ置き換える。
    pub fn replacing(self, path: &str, from: &str, to: &str) -> SpecProject {
        let text = String::from_utf8(self.files.0[path].clone()).unwrap();
        assert_eq!(text.matches(&real_ids(from)).count(), 1, "{path} の {from} が 1 か所ではない");
        self.with(path, &text.replace(&real_ids(from), &real_ids(to)))
    }

    /// 機能仕様を足す。id は `FEAT-0002` の形で、要求 1 つと受入基準 1 つを持つ。head は 4 行目から後に入れる項目。
    pub fn feature(self, id: &str, head: &str) -> SpecProject {
        self.with(&format!("spec/features/{id}.yaml"), &feature(id, head))
    }

    /// 要求の touches（1 行の書き方）を持つ機能仕様 FEAT-0001。要求の ID は 5 行目。
    pub fn touching(self, touches: &str) -> SpecProject {
        self.with(
            "spec/features/FEAT-0001.yaml",
            &format!(
                "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - id: REQ-0001-01\n    ears: e\n    rationale: r\n    touches: {touches}\nacceptance:\n  - {{ id: AC@0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }}\n"
            ),
        )
    }

    pub fn files(&self) -> &FilesInMemory {
        &self.files
    }

    pub fn spec(&self) -> Spec {
        Spec::read(&self.files).0
    }

    /// 形の誤りのすべて。見つけた順。
    pub fn problems(&self) -> Vec<Problem> {
        let (spec, mut problems) = Spec::read(&self.files);
        problems.extend(check_references(&spec, &self.tool_version));
        problems
    }

    /// 形の誤りを「法則 位置 メッセージ」の 1 行にしたもの。
    pub fn found(&self) -> Vec<String> {
        let found = lines(&self.problems());
        println!("実際: 指摘={found:#?}");
        found
    }

    /// 形の誤りが、並びを除いて want と 1 文字も違わないことを確かめる。1 件は「法則 位置 メッセージ」。
    pub fn expect(&self, want: &[&str]) {
        let (mut found, mut want) = (self.found(), want.iter().map(|w| real_ids(w)).collect::<Vec<_>>());
        found.sort();
        want.sort();
        assert_eq!(found, want);
    }

    /// 案件をフォルダーに書き出す。
    pub fn on_disk(&self) -> Workspace {
        let workspace = Workspace::empty();
        for (path, content) in &self.files.0 {
            workspace.write(path, content);
        }
        workspace
    }
}

/// 形の誤りを「法則 位置 メッセージ」の 1 行にする。
pub fn lines(problems: &[Problem]) -> Vec<String> {
    problems.iter().map(|p| format!("{} {} {}", p.law, p.at, p.message)).collect()
}

/// 要求 1 つと受入基準 1 つを持つ機能仕様。
pub fn feature(id: &str, head: &str) -> String {
    let number: String = id.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_alphanumeric).collect();
    format!(
        "format: sdh/feature@1\nid: {id}\ntitle: t\n{head}requirements:\n  - {{ id: REQ-{number}-01, ears: e, rationale: r }}\nacceptance:\n  - {{ id: AC@{number}-01, requirement: REQ-{number}-01, given: g, when: w, then: t }}\n"
    )
}

/// specification のコマンドを、案件 workspace をルートにして呼ぶ。args の先頭はサブコマンドの名前。
/// 実行ファイルの入口を通さず、コマンドの関数を直接呼ぶ。
pub fn command(workspace: &Workspace, args: &[&str]) -> Output {
    let root = workspace.path().to_str().unwrap();
    let (name, rest) = args.split_first().unwrap();
    // オプションは、`external list` のような 2 語目の後に置く
    let at = if matches!((*name, rest.first()), ("external" | "story", Some(first)) if !first.starts_with('-')) { 1 } else { 0 };
    let at = if *name == "new" { rest.len().min(1) } else { at };
    let rest = [&rest[..at], &["--root", root], &rest[at..]].concat();
    raw_command(name, &rest)
}

/// 引数をそのまま渡して、コマンドの関数を呼ぶ。
pub fn raw_command(name: &str, args: &[&str]) -> Output {
    let (args, mut out, mut err) = (strings(args), vec![], vec![]);
    let code = match name {
        "init" => init::init(&args, &mut out, &mut err),
        "new" => new::new_element(&args, &mut out, &mut err),
        "story" => story::story(&args, &mut out, &mut err),
        "external" => external::external(&args, &mut out, &mut err),
        "migrate" => migrate::migrate(&args, "0.9.19", &mut out, &mut err),
        _ => panic!("{name} は specification のコマンドではない"),
    };
    let text = |bytes| String::from_utf8(bytes).unwrap();
    let output = Output { code, stdout: text(out), stderr: text(err) };
    println!("実際: {name} {args:?} 終了コード={} 標準出力={:?} 標準エラー={:?}", output.code, output.stdout, output.stderr);
    output
}
