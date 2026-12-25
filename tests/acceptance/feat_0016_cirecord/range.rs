//! 検査する範囲と、使い方の誤り。

use super::*;

/// 履歴に無いコミット。
const UNKNOWN: &str = "ffffffffffffffffffffffffffffffffffffffff";
const ZEROS: &str = "0000000000000000000000000000000000000000";

/// 誤った記録を、2 つのコミットで 1 つずつ追加した案件。
struct TwoWrong {
    c: Confirming,
    /// 仕様だけのコミット
    spec: String,
    /// 誤った field の記録を追加したコミット
    field: String,
    /// field の後の、記録を変えないコミット
    middle: String,
    /// 誤った strategy の記録を追加したコミット（HEAD）
    strategy: String,
}

fn two_wrong() -> TwoWrong {
    let c = Confirming::new(&full_project());
    let spec = c.0.git(&["rev-parse", "HEAD"]);
    let field = commit_wrong(&c, "field");
    let middle = c.0.commit_all("記録を変えない");
    let strategy = commit_wrong(&c, "strategy");
    TwoWrong { c, spec, field, middle, strategy }
}

const FIELD_ONLY: &[(&str, &str)] = &[(FIELD_RECORD, WRONG_COMMITTER)];
const STRATEGY_ONLY: &[(&str, &str)] = &[(STRATEGY_RECORD, WRONG_COMMITTER)];

/// 注記の形の出力にある、記録のファイル。
fn annotated(output: &Output) -> Vec<&str> {
    output.stdout.lines().filter_map(|line| line.strip_prefix("::error file=")?.split_once("::")).map(|(file, _)| file).collect()
}

fn pull_request(base: &str, head: &str) -> String {
    format!(r#"{{"pull_request":{{"base":{{"sha":"{base}"}},"head":{{"sha":"{head}"}}}}}}"#)
}

fn push(before: &str, after: &str, branch: &str) -> String {
    format!(r#"{{"before":"{before}","after":"{after}","ref":"refs/heads/{branch}","repository":{{"default_branch":"main"}}}}"#)
}

#[test]
fn ac_0016_01_range() {
    let t = two_wrong();
    assert_accepted(&ci(&t.c.0, &["--base", &t.field, "--head", &t.middle]));
    let all = ci(&t.c.0, &[]);
    assert_eq!(all.code, 1);
    assert!(all.stdout.contains(FIELD_RECORD) && all.stdout.contains(STRATEGY_RECORD));
    // --head を省くと HEAD
    assert_rejected(&ci(&t.c.0, &["--base", &t.middle]), STRATEGY_ONLY);
    assert_rejected(&ci(&t.c.0, &["--base", &t.spec, "--head", &t.middle]), FIELD_ONLY);
}

#[test]
fn ac_0016_02_range() {
    let t = two_wrong();
    let run = |base: &str, head: &str| ci_in_actions(&t.c.0, &[], Some(&pull_request(base, head)));
    assert_accepted(&run(&t.field, &t.middle));
    assert_eq!(annotated(&run(&t.middle, &t.strategy)), [STRATEGY_RECORD]);
    // base が履歴に無ければ、head までの全履歴。head の後の strategy は含まない
    assert_eq!(annotated(&run(UNKNOWN, &t.middle)), [FIELD_RECORD]);
}

#[test]
fn ac_0016_03_range() {
    let t = two_wrong();
    let run = |before: &str, after: &str, branch: &str| ci_in_actions(&t.c.0, &[], Some(&push(before, after, branch)));
    // 分岐点が分からない（既定のブランチの追跡ブランチが無い）
    for before in [ZEROS, UNKNOWN] {
        assert_eq!(annotated(&run(before, &t.middle, "topic")), [FIELD_RECORD]);
    }
    t.c.0.git(&["update-ref", "refs/remotes/origin/main", &t.middle]);
    assert_accepted(&run(&t.field, &t.middle, "topic"));
    for before in [ZEROS, UNKNOWN] {
        assert_eq!(annotated(&run(before, &t.strategy, "topic")), [STRATEGY_RECORD]);
        // 既定のブランチへの push では、分岐点を使わない
        let mut all = annotated(&run(before, &t.strategy, "main")).iter().map(|f| f.to_string()).collect::<Vec<_>>();
        all.sort();
        assert_eq!(all, [FIELD_RECORD, STRATEGY_RECORD]);
    }
}

#[test]
fn ac_0016_04_range() {
    let t = two_wrong();
    for (event, want) in [(None, "GITHUB_EVENT_PATH がありません"), (Some("{ これは JSON ではない"), "イベントのファイルを読めません")] {
        let output = ci_in_actions(&t.c.0, &[], event);
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        assert!(output.stderr.contains(want));
    }
}

#[test]
fn ac_0016_05_range() {
    let c = Confirming::new(&full_project());
    for args in [&["ci"][..], &["ci", "foo"]] {
        let output = c.0.sdh(args);
        println!("実際: sdh {args:?}={output:?}");
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        assert_eq!(output.stderr, "使い方: sdh ci signoffs [--root <パス>] [--base <基点>] [--head <先端>]\n");
    }
}

#[test]
fn ac_0016_29_range() {
    let t = two_wrong();
    assert_eq!(annotated(&ci_in_actions(&t.c.0, &["--base", &t.middle], None)), [STRATEGY_RECORD]);
    assert_accepted(&ci_in_actions(&t.c.0, &["--base", &t.field, "--head", &t.middle], None));
}

#[test]
fn ac_0016_30_range() {
    let t = two_wrong();
    assert_rejected(&ci(&t.c.0, &["--base", UNKNOWN]), &[("", "git の履歴を読めません")]);
}

/// イベントを読んで範囲を決める所は、案件の読み込みより先に誤りを出す（0.9.19 と同じ順）。
#[test]
fn event_is_read_before_the_spec() {
    let w = Workspace::empty();
    w.init_git(AUTHOR);
    assert!(ci_in_actions(&w, &[], None).stderr.contains("GITHUB_EVENT_PATH"));
    let output = ci(&w, &[]);
    assert_eq!((output.code, output.stderr.as_str()), (2, "spec/ がありません。--root でリポジトリの根を指定してください\n"));
}
