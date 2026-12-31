//! FEAT-0022-PROCEDURE の受入テスト：手順と文書の実在の検査。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use sdh::foundation::domain::digest;
use sdh::foundation::domain::yaml_node::{Kind, Node};
use sdh::procedure::domain::catalog;
use sdh::procedure::domain::command_list::CommandList;
use sdh::procedure::domain::document::ProcedureDocument;
use sdh::procedure::domain::plugin_contents::PluginContents;
use sdh::procedure::domain::reference_check::{Finding, called_names, missing_files, unknown_commands, unknown_options, wrong_names};
use sdh::procedure::infrastructure::plugin_folder::{self, PluginFolder};

use crate::support::confirming::{AUTHOR, Confirming, full_project};
use crate::support::{Workspace, repo_file, repo_root, run_sdh};

const SKILLS: [&str; 19] = [
    "sdh-change", "sdh-demo", "sdh-explain", "sdh-feature", "sdh-field", "sdh-implement", "sdh-issue", "sdh-migrate", "sdh-model", "sdh-observe",
    "sdh-panel", "sdh-repair", "sdh-run", "sdh-setup", "sdh-status", "sdh-story", "sdh-strategy", "sdh-verify", "sdh-visual",
];
/// 人が / で呼び出す skill。
const USER_SKILLS: [&str; 5] = ["sdh-issue", "sdh-migrate", "sdh-run", "sdh-setup", "sdh-status"];
/// 0.9.19 に無かった skill。0.9.19 との比較から除く。
const ADDED_SKILLS: [&str; 1] = ["sdh-migrate"];
const AGENTS: [&str; 11] = [
    "code-reviewer", "domain-reviewer", "flow-reviewer", "panel-advocate", "panel-neutral", "panel-skeptic", "repair-proposer",
    "spec-reviewer", "ui-reviewer", "visual-observer", "wording-fixer",
];
const DOCS: [&str; 11] = [
    "README.md", "docs/00-terms.md", "docs/01-method.md", "docs/02-spec-format.md", "docs/03-facts-and-laws.md", "docs/04-tool.md",
    "docs/05-plugin.md", "docs/06-open-questions.md", "docs/07-wording.md", "docs/references/aat-sft.md", "docs/references/spec-ddd-kit.md",
];

/// 実際にあるコマンドとオプションの一覧。文書とひな型の検査に渡す。
/// 実行ファイルの -h と help に一致することを ac_0022_26_list_source で確認する。
pub fn actual_commands() -> CommandList {
    let scaffold = ["root", "affects", "source", "key", "cause", "as", "want", "so-that", "story"];
    let mut list = CommandList::new()
        .command("init", &["root"])
        .command("story", &["root", "format", "depth"])
        .subcommand("story", "list", &["root", "format", "depth"])
        .subcommand("story", "tree", &["root", "format", "depth"])
        .command("why", &["root", "law", "at"])
        .command("contract", &["root", "format"])
        .command("check", &["root", "format", "base", "new-only", "today"])
        .command("observe", &["root", "origin"])
        .subcommand("visual", "verify", &["root", "format"])
        .subcommand("visual", "plan", &["root", "format"])
        .command("impact", &["root", "format", "basis"])
        .subcommand("external", "list", &["root", "format"])
        .subcommand("env", "attest", &["root", "environment", "junit", "manual", "version"])
        .subcommand("env", "list", &["root", "format", "today"])
        .command("status", &["root"])
        .command("explain", &["root", "port", "no-open", "url", "runtime", "wait", "kana", "stop", "export", "no-voice", "out"])
        .command("examine", &["root", "today", "y", "yes"])
        .command("approve", &["root", "today", "y", "yes"])
        // y と yes は使えるが、-h には出ない
        .command("delegate", &["root", "story", "change", "revoke", "y", "yes"])
        .command("complete", &["root", "y", "yes"])
        .command("merge-records", &["root"])
        .command("panel", &["root", "from", "today"])
        .command("demo", &["root", "check", "no-initial", "no-voice", "url", "runtime", "wait"])
        .command("wording", &["root", "list", "code", "docs"])
        .command("review", &["root", "from"])
        .command("resolve", &["root", "note"])
        .command("accept", &["root", "law", "at", "reason", "until", "risk", "level", "list", "remove", "y", "yes"])
        .command("restart", &["root", "reason"])
        .command("undo", &["root", "y", "yes"])
        .command("attest", &["root", "junit", "coverage", "lint"])
        .command("recheck", &["root", "n"])
        .subcommand("ci", "signoffs", &["root", "base", "head"])
        .command("migrate", &["root", "dry-run"])
        .subcommand("hook", "pre-tool-use", &[])
        .subcommand("hook", "post-tool-use", &[])
        .subcommand("hook", "stop", &[])
        .command("version", &[])
        .command("help", &[]);
    for kind in ["story", "feature", "flow", "change", "observation", "adr"] {
        list = list.subcommand("new", kind, &scaffold);
    }
    list.subcommand("new", "id", &["root", "key"])
}

/// 配布するリポジトリから読んだ 41 件の文書と、実際にあるものの一覧。
fn plugin() -> &'static PluginFolder {
    static PLUGIN: LazyLock<PluginFolder> = LazyLock::new(|| {
        let plugin = plugin_folder::read(repo_root()).unwrap();
        assert_eq!(plugin.documents.len(), 41, "検査する文書の数");
        plugin
    });
    &PLUGIN
}

fn document(path: &str) -> &'static ProcedureDocument {
    plugin().documents.iter().find(|d| d.path == path).unwrap_or_else(|| panic!("{path} がありません"))
}

fn header(path: &str) -> Node {
    document(path).header().unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn text<'a>(header: &'a Node, key: &str) -> &'a str {
    header.get(key).map_or("", |v| v.value.trim())
}

fn skill_path(name: &str) -> String {
    format!("skills/{name}/SKILL.md")
}

fn agent_path(name: &str) -> String {
    format!("agents/{name}.md")
}

fn set<S: AsRef<str>>(items: impl IntoIterator<Item = S>) -> BTreeSet<String> {
    items.into_iter().map(|s| s.as_ref().to_string()).collect()
}

/// 41 件を検査し、指摘が 0 件なことを確認する。
fn no_findings(check: impl Fn(&ProcedureDocument) -> Vec<Finding>) {
    let found: Vec<String> = plugin().documents.iter().flat_map(&check).map(|f| f.to_string()).collect();
    println!("実際: 調べた文書={} 指摘={}", plugin().documents.len(), found.len());
    assert!(found.is_empty(), "指摘が {} 件あります\n{}", found.len(), found.join("\n"));
}

/// 行番号と、指摘の文（ファイルと行を除く）。
fn shown(findings: &[Finding]) -> Vec<(usize, String)> {
    let prefix = |f: &Finding| format!("{}:{}: ", f.file, f.line);
    findings.iter().map(|f| (f.line, f.to_string().replacen(&prefix(f), "", 1))).collect()
}

// ---- REQ-0022-01-SKILLS

#[test]
fn ac_0022_01_skill_set() {
    let files = plugin().contents.files();
    let folders = set(files.iter().filter_map(|f| f.strip_prefix("skills/")).map(|f| f.split('/').next().unwrap()));
    println!("実際: skills/ のフォルダー={folders:?}");
    assert_eq!(folders, set(SKILLS));
    let without: Vec<&&str> = SKILLS.iter().filter(|s| !files.contains(&skill_path(s))).collect();
    println!("実際: SKILL.md の無いフォルダー={without:?}");
    assert!(without.is_empty());
}

#[test]
fn ac_0022_02_skill_header() {
    for name in SKILLS {
        let h = header(&skill_path(name));
        println!("実際: {name} の name={} description の文字数={}", text(&h, "name"), text(&h, "description").chars().count());
        assert_eq!((h.kind, text(&h, "name")), (Kind::Map, name));
        assert!(!text(&h, "description").is_empty(), "{name}");
    }
}

#[test]
fn ac_0022_03_skill_audience() {
    let (hidden, open): (Vec<&str>, Vec<&str>) = SKILLS.iter().partition(|s| text(&header(&skill_path(s)), "user-invocable") == "false");
    println!("実際: user-invocable: false の無い skill={open:?} ある skill={}", hidden.len());
    assert_eq!((open, hidden.len()), (USER_SKILLS.to_vec(), 14));
}

// ---- REQ-0022-02-AGENTS

#[test]
fn ac_0022_04_agent_set() {
    let files = set(plugin().contents.files().iter().filter_map(|f| f.strip_prefix("agents/")));
    println!("実際: agents/ のファイル={files:?}");
    assert_eq!(files, set(AGENTS.map(|a| format!("{a}.md"))));
    for name in AGENTS {
        let h = header(&agent_path(name));
        println!("実際: {name} の name={} description の文字数={}", text(&h, "name"), text(&h, "description").chars().count());
        assert_eq!(text(&h, "name"), name);
        assert!(!text(&h, "description").is_empty(), "{name}");
    }
}

#[test]
fn ac_0022_05_agent_tools() {
    for name in AGENTS {
        let h = header(&agent_path(name));
        let (tools, model) = (text(&h, "tools"), h.get("model").map(|m| m.value.as_str()));
        println!("実際: {name} の tools={tools} model={model:?}");
        let expected = match name {
            "flow-reviewer" => "Read, Grep, Glob, Bash",
            "ui-reviewer" => "Read, Glob",
            "visual-observer" => "Read, Grep, Glob, Write, Edit",
            "wording-fixer" => "Read, Edit, Grep, Bash",
            _ => "Read, Grep, Glob",
        };
        assert_eq!(set(tools.split(',').map(str::trim)), set(expected.split(", ")), "{name}");
        assert_eq!(model, (name == "wording-fixer").then_some("haiku"), "{name}");
    }
}

// ---- REQ-0022-03-DOCS

#[test]
fn ac_0022_06_doc_set() {
    let files = plugin().contents.files();
    let found = set(files.iter().filter(|f| *f == "README.md" || (f.starts_with("docs/") && f.ends_with(".md"))));
    println!("実際: README と docs/ の文書={found:?}");
    assert!(found.is_superset(&set(DOCS)));
    let empty: Vec<&str> = DOCS.into_iter().filter(|d| document(d).text.trim().is_empty()).collect();
    println!("実際: 空の文書={empty:?}");
    assert!(empty.is_empty());
}

#[test]
fn ac_0022_07_rewritten() {
    let detail = repo_file("spec/detail/FEAT-0022-PROCEDURE.md");
    let rows = detail.lines().filter(|l| l.starts_with("| `"));
    let old: BTreeMap<&str, &str> = rows.map(|l| (l.split('`').nth(1).unwrap(), l.split('`').nth(3).unwrap())).collect();
    println!("実際: 0.9.19 の一覧の件数={}", old.len());
    let paths = DOCS.map(String::from).into_iter().chain(SKILLS.into_iter().filter(|s| !ADDED_SKILLS.contains(s)).map(skill_path)).chain(AGENTS.map(agent_path));
    assert_eq!(set(old.keys()), set(paths));
    let blob = |path: &str| digest::blob_id(&digest::lf(document(path).text.as_bytes()));
    let same: Vec<&&str> = old.iter().filter(|(path, id)| blob(path) == **id).map(|(path, _)| path).collect();
    println!("実際: 0.9.19 と同じままの文書={}", same.len());
    assert!(same.is_empty(), "書き直していない文書が {} 件あります: {same:#?}", same.len());
}

// ---- REQ-0022-04-COMMANDS

#[test]
fn ac_0022_08_real_commands() {
    let list = actual_commands();
    no_findings(|d| unknown_commands(d, &list));
}

#[test]
fn ac_0022_09_wrong_command() {
    let doc = ProcedureDocument::parse("docs/a.md", "# a\n\n`sdh chek` で検査する。\n\n```sh\nsdh check\ncd x && sdh visual show\n```\n");
    let found = shown(&unknown_commands(&doc, &actual_commands()));
    println!("実際: 指摘={found:?}");
    assert_eq!(found, [(3, "sdh chek というコマンドはありません".into()), (7, "sdh visual show というコマンドはありません".into())]);
}

#[test]
fn ac_0022_10_not_command() {
    let doc = ProcedureDocument::parse("docs/a.md", "sdh コマンドの話。`sdh <コマンド>`、`sdh 0.9.19`、`sdh:sdh-run`、`grep \"sdh foo\" docs`\n");
    let found = unknown_commands(&doc, &actual_commands());
    println!("実際: 指摘={found:?}");
    assert_eq!(doc.inline_codes.len(), 4);
    assert!(found.is_empty());
}

// ---- REQ-0022-05-OPTIONS

#[test]
fn ac_0022_11_real_options() {
    let list = actual_commands();
    no_findings(|d| unknown_options(d, &list));
}

#[test]
fn ac_0022_12_wrong_option() {
    let doc = ProcedureDocument::parse("docs/a.md", "`sdh check --newonly`\n`sdh impact --new-only`\n`sdh accept [--untl <日付>]`\n");
    let found = shown(&unknown_options(&doc, &actual_commands()));
    println!("実際: 指摘={found:?}");
    let expected = ["sdh check に --newonly", "sdh impact に --new-only", "sdh accept に --untl"];
    assert_eq!(found, [1, 2, 3].map(|n| (n, format!("{} というオプションはありません", expected[n - 1]))));
    assert!(unknown_commands(&doc, &actual_commands()).is_empty());
}

#[test]
fn ac_0022_13_other_program() {
    let text = "```sh\nsdh attest --junit out.xml -- cargo test --no-fail-fast\nsdh check --today \"$(date -u +%F)\" | tee -a log\n```\n";
    let doc = ProcedureDocument::parse("docs/a.md", text);
    let found = unknown_options(&doc, &actual_commands());
    println!("実際: 指摘={found:?}");
    assert_eq!(catalog::command_names(&doc), set(["attest", "check"]));
    assert!(found.is_empty());
}

// ---- REQ-0022-06-FILES

#[test]
fn ac_0022_14_real_files() {
    no_findings(|d| missing_files(d, &plugin().contents));
}

/// 文書 docs/a.md を、docs/04-tool.md だけがあるプラグインの中で検査する。
fn files_missing_from(text: &str) -> Vec<(usize, String)> {
    let docs = [ProcedureDocument::parse("docs/a.md", text), ProcedureDocument::parse("docs/04-tool.md", "# コマンド\n")];
    let contents = PluginContents::new(docs.iter().map(|d| d.path.clone()), &docs);
    shown(&missing_files(&docs[0], &contents))
}

#[test]
fn ac_0022_15_broken_link() {
    let found = files_missing_from("[a](04-tols.md)\n[b](04-tool.md#無い見出し)\n[c](#無い見出し)\n`templates/github/none.yml`\n[d](04-tool.md#コマンド)\n");
    println!("実際: 指摘={found:?}");
    let expected = [
        (1, "04-tols.md がありません"),
        (2, "04-tool.md#無い見出し の見出しがありません"),
        (3, "#無い見出し の見出しがありません"),
        (4, "templates/github/none.yml がありません"),
    ];
    assert_eq!(found, expected.map(|(n, t)| (n, t.to_string())));

    let plain = files_missing_from("（docs/04-tool.md の「コマンド」）\n形は docs/05-none.md の表にある。[a](04-tool.md)、https://example.com/docs/x.md\n");
    println!("実際: 文の中に書いたパスの指摘={plain:?}");
    assert_eq!(plain, [(2, "docs/05-none.md がありません".to_string())]);
}

#[test]
fn ac_0022_16_case_paths() {
    let found = files_missing_from(
        "`spec/field.yaml`・`src/ordering/domain/order.go`・`demo/product.yaml`・`.github/workflows/sdh.yml`・[a](https://example.com/a)\n",
    );
    println!("実際: 指摘={found:?}");
    assert!(found.is_empty());
}

// ---- REQ-0022-07-NAMES

#[test]
fn ac_0022_17_real_names() {
    let contents = &plugin().contents;
    println!("実際: skill={} エージェント={}", contents.skills().len(), contents.agents().len());
    assert_eq!((set(contents.skills().keys()), contents.agents()), (set(SKILLS), &set(AGENTS)));
    no_findings(|d| wrong_names(d, contents));
}

#[test]
fn ac_0022_18_wrong_name() {
    let doc = ProcedureDocument::parse("docs/a.md", "sdh:sdh-verfy を使う。\nsdh:spec-reviwer を起動する。\n/sdh:sdh-field を打つ。\n/sdh:sdh-run と sdh:sdh-field は正しい。\n");
    let found = shown(&wrong_names(&doc, &plugin().contents));
    println!("実際: 指摘={found:?}");
    let expected = [
        (1, "sdh:sdh-verfy という skill もエージェントもありません"),
        (2, "sdh:spec-reviwer という skill もエージェントもありません"),
        (3, "sdh:sdh-field は、人が / で呼び出せません"),
    ];
    assert_eq!(found, expected.map(|(n, t)| (n, t.to_string())));
}

#[test]
fn ac_0022_19_reachable() {
    // 本文（先頭の YAML を除く）から呼ばれている名前
    let called = |name: &str| {
        let doc = document(&skill_path(name));
        let names = called_names(doc).into_iter().filter(|c| c.line >= doc.body_line());
        set(names.map(|c| c.name))
    };
    let from_others = |target: &str| SKILLS.iter().any(|s| *s != target && called(s).contains(target));
    let hidden = SKILLS.iter().filter(|s| !USER_SKILLS.contains(s));
    let unreachable: Vec<&&str> = hidden.chain(&AGENTS).filter(|n| !from_others(n)).collect();
    println!("実際: どの skill からも呼ばれていない skill とエージェント={unreachable:?}");
    let without_issue: Vec<&&str> = SKILLS.iter().filter(|s| **s != "sdh-issue" && !called(s).contains("sdh-issue")).collect();
    println!("実際: 本文に sdh:sdh-issue の無い skill={without_issue:?}");
    assert!(unreachable.is_empty() && without_issue.is_empty());
}

// ---- REQ-0022-08-CATALOG

/// sdh help に出るコマンドの名前。
fn commands_in_help() -> BTreeSet<String> {
    let help = Workspace::empty().sdh(&["help"]);
    let lines = help.stdout.lines().skip_while(|l| *l != "コマンド:").skip(1).take_while(|l| !l.is_empty());
    let names = set(lines.filter_map(|l| l.split_whitespace().next()));
    println!("実際: sdh help のコマンド={names:?}");
    assert!(!names.is_empty(), "sdh help にコマンドの一覧がありません（終了コード {}）", help.code);
    names
}

#[test]
fn ac_0022_20_command_catalog() {
    let written = catalog::command_names(document("docs/04-tool.md"));
    let missing: Vec<String> = commands_in_help().difference(&written).cloned().collect();
    println!("実際: docs/04-tool.md に無いコマンド={missing:?}");
    assert!(missing.is_empty());
}

#[test]
fn ac_0022_21_plugin_catalog() {
    let plugin_doc = document("docs/05-plugin.md");
    let (skills, agents) = (catalog::table_names(plugin_doc, "skill"), catalog::table_names(plugin_doc, "サブエージェント"));
    let user_skills = catalog::table_user_skills(document("README.md"), "人が使うもの");
    println!("実際: skill の表={skills:?}\n実際: サブエージェントの表={agents:?}\n実際: 人が使うものの表={user_skills:?}");
    assert_eq!((skills, agents, user_skills), (set(SKILLS), set(AGENTS), set(USER_SKILLS)));
}

#[test]
fn ac_0022_22_source_tree() {
    for path in ["docs/04-tool.md", "docs/05-plugin.md"] {
        let tree = catalog::source_tree(document(path));
        let missing: Vec<String> = tree.iter().filter(|l| !plugin().contents.has_path(&l.text)).map(|l| format!("{path}:{}: {}", l.line, l.text)).collect();
        println!("実際: {path} の構成の行数={} 実在しないパス={missing:?}", tree.len());
        assert!(!tree.is_empty(), "{path} にフォルダーの構成がありません");
        assert!(missing.is_empty(), "{missing:#?}");
    }
}

// ---- REQ-0022-09-QUOTES

/// field を 2 回確認した後に内容を変え、model をまだ確認していない案件。
fn folded_project() -> Workspace {
    let w = Workspace::empty();
    let map = "format: sdh/context-map@1\ncontexts:\n  - name: ordering\n    title: 注文\n";
    w.write("spec/harness.yaml", "format: sdh/harness@1\n").write("spec/strategic/context-map.yaml", map);
    w.write("spec/field.yaml", "format: sdh/field@1\ncontexts: [ordering]\nlaws: [builtin/*]\n");
    let record = |bundle: &str, path: &str, content: &str| {
        let blob = digest::blob_id(content.as_bytes());
        let text = format!(
            "format: sdh/signoff@1\nkind: examination\nbundle: {bundle}\nby: dev@example.com\nat: \"2026-12-01T00:00:00Z\"\ntool_version: 0.9.19\nfiles:\n    - path: {path}\n      blob: {blob}\nround: 2\nepoch: 0\n"
        );
        w.write(&format!("spec/examinations/{bundle}.yaml"), text);
    };
    record("field", "spec/field.yaml", "確認した後に変えた内容\n");
    record("strategy", "spec/strategic/context-map.yaml", map);
    w.init_git("dev@example.com").commit_all("案件");
    w
}

#[test]
fn ac_0022_23_status_quotes() {
    let skill = &document("skills/sdh-run/SKILL.md").text;
    let w = folded_project();
    let quoted = |out: &str, words: &[&str]| {
        for word in words {
            println!("実際: 「{word}」が sdh status にあるか={} SKILL.md にあるか={}", out.contains(word), skill.contains(word));
        }
        words.iter().all(|word| out.contains(word) && skill.contains(word))
    };
    let first = quoted(&w.sdh(&["status"]).stdout, &["の確認にまとめられます", "見直しの提案"]);
    w.write("spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\ntitle: 注文\nas: 店員\nwant: 注文を見たい\nso_that: 早く渡すため\n");
    let delegation = "format: sdh/delegations@1\ndelegations:\n    - story: STORY-0001\n      cycle: new\n      by: dev@example.com\n      at: \"2026-12-01T00:00:00Z\"\n";
    w.write("spec/delegations.yaml", delegation).commit_all("AI に任せる");
    let second = quoted(&w.sdh(&["status"]).stdout, &["AI の合議に任されているので、見直さずにこのまま確認して進みます"]);
    assert!(first && second);
}

#[test]
fn ac_0022_24_error_quotes() {
    let readme = document("README.md");
    let start = readme.headings.iter().find(|h| h.title == "困ったとき").expect("「困ったとき」の節がありません");
    let end = readme.headings.iter().find(|h| h.line > start.line && h.level <= start.level).map_or(usize::MAX, |h| h.line);
    let section: String = readme.text.lines().skip(start.line).take(end - start.line - 1).collect::<Vec<_>>().join("\n");
    let quotes = ["人の端末からしかできません", "承認は書いた人以外しかできません", "取ってこられませんでした", "flag provided but not defined"];
    let absent: Vec<&&str> = quotes.iter().filter(|q| !section.contains(**q)).collect();
    println!("実際: README の「困ったとき」に無い文言={absent:?}");

    // run_sdh の標準入力は /dev/null なので、Claude Code の中と同じ環境変数で、人の端末でないと分かるようにする
    let w = Workspace::from_case("01-example-valid");
    let examine = run_sdh(w.path(), &["examine", "field"], &[("CLAUDECODE", "1")]).stderr;
    let fetch = crate::feat_0023_distribute::first_run_without_release().stderr;
    let check = w.sdh(&["check", "--bogus"]).stderr;
    // 前の工程が有効で、model を書いた本人が承認する
    let c = Confirming::new(&full_project());
    let approve = c.confirmed(&["field", "strategy"]).run(AUTHOR, &["approve", "model"], "y\n").stderr;
    let mut wrong = vec![];
    for (name, stderr, quote) in [("examine field", examine, quotes[0]), ("approve model", approve, quotes[1]), ("bin/sdh", fetch, quotes[2]), ("check --bogus", check, quotes[3])] {
        println!("実際: {name} の標準エラー出力={stderr:?}");
        wrong.extend((!stderr.contains(quote)).then_some(name));
    }
    assert!(absent.is_empty() && wrong.is_empty(), "README に無い文言: {absent:?}\n出力に文言が無いコマンド: {wrong:?}");
}

// ---- REQ-0022-10-GIVEN-LIST

#[test]
fn ac_0022_25_list_changed() {
    let doc = ProcedureDocument::parse("docs/a.md", "`sdh check` の後に `sdh wording` を実行する。\n");
    let check = CommandList::new().command("check", &[]);
    let names = |list: &CommandList| shown(&unknown_commands(&doc, list)).into_iter().map(|(_, t)| t).collect::<Vec<_>>();
    let found = [names(&check), names(&check.clone().command("wording", &[])), names(&CommandList::new())];
    println!("実際: 指摘={found:?}");
    let unknown = |c: &str| format!("sdh {c} というコマンドはありません");
    assert_eq!(found, [vec![unknown("wording")], vec![], vec![unknown("check"), unknown("wording")]]);
}

#[test]
fn ac_0022_26_list_source() {
    let list = actual_commands();
    let w = Workspace::empty();
    let mut wrong = vec![];
    for e in list.entries().iter().filter(|e| !["hook", "version", "help"].contains(&e.command.as_str())) {
        let args: Vec<&str> = [Some(e.command.as_str()), e.subcommand.as_deref(), Some("-h")].into_iter().flatten().collect();
        let out = w.sdh(&args);
        let found = set(out.stderr.lines().filter_map(|l| l.strip_prefix("  -")).filter_map(|l| l.split_whitespace().next()));
        let mut expected = e.options.clone();
        if ["delegate", "complete", "accept"].contains(&e.command.as_str()) {
            expected.retain(|o| o != "y" && o != "yes");
        }
        println!("実際: sdh {} の終了コード={} オプション={found:?}", args.join(" "), out.code);
        if out.code != 2 || out.stderr.contains("不明なコマンドです") || found != expected {
            wrong.push(args.join(" "));
        }
    }
    let empty = list.entries().iter().filter(|e| ["hook", "version", "help"].contains(&e.command.as_str())).all(|e| e.options.is_empty());
    println!("実際: hook・version・help のオプションが空か={empty} 作られたファイル={:?}", w.files());
    assert!(wrong.is_empty(), "一覧と違うコマンド: {wrong:#?}");
    assert!(empty && w.files().is_empty());
    let unlisted: Vec<String> = commands_in_help().into_iter().filter(|c| !list.has_command(c)).collect();
    println!("実際: 一覧に無い sdh help のコマンド={unlisted:?}");
    assert!(unlisted.is_empty());
}

const REVIEWERS: [&str; 5] = ["spec-reviewer", "domain-reviewer", "flow-reviewer", "code-reviewer", "ui-reviewer"];
const PANELISTS: [&str; 3] = ["panel-advocate", "panel-neutral", "panel-skeptic"];

/// 配布する文書に、無いと言える言い回し。
fn assert_words(path: &str, wanted: &[&str], unwanted: &[&str]) {
    let text = repo_file(path);
    let missing: Vec<_> = wanted.iter().filter(|w| !text.contains(**w)).collect();
    let found: Vec<_> = unwanted.iter().filter(|w| text.contains(**w)).collect();
    println!("実際: {path} に無い={missing:?} あってはならないのにある={found:?}");
    assert!(missing.is_empty() && found.is_empty(), "{path}");
}

#[test]
fn ac_0022_27_test_scope() {
    assert_words(&skill_path("sdh-implement"), &["関係するテスト", "範囲を決められないときは、すべて"], &[]);
    assert_words(&skill_path("sdh-verify"), &["すべてのテスト", "受領証が要らない変更でも", "移行で始める前から失敗していたテストは直さず記録"], &[]);
}

#[test]
fn ac_0022_28_findings() {
    let common = ["実際に起きる", "論理的に", "Critical", "High", "Medium", "Low", "None", "AI は容認しない"];
    for name in PANELISTS {
        assert_words(&agent_path(name), &common, &[]);
    }
    for name in REVIEWERS {
        assert_words(&agent_path(name), &[&common[..], &["basis", "confirmed", "logical"]].concat(), &[]);
    }
    let run = repo_file(&skill_path("sdh-run"));
    let section = run.split("\n## ").find(|s| s.starts_with("人の確認が要るところ")).expect("節が無い");
    println!("実際: 節={section}");
    assert!(section.contains("sdh status") && section.contains("sdh accept --risk") && section.contains("残ったリスク"));
}

#[test]
fn ac_0022_29_panel_size() {
    assert_words(&skill_path("sdh-panel"), &["賛成派 1・中立 1・反対派 1", "2 票以上"], &[]);
    let gone = ["5 体", "賛成派 2", "反対派 2", "賛成 4"];
    for name in ["sdh-panel", "sdh-run", "sdh-story"] {
        assert_words(&skill_path(name), &[], &gone);
    }
    for name in PANELISTS {
        assert_words(&agent_path(name), &["レベル名とコロン", "Medium 以上"], &gone);
    }
    assert_words(&skill_path("sdh-panel"), &["レベル名とコロン", "Medium 以上"], &[]);
}
