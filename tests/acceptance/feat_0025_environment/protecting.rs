//! 環境の記録の保護と、受領証の引き継ぎ。

use std::time::Duration;

use super::*;
use crate::feat_0010_receipt::project::ReceiptProject;
use crate::feat_0017_gate::project::{Confirmed, Tool, assert_silent, bash, blocked, denied, plain, write_to};
use crate::support::repo_file;

#[test]
fn ac_0025_55_protect() {
    let w = plain();
    for (name, argument) in [("Write", "file_path"), ("Edit", "file_path"), ("MultiEdit", "file_path"), ("NotebookEdit", "notebook_path")] {
        let reason = denied(&Tool { name, argument, ..write_to(LINUX) }.before(&w, &Confirmed::default()));
        assert_eq!(reason, Some(format!("{LINUX} は sdh コマンドだけが書く記録です。AI は書き換えません")), "{name}");
    }
    let owners = repo_file("templates/github/CODEOWNERS");
    let line = owners.lines().find(|l| l.starts_with("/.sdh/env/ "));
    println!("実際: CODEOWNERS の行={line:?}");
    assert!(line.is_some_and(|l| l.contains('@')));
}

#[test]
fn ac_0025_56_receipt() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.write(LINUX, "{}\n");
    p.attest(&["--", "true"]);
    assert!(!p.receipt().dirty);
    let tested = p.head();
    p.commit();
    assert_ne!(p.head(), tested);
    assert_eq!(p.current().found().map(|f| f.commit.clone()), Some(tested));
}

#[test]
fn ac_0025_58_bash() {
    let w = plain();
    w.write(LINUX, "{}\n").init_git("h@x").commit_all("始め");
    let reason = denied(&bash(&format!("echo x > {LINUX}")).before(&w, &Confirmed::default()));
    assert!(reason.is_some_and(|r| r.contains(LINUX)));
    let around = |command: &str, change: &dyn Fn()| {
        assert_silent(&bash(command).before(&w, &Confirmed::default()));
        // ファイルの更新時刻は数ミリ秒の単位なので、開始時刻より確かに後にする
        std::thread::sleep(Duration::from_millis(20));
        change();
        bash(command).after(&w, &Confirmed::default())
    };
    let attested = around("sdh env attest --environment linux --manual ENV-0001=pass", &|| {
        w.write(LINUX, "{ \"x\": 1 }\n");
    });
    assert_silent(&attested);
    let reason = blocked(&around("python3 -c 'print(1)'", &|| w.remove(LINUX)));
    assert!(reason.is_some_and(|r| r.contains(LINUX)));
}
