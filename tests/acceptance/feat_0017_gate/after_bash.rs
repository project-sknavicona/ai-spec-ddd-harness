//! Bash の実行の後の検査と、目視の誤り。
//! コマンドは実行せず、テストが代わりにファイルを書く。

use std::time::{Duration, SystemTime};

use sdh::observation::domain::source_digest::SourceDigest;

use super::project::*;
use crate::support::{Output, Workspace};

const START: &str = "Bash で、書いてはならない時点のファイルを書き換えました。";
const SCRIPT: &str = "python3 -c 'print(1)'";

/// 実行の前のフックを呼び、run でファイルを変え、実行の後のフックを呼ぶ。
pub fn around(w: &Workspace, change: impl FnOnce()) -> Output {
    assert_silent(&bash(SCRIPT).before(w, &Confirmed::default()));
    // ファイルの更新時刻は数ミリ秒の単位なので、開始時刻より確かに後にする
    std::thread::sleep(Duration::from_millis(20));
    change();
    bash(SCRIPT).after(w, &Confirmed::default())
}

/// 実行の間のスクリプトの代わりに、ファイルを書く。
fn touch(w: &Workspace, path: &str, content: &str) {
    w.write(path, content);
}

fn committed(w: &Workspace) {
    w.init_git("h@x");
    w.commit_all("始め");
}

#[test]
fn ac_0017_27_script_write() {
    let w = plain();
    w.write("src/before.go", "");
    let before = std::fs::File::options().write(true).open(w.join("src/before.go")).unwrap();
    before.set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
    let reason = blocked(&around(&w, || touch(&w, "src/by_python.go", ""))).unwrap();
    assert!(reason.starts_with(START));
    assert!(reason.contains("src/by_python.go") && !reason.contains("src/before.go"));
}

#[test]
fn ac_0017_28_deleted() {
    let w = plain();
    w.write("spec/examinations/field.yaml", "x\n").write("spec/approvals/model.yaml", "x\n");
    committed(&w);
    w.remove("spec/approvals/model.yaml");
    let reason = blocked(&around(&w, || w.remove("spec/examinations/field.yaml"))).unwrap();
    assert!(reason.contains("spec/examinations/field.yaml は sdh コマンドだけが書く記録です。AI は消しません"));
    assert!(!reason.contains("spec/approvals/model.yaml"));
}

#[test]
fn ac_0017_29_five_limit() {
    for (written, rest) in [(5, None), (9, Some("ほか 4 件"))] {
        let w = plain();
        let write_all = || (0..written).for_each(|i| touch(&w, &format!("src/f{i}.go"), ""));
        let reason = blocked(&around(&w, write_all)).unwrap();
        let listed: Vec<&str> = reason.split_once("書いてください：").unwrap().1.split('／').collect();
        println!("実際: 件数={}", listed.len());
        assert_eq!(listed.iter().filter(|item| item.starts_with("src/f")).count(), 5);
        assert_eq!(listed.get(5).copied(), rest);
        assert_eq!(listed.len(), if rest.is_some() { 6 } else { 5 });
    }
}

#[test]
fn ac_0017_30_no_mark() {
    for mark in [None, Some("いつか\n")] {
        let w = plain();
        if let Some(mark) = mark {
            w.write(".sdh/log/bash-start", mark);
        }
        w.write("src/a.go", "");
        assert_silent(&bash(SCRIPT).after(&w, &Confirmed::default()));
    }
}

#[test]
fn ac_0017_31_by_location() {
    let w = plain();
    let write_all = || [".sdh/attest/abc.json", "spec/reviews/model.yaml", "spec/resolutions/model.yaml"].iter().for_each(|path| touch(&w, path, "{}"));
    assert_silent(&around(&w, write_all));
}

#[test]
fn ac_0017_35_same_content() {
    let w = plain();
    w.write("src/a.go", "package a\n");
    committed(&w);
    assert_silent(&around(&w, || touch(&w, "src/a.go", "package a\n")));
    assert!(blocked(&around(&w, || touch(&w, "src/a.go", "package b\n"))).is_some());
}

#[test]
fn ac_0017_36_autocrlf() {
    let w = plain();
    w.write("src/a.go", "package a\n");
    committed(&w);
    w.git(&["config", "core.autocrlf", "true"]);
    assert_silent(&around(&w, || touch(&w, "src/a.go", "package a\r\n")));
}

const VISUAL: &str = ".sdh/visual/a.ndjson";

#[test]
fn ac_0017_37_invalid_line() {
    let w = plain();
    w.write(VISUAL, "{\"kind\":\"x\"}\n");
    let reason = blocked(&write_to(VISUAL).after(&w, &Confirmed::default()));
    assert_eq!(reason.as_deref(), Some(".sdh/visual/a.ndjson の目視に誤りがあります。直してください：1 行目：content が無いか、形が違う"));
}

#[test]
fn ac_0017_38_stale_ignored() {
    let w = plain();
    let digest = SourceDigest::of(b"old\n");
    let line = format!(
        r#"{{"kind":"effect","axis":"data","subject":"S","predicate":"p","content":{{"value":"v","evidence":{{"origin":"visual","source":"src/a.cs:1","digest":"{}"}}}}}}"#,
        digest.as_str()
    );
    w.write("src/a.cs", "new\n").write(VISUAL, line).write(".sdh/visual/b.ndjson", "{\"kind\":\"x\"}\n");
    assert_silent(&write_to(VISUAL).after(&w, &Confirmed::default()));
}
