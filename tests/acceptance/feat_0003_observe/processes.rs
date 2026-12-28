//! プロセスを起動する書き方（runs_process）の読み方。

use super::observing::{A_AND_B, field, project, see, telescope};

#[test]
fn ac_0003_64_java_process() {
    let a = r#"package x.infra;
import java.util.List;
class A {
  void f() throws Exception {
    new ProcessBuilder("ls").start();
    new ProcessBuilder("ls").start();
    Runtime.getRuntime().exec("ls");
    Runtime rt = Runtime.getRuntime();
    rt.exec("ls");
  }
}
"#;
    let b = r#"package x.b;
import com.example.ProcessBuilder;
class B {
  int f(Db db) { new ProcessBuilder(); db.exec("x"); return Runtime.getRuntime().availableProcessors(); }
}
"#;
    let o = see("java", &[("src/a/infra/A.java", a), ("src/b/domain/B.java", b)]);
    let row = |name: &str, line: usize| format!("src/a/infra {name} java a infrastructure src/a/infra/A.java:{line}");
    o.expect("runs_process", "subject target lang from_context from_layer source", &[&row("java.lang.ProcessBuilder", 5), &row("java.lang.Runtime.exec", 7)]);

    // 同じパッケージの同じ名前の型は除き、完全な名前なら除かない。変数だけの exec も読む
    let own = [
        ("src/a/infra/ProcessBuilder.java", "package x.infra;\nclass ProcessBuilder {}\n"),
        ("src/a/infra/A.java", "package x.infra;\nclass A { Object o = new ProcessBuilder(); }\n"),
        ("src/b/domain/B.java", "package x.b;\nclass B { void f(Runtime r) { new java.lang.ProcessBuilder(); this.r.exec(\"x\"); } }\n"),
    ];
    see("java", &own).expect("runs_process", "subject target", &["src/b/domain java.lang.ProcessBuilder", "src/b/domain java.lang.Runtime.exec"]);
}

#[test]
fn ac_0003_65_ts_process() {
    let b = "import { spawn } from './own'\nconst Bun = own()\n/x/.exec(s)\nspawn('ls')\nBun.spawn(['ls'])\n";
    let o = see(
        "typescript",
        &[
            ("src/a/infra/f1.ts", "import { spawn as run } from 'node:child_process'\nrun('ls')\n"),
            ("src/a/infra/f2.ts", "import * as cp from 'child_process'\ncp.execFile('ls')\n"),
            ("src/a/infra/f3.ts", "const { execSync } = require('child_process')\nexecSync('ls')\n"),
            ("src/a/infra/f4.ts", "import { exec } from 'child_process'\n"),
            ("src/a/infra/f5.ts", "Bun.spawn(['ls'])\nnew Deno.Command('ls')\n"),
            ("src/a/infra/f6.ts", "import cp from 'child_process'\ncp.fork('x')\n"),
            ("src/a/infra/f7.ts", "const { spawnSync: go } = await import('child_process')\ngo('ls')\n"),
            ("src/b/domain/b.ts", b),
            ("src/b/domain/own.ts", "export function spawn(x: string) {}\n"),
        ],
    );
    let want = [
        "src/a/infra/f1.ts child_process.spawn src/a/infra/f1.ts:2",
        "src/a/infra/f2.ts child_process.execFile src/a/infra/f2.ts:2",
        "src/a/infra/f3.ts child_process.execSync src/a/infra/f3.ts:2",
        "src/a/infra/f5.ts Bun.spawn src/a/infra/f5.ts:1",
        "src/a/infra/f5.ts Deno.Command src/a/infra/f5.ts:2",
        "src/a/infra/f6.ts child_process.fork src/a/infra/f6.ts:2",
        "src/a/infra/f7.ts child_process.spawnSync src/a/infra/f7.ts:2",
    ];
    o.expect("runs_process", "subject target source", &want);

    // ほかの読み込み方と、型だけの読み込み
    let files = [
        ("src/a/infra/g1.ts", "import cp = require('child_process')\ncp.exec('ls')\n"),
        ("src/a/infra/g2.ts", "require('child_process').spawn('ls')\n"),
        ("src/a/infra/g3.ts", "import type { exec } from 'child_process'\nlet f: typeof exec\n"),
        ("src/a/infra/g4.ts", "import { exec } from 'child_process'\nconst run = promisify(exec)\nconst o = { exec: 1 }\n"),
    ];
    let want = ["src/a/infra/g1.ts:2 child_process.exec", "src/a/infra/g2.ts:1 child_process.spawn", "src/a/infra/g4.ts:2 child_process.exec"];
    see("typescript", &files).expect("runs_process", "source target", &want);

    // 自分で決めた Bun・Deno は除く。型だけの declare は除かない
    let files = [
        ("src/a/infra/h1.ts", "import { a, Deno } from './shim'\nnew Deno.Command('ls')\n"),
        ("src/a/infra/h2.ts", "const { x: Bun } = own()\nBun.spawn(['ls'])\n"),
        ("src/a/infra/h3.ts", "import { Bun as B } from './shim'\ndeclare const Deno: any\nBun.spawn(['ls'])\nDeno.run({})\n"),
        ("src/a/infra/h4.ts", "if (import.meta.main) {\n  Bun.spawn(['ls'])\n}\n"),
        ("src/a/infra/h5.ts", "const dir = import.meta.dir\nnew Deno.Command('ls')\n"),
        ("src/a/infra/shim.ts", "export const a = 1\n"),
    ];
    let want = ["h3.ts:3 Bun.spawn", "h3.ts:4 Deno.run", "h4.ts:2 Bun.spawn", "h5.ts:2 Deno.Command"].map(|w| format!("src/a/infra/{w}"));
    see("typescript", &files).expect("runs_process", "source target", &want.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn ac_0003_66_py_process() {
    let o = see(
        "python",
        &[
            ("src/a/infra/f1.py", "import subprocess as sp\nsp.run(['ls'])\nsp.Popen(['ls'])\n"),
            ("src/a/infra/f2.py", "from subprocess import check_output as out\nout(['ls'])\n"),
            ("src/a/infra/f3.py", "import os\nos.system('ls')\nos.path.join('a')\n"),
            ("src/a/infra/f4.py", "import subprocess\n"),
            ("src/a/infra/f5.py", "from subprocess import *\ncall(['ls'])\n"),
            ("src/b/domain/subprocess.py", "def run(x): pass\n"),
            ("src/b/domain/b.py", "from . import subprocess\nsubprocess.run(1)\nself.system('x')\n"),
        ],
    );
    let want = ["f1.py:2 subprocess.run", "f1.py:3 subprocess.Popen", "f2.py:2 subprocess.check_output", "f3.py:2 os.system", "f5.py:2 subprocess.call"];
    o.expect("runs_process", "source target", &want.map(|w| format!("src/a/infra/{w}")).iter().map(String::as_str).collect::<Vec<_>>());

    // 関数の中の import、かっこで並べた import、名前付きの引数
    let source = "def f():\n    from subprocess import (\n        run,\n        Popen as P,\n    )\n    P(['ls'])\n    g(run=1)\nimport os.path\nos.popen('ls')\nimport os.path as p\np.system('x')\n";
    see("python", &[("src/a/infra/g.py", source)]).expect("runs_process", "source target", &["src/a/infra/g.py:6 subprocess.Popen", "src/a/infra/g.py:9 os.popen"]);
}

#[test]
fn ac_0003_67_cob_process() {
    let a = "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. A.\n       PROCEDURE DIVISION.\n       MAIN.\n           CALL 'system'.\n           CALL \"SYSTEM\".\n           CALL 'OUTER'.\n           CALL WS-P.\n";
    let c = "       IDENTIFICATION DIVISION.\n       PROGRAM-ID. C.\n       PROCEDURE DIVISION.\n       MAIN.\n           COPY RUN.\n";
    let files = [
        ("src/a/domain/A.cbl", a),
        ("src/b/domain/C.cbl", c),
        ("src/copy/RUN.cpy", "           CALL 'WinExec'.\n"),
        ("src/b/domain/B.cbl", "       PROGRAM-ID. B.\n           CALL 'POPEN'.\n"),
        ("src/a/infra/P.cbl", "       PROGRAM-ID. POPEN.\n"),
    ];
    let o = telescope(&project(&field(&["lang: netcobol, by: telescope, copybook_paths: [src/copy]"], A_AND_B), &files));
    o.expect("runs_process", "subject target source", &["src/a/domain/A.cbl SYSTEM src/a/domain/A.cbl:5", "src/b/domain/C.cbl WINEXEC src/copy/RUN.cpy:1"]);
    o.has("depends_on", "subject target", "src/b/domain/B.cbl src/a/infra/P.cbl");
    assert!(o.unobserved().contains(&"src/a/domain/A.cbl:8 の CALL WS-P｜呼び出す先を変数で渡していて、ソースから決まらない".to_string()));
}

#[test]
fn ac_0003_68_rs_process() {
    let o = see(
        "rust",
        &[
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/lib.rs", ""),
            ("src/a/infra/f1.rs", "use std::process::Command;\nfn f() { Command::new(\"ls\"); }\n"),
            ("src/a/infra/f2.rs", "use std::process::{self, Command as Cmd};\nfn f() { Cmd::new(\"ls\"); process::exit(1) }\n"),
            ("src/a/infra/f3.rs", "fn f() { tokio::process::Command::new(\"ls\"); }\n"),
            ("src/a/infra/f4.rs", "use std::process::Command;\n"),
            ("src/a/infra/f5.rs", "use std::process;\nfn f() { process::Command::new(\"ls\"); }\n"),
            ("src/b/domain/b.rs", "use clap::Command;\nfn f() { Command::new(\"x\"); std::process::exit(1) }\n"),
        ],
    );
    let want = ["f1.rs:2 std::process::Command", "f2.rs:2 std::process::Command", "f3.rs:1 tokio::process::Command", "f5.rs:2 std::process::Command"];
    o.expect("runs_process", "source target", &want.map(|w| format!("src/a/infra/{w}")).iter().map(String::as_str).collect::<Vec<_>>());

    // `*` と、入れ子のモジュール（親の use は効かない）
    let source = "use std::process::*;\nfn f() { Command::new(\"ls\"); }\nmod inner {\n    fn g() { Command::new(\"x\"); }\n}\n";
    see("rust", &[("src/a/infra/g.rs", source)]).expect("runs_process", "source target", &["src/a/infra/g.rs:2 std::process::Command"]);

    // 関数の中の use と、`=>` の後の `::`
    let files = [
        ("src/a/infra/h1.rs", "fn f() {\n    use std::process::{Command, Stdio};\n    Command::new(\"ls\");\n}\n"),
        ("src/a/infra/h2.rs", "fn f() {\n    use std::process::*;\n    Command::new(\"ls\");\n}\n"),
        ("src/a/infra/h3.rs", "fn f() {\n    use std::process::Command;\n}\n"),
        ("src/a/infra/h4.rs", "fn f(x: u8) {\n    match x {\n        _ => ::std::process::Command::new(\"ls\"),\n    };\n}\n"),
        ("src/a/infra/h5.rs", "fn f() {\n    use std::process::Command as Cmd;\n    Cmd::new(\"ls\");\n}\n"),
    ];
    let want = ["h1.rs:3", "h2.rs:3", "h4.rs:3", "h5.rs:3"].map(|at| format!("src/a/infra/{at} std::process::Command"));
    see("rust", &files).expect("runs_process", "source target", &want.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn ac_0003_69_process_not_test() {
    let readers = ["go", "java", "typescript", "python", "rust"].map(|lang| format!("lang: {lang}, by: telescope"));
    let contexts = format!("{A_AND_B}\n    - {{ match: \"src/test/**\", context: a, layer: domain }}");
    let files = [
        ("go.mod", "module x\n"),
        ("src/a/domain/x.go", "package domain\n\nimport \"os/exec\"\n\nvar _ = exec.Command\n"),
        ("src/test/java/A.java", "package t;\nclass A { Object o = new ProcessBuilder(); }\n"),
        ("src/a/domain/a.test.ts", "import { spawn } from 'child_process'\nspawn('ls')\n"),
        ("src/a/domain/test_a.py", "import subprocess\nsubprocess.run(1)\n"),
        ("src/a/domain/r.rs", "#[cfg(test)]\nmod tests {\n    use std::process::Command;\n    fn f() { Command::new(\"ls\"); }\n}\n"),
    ];
    let o = telescope(&project(&field(&readers.each_ref().map(String::as_str), &contexts), &files));
    o.expect("runs_process", "subject target", &[]);
    o.expect("imports_external", "subject target", &["src/a/domain os/exec"]);
}

/// 詳細の一覧にある名前を、すべて見つける。
#[test]
fn ac_0003_64_68_every_listed_name() {
    let python = [
        ("subprocess", "run call check_call check_output Popen getoutput getstatusoutput"),
        ("os", "system popen startfile posix_spawn posix_spawnp execl execle execlp execlpe execv execve execvp execvpe"),
        ("os", "spawnl spawnle spawnlp spawnlpe spawnv spawnve spawnvp spawnvpe"),
        ("asyncio", "create_subprocess_exec create_subprocess_shell"),
        ("pty", "spawn"),
    ];
    for (module, names) in python {
        let calls: String = names.split(' ').map(|name| format!("{module}.{name}(x)\n")).collect();
        let want: Vec<String> = names.split(' ').map(|name| format!("{module}.{name}")).collect();
        let source = format!("import {module}\n{calls}");
        see("python", &[("src/a/infra/a.py", &source)]).expect("runs_process", "target", &want.iter().map(String::as_str).collect::<Vec<_>>());
    }

    let node = ["exec", "execFile", "execFileSync", "execSync", "fork", "spawn", "spawnSync"].map(|name| format!("cp.{name}"));
    let built_in = ["Bun.spawn", "Bun.spawnSync", "Deno.Command", "Deno.run"].map(String::from);
    let names = [&node[..], &built_in[..]].concat();
    let source = format!("import * as cp from 'child_process'\n{}", names.iter().map(|name| format!("{name}('x')\n")).collect::<String>());
    let want: Vec<String> = names.iter().map(|name| name.replace("cp.", "child_process.")).collect();
    see("typescript", &[("src/a/infra/a.ts", &source)]).expect("runs_process", "target", &want.iter().map(String::as_str).collect::<Vec<_>>());

    let cobol = "SYSTEM POPEN EXECL EXECLE EXECLP EXECV EXECVE EXECVP POSIX_SPAWN POSIX_SPAWNP WINEXEC CREATEPROCESSA CREATEPROCESSW \
                 SHELLEXECUTEA SHELLEXECUTEW SHELLEXECUTEEXA SHELLEXECUTEEXW";
    let names: Vec<&str> = cobol.split_whitespace().collect();
    let source = format!("       PROGRAM-ID. A.\n{}", names.iter().map(|name| format!("           CALL '{name}'.\n")).collect::<String>());
    see("netcobol", &[("src/a/domain/A.cbl", &source)]).expect("runs_process", "target", &names);

    let source = "use tokio::process::*;\nfn f() { Command::new(\"ls\"); ::std::process::Command::new(\"ls\"); }\n";
    see("rust", &[("src/a/infra/a.rs", source)]).expect("runs_process", "target", &["std::process::Command", "tokio::process::Command"]);
}
