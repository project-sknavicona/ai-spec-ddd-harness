//! CI のひな型：環境ごとに確認し、変わった記録をプルリクエストにする。

use std::collections::BTreeMap;

use super::*;
use crate::feat_0023_distribute::{assert_real_calls, calls, installed_tags, plugin_version, yaml};
use crate::support::scripts::{ScriptRun, job, step_with};

const TEMPLATE: &str = "templates/github/sdh-environment.yml";
const BRANCH: &str = "sdh-environment/linux";
/// 手順を見分ける語。実行する順。
const STEPS: [&str; 4] = ["merge.jq", "sdh env attest", "gh pr create", "run_code"];

fn step(name: &str) -> String {
    let workflow = yaml(TEMPLATE);
    let confirm = job(&workflow, "confirm");
    if name == "run_code" { step_with(confirm, "exit \"$(cat") } else { step_with(confirm, name) }
}

/// gh の代わり。一覧は、pulls.log のプルリクエストを --head と --state で絞り、--jq の式を適用する。
const GH: &str = r#"echo "$1 $2 $3" >> 'ROOT/gh.log'
command="$2"; head=; state=open; query=.
while [ $# -gt 0 ]; do
  case "$1" in
    --head) head="$2" ;;
    --state) state="$2" ;;
    --jq) query="$2" ;;
    --body-file) cp "$2" 'ROOT/body.log' ;;
  esac
  shift
done
if [ "$command" = list ]; then
  jq --arg head "$head" --arg state "$state" 'map(select(($head == "" or .headRefName == $head) and ($state == "all" or .state == $state)))' 'ROOT/pulls.log' | jq -r "$query"
fi"#;

/// 案件と、push 先のリポジトリ。
struct Ci {
    s: ScriptRun,
    remote: Workspace,
}

impl Ci {
    /// 環境契約 ENV-0001-A（テスト）と ENV-0003-M（手作業）の案件。main をコミットし、push してある。
    fn new(is_open: bool, linux: Vec<RecordedContract>) -> Ci {
        let mut s = ScriptRun::new();
        let items = [item("ENV-0001-A", TEST), item("ENV-0003-M", "verify: { by: manual, procedure: 見る }")];
        let from = placed(&items, &[("TestX", "ENV-0001"), ("TestY", "ENV-0001")]);
        from.files().iter().for_each(|path| {
            s.files.write(path, from.read(path));
        });
        s.files.write(".gitignore", "*.log\n");
        if !linux.is_empty() {
            record(&s.files, "linux", linux);
        }
        s.files.init_git("dev@example.com").commit_all("案件");
        let remote = Workspace::empty();
        remote.git(&["init", "-q", "--bare"]);
        s.files.git(&["remote", "add", "origin", &remote.path().to_string_lossy()]);
        s.files.git(&["push", "-q", "origin", "main"]);
        let root = s.files.path().to_string_lossy().into_owned();
        // 閉じたものと、フォークからのものは、開いていても使わない
        let pulls = format!(
            r#"[{{"number":5,"state":"closed","headRefName":"{BRANCH}","isCrossRepository":false}},
{{"number":6,"state":"open","headRefName":"{BRANCH}","isCrossRepository":true}},
{{"number":7,"state":"{}","headRefName":"{BRANCH}","isCrossRepository":false}},
{{"number":8,"state":"open","headRefName":"sdh-environment/windows","isCrossRepository":false}}]"#,
            if is_open { "open" } else { "closed" }
        );
        s.files.write("pulls.log", pulls);
        s.tool("gh", &GH.replace("ROOT", &root));
        s.tool("sdh", &format!("exec '{}' \"$@\"", env!("CARGO_BIN_EXE_sdh")));
        s.env("ENVIRONMENT", "linux");
        s.env("GH_TOKEN", "dummy");
        Ci { s, remote }
    }

    /// プルリクエストのブランチに、記録を push する。
    fn push_branch(&self, linux: Vec<RecordedContract>) {
        let files = &self.s.files;
        files.git(&["switch", "-q", "-c", BRANCH]);
        record(files, "linux", linux);
        files.commit_all("前の結果");
        files.commit_all("もう 1 つのコミット");
        files.git(&["push", "-q", "origin", BRANCH]);
        files.git(&["switch", "-q", "main"]);
        files.git(&["branch", "-q", "-D", BRANCH]);
    }

    fn step(&self, name: &str) -> Output {
        let output = self.s.step(&step(name));
        show(name, &output);
        output
    }

    /// 結果を出すコマンドを決めて、手順 names を順に実行する。最後の手順の結果。
    fn run(&mut self, names: &[&str], results: &[(&str, &str)]) -> Output {
        self.s.files.write("out.log", go_json(results));
        self.s.env("TEST_COMMAND", "cat out.log");
        self.steps(names)
    }

    fn steps(&self, names: &[&str]) -> Output {
        let (last, before) = names.split_last().unwrap();
        before.iter().for_each(|name| assert_eq!(self.step(name).code, 0, "{name}"));
        self.step(last)
    }

    /// gh のうち、一覧のほかの呼び出し。
    fn gh(&self) -> Vec<String> {
        let log = std::fs::read_to_string(self.s.files.join("gh.log")).unwrap_or_default();
        println!("実際: gh の呼び出し={log:?}");
        log.lines().filter(|l| !l.starts_with("pr list")).map(|l| l.split(" --").next().unwrap().trim().to_string()).collect()
    }

    /// push 先のブランチが main に足したコミットの数と、変わったファイル。
    fn pushed(&self) -> (String, String) {
        let range = format!("main..{BRANCH}");
        let pushed = (self.remote.git(&["rev-list", "--count", &range]), self.remote.git(&["show", "--name-only", "--format=", BRANCH]));
        println!("実際: ブランチのコミットの数と変わったファイル={pushed:?}");
        pushed
    }

    /// push したブランチの記録の、環境契約の結果。
    fn outcomes(&self, id: &str) -> Vec<(String, &'static str)> {
        let text = self.remote.git(&["show", &format!("{BRANCH}:{LINUX}")]);
        println!("実際: push した記録={text}");
        let record = sdh::attestation::domain::environment_json::read(&text, "linux").unwrap();
        let shown = |r: &RecordedResult| (r.test.clone(), if r.is_failed() { "fail" } else { "pass" });
        record.contract(id).map(|c| c.results.iter().map(shown).collect()).unwrap_or_default()
    }
}

#[test]
fn ac_0025_53_ci_schedule() {
    let workflow = yaml(TEMPLATE);
    let on = workflow.get("on").unwrap();
    let triggers: Vec<&str> = on.pairs().map(|(k, _)| k.value.as_str()).collect();
    let crons: Vec<&str> = on.get("schedule").unwrap().content.iter().filter_map(|c| c.get("cron")).map(|c| c.value.as_str()).collect();
    let permissions: BTreeMap<&str, &str> = workflow.get("permissions").unwrap().pairs().map(|(k, v)| (k.value.as_str(), v.value.as_str())).collect();
    println!("実際: 起動の条件={triggers:?} cron={crons:?} 権限={permissions:?}");
    assert_eq!(triggers, ["schedule", "workflow_dispatch"]);
    let daily: Vec<&str> = crons[0].split(' ').collect();
    assert!(crons.len() == 1 && daily[2..] == ["*", "*", "*"] && daily[..2].iter().all(|x| x.parse::<u32>().is_ok()));
    assert_eq!(permissions, BTreeMap::from([("contents", "write"), ("pull-requests", "write")]));
    let confirm = job(&workflow, "confirm");
    let strategy = confirm.get("strategy").unwrap();
    let has_matrix = strategy.get("matrix").and_then(|m| m.get("include")).is_some_and(|i| i.content[0].get("environment").is_some());
    assert!(has_matrix && strategy.get("fail-fast").unwrap().value == "false" && strategy.get("max-parallel").is_none());
    // 手動で別のブランチを選んでも、既定のブランチから始める
    let checkout = confirm.get("steps").unwrap().content.iter().find(|s| s.get("uses").is_some_and(|u| u.value.starts_with("actions/checkout"))).unwrap();
    assert_eq!(checkout.get("with").and_then(|w| w.get("ref")).unwrap().value, "${{ github.event.repository.default_branch }}");
    let calls = calls(confirm);
    assert_real_calls(TEMPLATE, &calls);
    assert!(step("sdh env attest").contains("sdh env attest --environment \"$ENVIRONMENT\""));
    let tags = installed_tags(TEMPLATE);
    println!("実際: タグ={tags:?}");
    assert_eq!(tags, [format!("v{}", plugin_version())]);
}

#[test]
fn ac_0025_54_ci_pull_request() {
    for (outcome, code) in [("fail", 1), ("pass", 0)] {
        let mut ci = Ci::new(false, vec![]);
        assert_eq!(ci.run(&STEPS, &[("TestX", outcome)]).code, code);
        assert_eq!(ci.pushed(), ("1".into(), LINUX.into()));
        assert_eq!(ci.gh(), ["pr create"]);
        let body = ci.s.files.read("body.log");
        let list = ci.s.files.sdh(&["env", "list", "--today", &now()[..10]]).stdout;
        println!("実際: 本文={body}");
        assert!(body.contains("環境 linux") && body.contains(list.trim()));
        // 結果が出なかった TestY の注意も、マージする人に見せる
        assert!(body.contains("TestY"));
    }
    let mut ci = Ci::new(false, vec![]);
    ci.s.files.write(LINUX, "壊れた記録").commit_all("壊れた記録");
    assert_eq!(ci.run(&STEPS, &[("TestX", "pass")]).code, 2);
    assert!(ci.gh().is_empty() && ci.remote.git(&["branch", "--list", BRANCH]).is_empty());
}

#[test]
fn ac_0025_57_same_pull_request() {
    for (is_open, want) in [(true, "pr edit 7"), (false, "pr create")] {
        let ci = Ci::new(is_open, vec![]);
        ci.push_branch(vec![recorded("ENV-0001-A", vec![result("test", "TestX", "pass", AT)])]);
        assert_eq!(ci.pushed().0, "2");
        // 確認する手順が残すもの
        ci.s.files.write(".git/sdh-environment/code", "0\n").write(".git/sdh-environment/output", "");
        record(&ci.s.files, "linux", vec![recorded("ENV-0001-A", vec![result("test", "TestX", "fail", AT)])]);
        assert_eq!(ci.step("gh pr create").code, 0);
        assert_eq!(ci.pushed(), ("1".into(), LINUX.into()));
        assert_eq!(ci.outcomes("ENV-0001"), [("TestX".to_string(), "fail")]);
        assert_eq!(ci.gh(), [want]);
        assert!(ci.s.files.read("body.log").contains("環境 linux"));
    }
}

#[test]
fn ac_0025_62_unmerged_fail() {
    for (is_open, y) in [(true, "fail"), (false, "pass")] {
        let manual = recorded("ENV-0003-M", vec![result("manual", "", "fail", "2026-01-12T10:00:00+09:00")]);
        let main = vec![recorded("ENV-0001-A", vec![result("test", "TestY", "pass", AT)]), manual];
        let mut ci = Ci::new(is_open, main);
        ci.push_branch(vec![recorded("ENV-0001-A", vec![result("test", "TestY", "fail", "2026-01-11T10:00:00+09:00")])]);
        assert_eq!(ci.run(&STEPS, &[("TestX", "pass"), ("TestY", "skip")]).code, 1);
        assert!(ci.outcomes("ENV-0001").contains(&("TestY".to_string(), y)));
        assert_eq!(ci.outcomes("ENV-0003"), [(String::new(), "fail")]);
    }
}

/// main とブランチの記録を合わせた、環境契約の結果。「手段 テスト 結果」にする。
fn merged(main: RecordedContract, branch: RecordedContract) -> (String, Vec<String>) {
    let ci = Ci::new(true, vec![main]);
    ci.push_branch(vec![branch]);
    assert_eq!(ci.step("merge.jq").code, 0);
    let record = saved(&ci.s.files, "linux");
    assert_eq!(record.contracts.len(), 1);
    let contract = &record.contracts[0];
    let line = |r: &RecordedResult| format!("{} {} {}", r.method, r.test, r.outcome.as_ref().map_or("", TestOutcome::name));
    (contract.statement.clone(), contract.results.iter().map(line).collect())
}

/// 記録を合わせる細かい規則（詳細 FEAT-0025-ENVIRONMENT の「AI が決めたこと」）。
#[test]
fn records_are_merged_by_time() {
    let (early, late) = ("2026-01-10T10:00:00+09:00", "2026-01-10T10:00:00Z");
    let one = |method: &str, test: &str, outcome: &str, at: &str| recorded("ENV-0001-A", vec![result(method, test, outcome, at)]);
    let of = |main, branch| merged(main, branch).1;
    // 時刻は、タイムゾーンの違いを直して比べる
    assert_eq!(of(one("test", "TestX", "fail", early), one("test", "TestX", "pass", late)), ["test TestX pass"]);
    assert_eq!(of(one("test", "TestX", "pass", late), one("test", "TestX", "fail", early)), ["test TestX pass"]);
    // 同じ時刻なら fail
    assert_eq!(of(one("test", "TestX", "fail", "2026-01-10T01:00:00Z"), one("test", "TestX", "pass", early)), ["test TestX fail"]);
    // go の結果の名前は、パッケージの付き方が変わっても同じテストとして扱う
    assert_eq!(of(one("test", "m/a#TestX", "fail", early), one("test", "TestX", "pass", late)), ["test TestX pass"]);
    // Rust も同じ。ほかの言語では、# の前が違えば別のテスト
    let in_file = |file: &str, test: &str, outcome: &str, at: &str| {
        let result = RecordedResult { file: file.into(), ..result("test", test, outcome, at) };
        recorded("ENV-0001-A", vec![result])
    };
    assert_eq!(of(in_file("src/a.rs", "bin#a::link", "fail", early), in_file("src/a.rs", "a::link", "pass", late)), ["test a::link pass"]);
    assert_eq!(of(in_file("test_a.py", "a#link", "fail", early), in_file("test_a.py", "b#link", "pass", late)).len(), 2);
    // 新しいテストか手作業の結果は、違う手段の前の fail に代わる。バージョンの記録では残る
    assert_eq!(of(one("test", "TestX", "fail", early), one("manual", "", "pass", late)), ["manual  pass"]);
    assert_eq!(of(one("test", "TestX", "fail", late), one("manual", "", "pass", early)), ["manual  pass", "test TestX fail"]);
    assert_eq!(of(one("test", "TestX", "fail", early), one("version", "", "", late)), ["test TestX fail", "version  "]);
    // 空白だけの違いは、同じ文とみなす
    let spaced = RecordedContract { statement: "ENV-0001-A\u{3000}の 前提".into(), ..one("test", "TestY", "fail", early) };
    assert_eq!(of(one("test", "TestX", "pass", late), spaced), ["test TestX pass", "test TestY fail"]);
}

/// 時刻が今より後の記録は時計の誤りなので、時刻では比べない。片方だけが fail なら、fail を残す。
#[test]
fn records_from_the_future_do_not_hide_a_fail() {
    let (past, future, later) = ("2026-01-10T10:00:00+09:00", "2999-01-10T10:00:00+09:00", "2999-01-11T10:00:00+09:00");
    let one = |method: &str, outcome: &str, at: &str| {
        let test = if method == "test" { "TestX" } else { "" };
        recorded("ENV-0001-A", vec![result(method, test, outcome, at)])
    };
    let of = |main, branch| {
        let ci = Ci::new(true, vec![main]);
        ci.push_branch(vec![branch]);
        assert_eq!(ci.step("merge.jq").code, 0);
        results(&ci.s.files, "ENV-0001")
    };
    let line = |outcome: &str, at: &str| vec![format!("test TestX {outcome} {at}")];
    for (main, branch, want) in [
        (("pass", future), ("fail", past), line("fail", past)),
        (("fail", past), ("pass", future), line("fail", past)),
        (("fail", future), ("pass", past), line("fail", future)),
        (("pass", future), ("pass", past), line("pass", past)),
        (("fail", future), ("fail", past), line("fail", past)),
        (("pass", future), ("pass", later), line("pass", later)),
        (("fail", future), ("pass", later), line("fail", future)),
    ] {
        assert_eq!(of(one("test", main.0, main.1), one("test", branch.0, branch.1)), want, "{main:?} {branch:?}");
    }
    // どちらも先の時刻なら、バージョンも時刻の新しいほうを使う
    let version = |number: &str, at: &str| RecordedContract { version: number.into(), ..recorded("ENV-0001-A", vec![result("version", "", "", at)]) };
    for (main, branch, want) in [(version("1", future), version("2", later), "2"), (version("1", future), version("2", past), "2"), (version("1", past), version("2", future), "1")] {
        let ci = Ci::new(true, vec![main]);
        ci.push_branch(vec![branch]);
        assert_eq!(ci.step("merge.jq").code, 0);
        assert_eq!(saved(&ci.s.files, "linux").contracts[0].version, want);
    }
    // 違う手段の先の時刻の pass でも、fail を消さない
    assert_eq!(of(one("test", "fail", past), one("manual", "pass", future)).len(), 2);
}

#[test]
fn records_of_another_statement_are_not_mixed() {
    let (early, late) = ("2026-01-10T10:00:00+09:00", "2026-01-11T10:00:00+09:00");
    let of = |statement: &str, at: &str, outcome: &str| RecordedContract { statement: statement.into(), ..recorded("ENV-0001-A", vec![result("test", "TestX", outcome, at)]) };
    let now = "ENV-0001-A の前提";
    // 今の仕様の文と同じほうを使う
    assert_eq!(merged(of(now, early, "fail"), of("前の文", late, "pass")), (now.into(), vec!["test TestX fail".into()]));
    assert_eq!(merged(of("前の文", late, "pass"), of(now, early, "fail")), (now.into(), vec!["test TestX fail".into()]));
    // どちらも違えば、新しいほう
    assert_eq!(merged(of("文 1", early, "fail"), of("文 2", late, "pass")).0, "文 2");
    assert_eq!(merged(of("文 1", late, "fail"), of("文 2", early, "pass")).0, "文 1");
}

/// 同じ番号の環境契約が 2 件以上ある記録は、合わせずに失敗にする。片方の fail を見落とさないため。
#[test]
fn records_with_the_same_contract_twice_are_not_merged() {
    let of = |outcome: &str| recorded("ENV-0001-A", vec![result("test", "TestX", outcome, AT)]);
    for (main, branch) in [(vec![of("pass"), of("fail")], vec![of("pass")]), (vec![of("pass")], vec![of("pass"), of("fail")])] {
        let ci = Ci::new(true, main);
        ci.push_branch(branch);
        let output = ci.step("merge.jq");
        assert!(output.code != 0 && output.stderr.contains("2 件以上あります"));
    }
}

/// 2 つの記録を合わせた、環境契約の ID と結果。
fn merged_ids(main: Vec<RecordedContract>, branch: Vec<RecordedContract>) -> Vec<(String, String)> {
    let ci = Ci::new(true, main);
    ci.push_branch(branch);
    assert_eq!(ci.step("merge.jq").code, 0);
    let contracts = saved(&ci.s.files, "linux").contracts;
    contracts.into_iter().map(|c| (c.id, c.results[0].outcome.as_ref().unwrap().name().to_string())).collect()
}

#[test]
fn ac_0025_75_time_numbers_are_kept_apart() {
    let (early, late) = ("2026-01-10T10:00:00+09:00", "2026-01-11T10:00:00+09:00");
    let of = |id: &str, outcome: &str, at: &str| recorded(id, vec![result("test", "TestX", outcome, at)]);
    let main = vec![of("ENV-0001-OLD", "pass", early), of("ENV-0X54G1A8-FORK", "pass", late), of("ENV-0X54G1A9-LINK", "fail", early)];
    let branch = vec![of("ENV-0001-OLD", "fail", late), of("ENV-0X54G1A8-FORK", "fail", early), of("ENV-0X54G1A9-LINK", "pass", late)];
    let want = [("ENV-0001-OLD", "fail"), ("ENV-0X54G1A8-FORK", "pass"), ("ENV-0X54G1A9-LINK", "pass")];
    assert_eq!(merged_ids(main, branch), want.map(|(id, outcome)| (id.to_string(), outcome.to_string())));
}

#[test]
fn ac_0025_76_same_time_number() {
    let of = |id: &str, outcome: &str, at: &str| recorded(id, vec![result("test", "TestX", outcome, at)]);
    let (fork, link) = (of("ENV-0X54G1A8-FORK", "fail", AT), of("ENV-0X54G1A8-LINK", "pass", "2026-01-11T10:00:00+09:00"));
    assert_eq!(merged_ids(vec![fork.clone()], vec![link.clone()]), [("ENV-0X54G1A8-LINK".to_string(), "pass".to_string())]);
    let ci = Ci::new(true, vec![fork.clone(), link]);
    ci.push_branch(vec![fork]);
    let output = ci.step("merge.jq");
    assert!(output.code != 0 && output.stderr.contains("環境の記録に、同じ番号の環境契約が 2 件以上あります"));
}
