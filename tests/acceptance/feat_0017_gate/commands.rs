//! 記録への書き込みの拒否、人だけが使うコマンドの拒否、Bash のコマンドの書き込み先。

use sdh::foundation::domain::path::relative_to;

use super::project::*;
use crate::support::Workspace;

/// 機能仕様も確認の記録も無い案件で、Bash のコマンドの拒否の理由を求める。
fn bash_denied(w: &Workspace, command: &str) -> Option<String> {
    denied(&bash(command).before(w, &Confirmed::default()))
}

#[test]
fn ac_0017_06_record_paths() {
    let w = plain();
    let paths = [
        "spec/examinations/field.yaml",
        "spec/approvals/model.yaml",
        "spec/reviews/model.yaml",
        "spec/resolutions/model.yaml",
        "spec/panels/field.yaml",
        "spec/acceptances.yaml",
        "spec/restarts.yaml",
        "spec/delegations.yaml",
        ".sdh/attest/abc.json",
        ".sdh/env/linux.json",
    ];
    for path in paths {
        for (name, argument) in [("Write", "file_path"), ("Edit", "file_path"), ("MultiEdit", "file_path"), ("NotebookEdit", "notebook_path")] {
            let reason = denied(&Tool { name, argument, ..write_to(path) }.before(&w, &Confirmed::default()));
            assert_eq!(reason, Some(format!("{path} は sdh コマンドだけが書く記録です。AI は書き換えません")), "{name}");
        }
    }
}

#[test]
fn ac_0017_07_not_records() {
    let w = plain();
    for path in
        ["spec/stories/STORY-0001.yaml", "spec/harness.yaml", "spec/field.yaml", "demo/product.yaml", ".sdh/explain/readings.yaml", ".sdh/visual/a.ndjson"]
    {
        assert_eq!(denied(&write_to(path).before(&w, &Confirmed::default())), None, "{path}");
    }
}

#[test]
fn ac_0017_08_path_forms() {
    let w = plain();
    let root = w.path().to_str().unwrap();
    w.write("docs/a.md", "");
    for (path, is_denied) in [
        (format!("{root}/spec/approvals/a.yaml"), true),
        ("../spec/approvals/a.yaml".into(), true),
        (format!("{root}y/spec/approvals/a.yaml"), false),
        ("../../y/spec/approvals/a.yaml".into(), false),
    ] {
        let reason = denied(&run(&["pre-tool-use"], &Confirmed::default(), &write_to(&path).json(&w.join("docs"))));
        let want = is_denied.then(|| "spec/approvals/a.yaml は sdh コマンドだけが書く記録です。AI は書き換えません".to_string());
        assert_eq!(reason, want, "{path}");
    }
    let in_example = |path| relative_to("/r/x".as_ref(), path);
    assert_eq!(in_example("/r/x/docs/../spec/approvals/a.yaml").as_deref(), Some("spec/approvals/a.yaml"));
    assert_eq!(in_example("/r/xy/spec/approvals/a.yaml"), None);
}

#[test]
fn ac_0017_09_human_commands() {
    let w = plain();
    for (name, command) in [
        ("examine", "sdh examine field"),
        ("approve", "cd x && sdh approve model"),
        ("accept", "./bin/sdh accept --law A"),
        ("restart", "x=$(sdh restart model)"),
        ("undo", "true; sdh undo -y"),
        ("delegate", "sdh delegate --story STORY-0001 -y"),
        ("complete", "sdh complete"),
    ] {
        let want = format!("sdh {name} は人の端末でしか実行できません。AI のセッションからは実行しないでください。人に、端末で実行するよう依頼してください");
        assert_eq!(bash_denied(&w, command), Some(want), "{command}");
    }
}

/// 人だけが使うコマンド。
const HUMAN_ONLY: [&str; 7] = ["examine", "approve", "accept", "restart", "undo", "delegate", "complete"];

#[test]
fn ac_0017_54_help() {
    let w = plain();
    for name in HUMAN_ONLY {
        for arguments in ["--help", "-h", "--help 2>&1", "--help 2>&1 | head -20", "-h 2>/dev/null", "--help 2>&-", "-h >& /tmp/help.txt"] {
            assert_eq!(bash_denied(&w, &format!("sdh {name} {arguments}")), None, "{name} {arguments}");
        }
    }
}

#[test]
fn ac_0017_55_help_with_others() {
    let w = plain();
    for command in [
        "sdh approve --help model",
        "sdh approve model --help",
        "sdh delegate --help -y",
        "sdh undo -y -h",
        "sdh approve",
        "sdh approve --help --help",
        "sdh approve --help=1",
        "sdh approve -help",
        "sdh approve --help; sdh approve model",
        "sdh approve 2>&1",
    ] {
        let reason = bash_denied(&w, command).unwrap_or_else(|| panic!("拒否しない：{command}"));
        assert!(reason.contains("は人の端末でしか実行できません"), "{command}：{reason}");
    }
}

#[test]
fn ac_0017_56_help_to_record() {
    let w = plain();
    for command in ["sdh approve --help 2> spec/approvals/model.yaml", "sdh approve --help >& spec/approvals/model.yaml"] {
        let want = "spec/approvals/model.yaml は sdh コマンドだけが書く記録です。AI は書き換えません";
        assert_eq!(bash_denied(&w, command).as_deref(), Some(want), "{command}");
    }
    assert_eq!(bash_denied(&w, "sdh approve --help > /tmp/help.txt 2>&1"), None);
}

#[test]
fn ac_0017_57_numbered_output() {
    let w = plain();
    for command in [
        "cp /tmp/x.go src/a.go 2>&1",
        "rsync /tmp/x.go src/a.go 2>&1",
        "mv /tmp/x.go src/a.go 2>&1",
        "cp /tmp/x.go src/a.go 2>&-",
        "echo x >& src/a.go",
        "cp /tmp/x.go src/a.go >& /tmp/log",
    ] {
        let reason = bash_denied(&w, command).unwrap_or_else(|| panic!("拒否しない：{command}"));
        assert!(reason.contains("src/a.go"), "{command}：{reason}");
    }
    assert_eq!(bash_denied(&w, "cd src && rm -f /tmp/x 2>&1"), None);
}

#[test]
fn ac_0017_10_ai_commands() {
    let w = plain();
    for command in [
        "sdh check --format json",
        "sdh attest -- cargo test",
        "sdh review --from .sdh/log/review-input.yaml model",
        "sdh resolve model",
        "sdh panel --from .sdh/log/panel-input.yaml field",
    ] {
        assert_eq!(bash_denied(&w, command), None, "{command}");
    }
}

#[test]
fn ac_0017_11_quoted() {
    let w = plain();
    for command in ["grep -rn \"sdh approve\" docs", "echo 'a; sdh undo'"] {
        assert_eq!(bash_denied(&w, command), None, "{command}");
    }
}

#[test]
fn ac_0017_12_write_forms() {
    let w = plain();
    for command in [
        "cat > src/a.go <<EOF\npackage a\nEOF",
        "echo x >> spec/acceptances.yaml",
        "tee src/a.go < /dev/null",
        "sed -i 's/a/b/' src/a.go",
        "sed -i.bak -e 's/a/b/' src/a.go",
        "cp /tmp/x.go src/a.go",
        "mv src/old.go /tmp/",
        "rm -f src/a.go",
        "dd if=/tmp/x of=src/a.go",
    ] {
        assert!(bash_denied(&w, command).is_some(), "{command}");
    }
}

#[test]
fn ac_0017_13_read_forms() {
    let w = plain();
    for command in
        ["sed 's/a/b/' src/a.go", "cp src/a.go /tmp/a.go", "echo x > /tmp/out.txt", "grep -rn x src > notes.txt", "go test ./... 2>&1 | tail"]
    {
        assert_eq!(bash_denied(&w, command), None, "{command}");
    }
}

#[test]
fn ac_0017_14_cd() {
    let w = plain();
    let reason = bash_denied(&w, "cd spec && echo x > acceptances.yaml").unwrap();
    assert!(reason.starts_with("spec/acceptances.yaml は"), "{reason}");
    assert_eq!(bash_denied(&w, "cd /tmp && echo x > spec/acceptances.yaml"), None);
}

/// 人だけが使うコマンドの名前を、バッククォートの中と行頭に書いた本文。
const WRITTEN: &str = "- `sdh delegate --story STORY-0001` が見つける\nsdh delegate --story STORY-0001";

fn heredoc(head: &str, body: &str, delimiter: &str) -> String {
    format!("{head}\n{body}\n{delimiter}")
}

fn refused(w: &Workspace, command: &str) {
    let reason = bash_denied(w, command).unwrap_or_else(|| panic!("拒否しない：{command}"));
    assert!(reason.contains("sdh approve"), "{command}：{reason}");
    println!("実際: {command:?} は拒否");
}

fn allowed(w: &Workspace, command: &str) {
    let found = bash_denied(w, command);
    println!("実際: {command:?}={found:?}");
    assert_eq!(found, None, "{command}");
}

#[test]
fn ac_0017_75_heredoc_quoted() {
    let w = plain();
    for delimiter in ["<<'E'", "<<\"E\"", "<<\\E"] {
        allowed(&w, &heredoc(&format!("cat > x.md {delimiter}"), WRITTEN, "E"));
    }
    allowed(&w, &heredoc("cat > x.md <<-'E'", &format!("\t{}", WRITTEN.replace('\n', "\n\t")), "\tE"));
    for head in ["cat <<'E' | tee x.md", "cd a && cat > x.md <<'E'", "git commit -F - <<'E'", "gh pr create --body-file - <<'E'", "python3 - <<'E'"] {
        allowed(&w, &heredoc(head, WRITTEN, "E"));
    }
    allowed(&w, &format!("cat <<'A' <<'B'\n{WRITTEN}\nA\n{WRITTEN}\nB"));
}

#[test]
fn ac_0017_76_heredoc_unquoted() {
    let w = plain();
    let command = |body: &str| heredoc("cat > x.md <<E", body, "E");
    allowed(&w, &command("sdh approve model"));
    for body in [
        "$(sdh approve model)",
        "`sdh approve model`",
        "don't $(sdh approve model)",
        "E\\\n\nsdh approve model",
        "don't \\` `sdh approve model`",
        "don't $(echo ')'; sdh approve model)",
        "don't $\\\n(sdh approve model)",
    ] {
        refused(&w, &command(body));
    }
}

#[test]
fn ac_0017_77_heredoc_after() {
    let w = plain();
    refused(&w, "cat > x.md <<'E'\ntext\nE\nsdh approve model");
    let reason = bash_denied(&w, "cat > spec/approvals/model.yaml <<'E'\ntext\nE").expect("拒否しない");
    println!("実際: {reason}");
    assert!(reason.contains("spec/approvals/model.yaml"));
}

#[test]
fn ac_0017_78_heredoc_write_example() {
    let w = plain();
    allowed(&w, &heredoc("cat > x.md <<'E'", "rm spec/approvals/model.yaml\necho x > spec/approvals/model.yaml", "E"));
}

#[test]
fn ac_0017_79_heredoc_executed() {
    let w = plain();
    let body = "sdh approve model";
    for head in [
        "bash <<'E'",
        "ssh host <<'E'",
        "cat <<'E' | bash",
        "cat <<'E' # x",
        "git -c alias.x='!sh' x <<'E'",
        "git x <<'E'",
        "cat <<'E' | git x",
        "cat <<'E' | git rebase -x sh HEAD~1",
        "cat <<'E' | gh x",
        "cat <<'E' | python3",
        "python3 -c 'x' <<'E'",
    ] {
        refused(&w, &heredoc(head, body, "E"));
    }
    refused(&w, &heredoc("sh <<E", body, "E"));
    for command in [
        format!("cat <<'E' |\n{body}\nE\nbash"),
        format!("cat <<'E' \\\n| bash\n{body}\nE"),
        format!("(cat <<'E'\n{body}\nE\n) | bash"),
        format!("{{\ncat <<'E'\n{body}\nE\n}} | bash"),
        format!("eval \"$(\ncat <<'E'\n{body}\nE\n)\""),
        format!("exec > >(bash)\ncat <<'E'\n{body}\nE"),
    ] {
        refused(&w, &command);
    }
}

#[test]
fn ac_0017_80_heredoc_not_one() {
    let w = plain();
    let body = "sdh approve model";
    refused(&w, &heredoc("cat <<'E'", body, "x"));
    for head in ["cat <<E''", "cat <<'E'x", "git commit -m \"<<E\"", "echo $((1<<E))", "cat <<<E", "echo $'a\\'<<E '", "cat ${x:-<<E }", "cat $[1<<E ]", "cat \"${x:-\" <<E \"}\""] {
        refused(&w, &heredoc(head, body, "E"));
    }
}

/// 二重引用符の中の置き換えと行の続きは、本文を読み飛ばさない。`$$` に続く引用符は、`$'…'` ではない。
#[test]
fn heredoc_double_quoted_and_process_number() {
    let w = plain();
    for head in ["cat <<'E' >\"$(bash >&2; echo x)\"", "cat <<'E' >\"$\\\n(bash >&2; echo x)\""] {
        refused(&w, &heredoc(head, "sdh approve model", "E"));
    }
    refused(&w, "echo $$'\\'; sdh approve model");
}

