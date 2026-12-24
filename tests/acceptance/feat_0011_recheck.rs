//! FEAT-0011-RECHECK の受入テスト。
//!
//! go は、渡された引数を記録して、決めた出力を返すスクリプトに置き換える。本物の go は、書き換えた受領証のテストだけで使う。

use sdh::attestation::domain::receipt::Receipt;
use sdh::attestation::domain::rerun_filter::{rerun_command, rerunnable_tests};
use sdh::attestation::domain::same_pick::pick;

use crate::feat_0010_receipt::project::{ReceiptProject, receipt_of};
use crate::support::{Output, Workspace, strings};

/// 今のコミットに受領証がある案件。
fn project(receipt: Receipt) -> ReceiptProject {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.save_receipt(receipt);
    p
}

/// go をまねるスクリプト。
struct FakeGo(Workspace);

impl FakeGo {
    /// 標準出力に stdout を出し、code で終わる。
    fn new(stdout: &str, code: i32) -> FakeGo {
        let tools = Workspace::empty();
        let place = tools.path().display();
        tools.write("stdout", stdout);
        tools.write("bin/go", format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{place}/args'\ncat '{place}/stdout'\nexit {code}\n"));
        make_executable(&tools, "bin/go");
        FakeGo(tools)
    }

    /// PATH の先頭にこの go を置いて、sdh recheck を実行する。
    fn recheck(&self, p: &ReceiptProject, args: &[&str]) -> Output {
        let rest = std::env::var_os("PATH").unwrap();
        let path = std::env::join_paths([self.0.join("bin")].into_iter().chain(std::env::split_paths(&rest))).unwrap();
        p.in_child("recheck", args, &[("PATH", path.into_string().unwrap())])
    }

    /// go に渡った引数。起動されていなければ None。
    fn arguments(&self) -> Option<Vec<String>> {
        let given = self.0.join("args").exists().then(|| self.0.read("args").lines().map(str::to_string).collect());
        println!("実際: go の引数={given:?}");
        given
    }
}

fn make_executable(place: &Workspace, rel: &str) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(place.join(rel), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(not(unix))]
    let _ = (place, rel);
}

/// go test -json の出力。1 件は (パッケージ, テスト, 結果)。
fn events(outcomes: &[(&str, &str, &str)]) -> String {
    let line = |(package, test, outcome): &(&str, &str, &str)| format!("{{\"Action\":\"{outcome}\",\"Package\":\"{package}\",\"Test\":\"{test}\"}}\n");
    outcomes.iter().map(line).collect()
}

const GO_ALL: &[&str] = &["go", "test", "./..."];

#[test]
fn ac_0011_01_without_a_receipt() {
    let missing = "今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）\n";
    let none = ReceiptProject::new(&["AC@0001-01"]);
    let unreadable = ReceiptProject::new(&["AC@0001-01"]);
    unreadable.write(&format!(".sdh/attest/{}.json", unreadable.head()), "{ broken");
    let no_commit = ReceiptProject::without_git("", &["AC@0001-01"]);
    no_commit.workspace.init_git("dev@example.invalid");
    for (p, want) in [(none, missing), (unreadable, missing), (no_commit, "git のコミットが無い\n")] {
        let output = p.recheck(&[]);
        assert_eq!((output.code, output.stderr.as_str()), (1, want));
    }
}

#[cfg(unix)]
#[test]
fn ac_0011_02_dirty_receipt_is_not_rerun() {
    let p = project(Receipt { dirty: true, ..receipt_of(GO_ALL, &[("TestA", "pass")]) });
    let go = FakeGo::new(&events(&[("p", "TestA", "pass")]), 0);
    let output = go.recheck(&p, &[]);
    assert_eq!(output.code, 1);
    assert_eq!(output.stdout, "受領証は、コミットしていない変更がある状態で作られています。照合に使えません\n");
    assert_eq!(go.arguments(), None);
}

#[test]
fn ac_0011_03_other_commands_are_not_rerun() {
    let commands: [(&[&str], &str); 4] = [
        (&["mvn", "test"], "mvn test"),
        (&["sh", "-c", "go test ./..."], "sh -c go test ./..."),
        (&["go", "vet"], "go vet"),
        (&["cargo", "build"], "cargo build"),
    ];
    for (command, shown) in commands {
        let output = project(receipt_of(command, &[("a", "pass")])).recheck(&[]);
        let want = format!(
            "受領証のコマンド（{shown}）は go test・cargo test ではないので、再実行できません（再実行できるのは go test と cargo test だけ）\n"
        );
        assert_eq!((output.code, output.stdout), (1, want));
    }
}

const NO_TESTS: &str = "受領証に、再実行できるテストの結果がありません\n";

#[test]
fn ac_0011_04_no_test_to_rerun() {
    for tests in [&[("TestA", "skip")][..], &[("C#a", "pass"), ("P x#TestA", "pass")]] {
        let output = project(receipt_of(GO_ALL, tests)).recheck(&[]);
        assert_eq!((output.code, output.stdout.as_str()), (1, NO_TESTS));
    }
}

#[test]
fn ac_0011_05_names_that_can_be_rerun() {
    let chosen = |command: &[&str], tests: &[&str]| {
        let tests: Vec<(&str, &str)> = tests.iter().map(|test| (*test, "pass")).collect();
        let chosen = rerunnable_tests(&receipt_of(command, &tests));
        println!("実際: {chosen:?}");
        chosen
    };
    let go = ["TestA", "p/a#ExampleY", "p/a#FuzzZ", "p/a#TestX"];
    assert_eq!(chosen(&["go", "test"], &[&go[..], &["C#a"]].concat()), go);
    assert_eq!(chosen(&["cargo", "test"], &["t::a", "P#TestX"]), ["t::a"]);
}

#[test]
fn ac_0011_06_picks_the_same_tests() {
    let tests = strings(&["TestA", "TestB", "TestC", "TestD", "TestE"]);
    let picked = |count| {
        let picked = pick(&tests, "0123456789abcdef0123456789abcdef01234567", count);
        println!("実際: {count} 件={picked:?}");
        picked
    };
    assert_eq!(picked(2), ["TestA", "TestE"]);
    assert_eq!(picked(5), tests);
    assert_eq!(picked(6), tests);
}

#[cfg(unix)]
#[test]
fn ac_0011_07_number_of_tests_to_rerun() {
    let names: Vec<String> = (0..12).map(|n| format!("Test{n:02}")).collect();
    let tests: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "pass")).collect();
    let p = project(receipt_of(GO_ALL, &tests));
    let all: Vec<(&str, &str, &str)> = names.iter().map(|name| ("p", name.as_str(), "pass")).collect();
    for (args, want) in [(&[][..], 10), (&["--n", "3"], 3), (&["--n", "0"], 0), (&["--n", "-3"], 0)] {
        let output = FakeGo::new(&events(&all), 0).recheck(&p, args);
        assert_eq!(output.code, 0);
        assert!(output.stdout.contains(&format!("のテスト 12 件のうち {want} 件を再実行し")));
    }
    let go = FakeGo::new(&events(&all), 0);
    assert_eq!(go.recheck(&p, &["--n", "x"]).code, 2);
    assert_eq!(go.arguments(), None);
}

#[cfg(unix)]
#[test]
fn ac_0011_09_same_name_in_two_packages() {
    let p = project(receipt_of(GO_ALL, &[("p/a#TestX", "pass"), ("p/b#TestX", "pass")]));
    let go = FakeGo::new(&events(&[("p/a", "TestX", "pass"), ("p/b", "TestX", "pass")]), 0);
    let output = go.recheck(&p, &[]);
    assert_eq!(go.arguments().unwrap(), ["test", "-json", "-run", "^(TestX)$", "./..."]);
    assert_eq!(output.code, 0);
    assert!(output.stdout.contains("テスト 2 件のうち 2 件を再実行し、結果が一致しました"));
}

#[test]
fn ac_0011_10_cargo_command() {
    let rerun = |command: &str, tests: &[&str]| {
        let command: Vec<String> = command.split(' ').map(str::to_string).collect();
        let rerun = rerun_command(&command, &strings(tests)).unwrap().join(" ");
        println!("実際: {rerun}");
        rerun
    };
    assert_eq!(
        rerun("cargo test --workspace -- --skip slow --test-threads=2", &["tests::a", "b"]),
        "cargo test --workspace -- --test-threads=2 --exact tests::a b"
    );
    assert_eq!(rerun("cargo +nightly test -- --skip a --exact --nocapture", &["t::a"]), "cargo +nightly test -- --nocapture --exact t::a");
    assert_eq!(rerun("cargo test", &["t::a"]), "cargo test -- --exact t::a");
}

#[cfg(unix)]
#[test]
fn ac_0011_11_same_results() {
    let p = project(receipt_of(GO_ALL, &[("TestA", "pass"), ("TestB", "fail"), ("TestC", "skip")]));
    let output = FakeGo::new(&events(&[("p", "TestA", "pass"), ("p", "TestB", "fail")]), 1).recheck(&p, &[]);
    let want = format!("受領証（{}）のテスト 2 件のうち 2 件を再実行し、結果が一致しました\n", p.head());
    assert_eq!((output.code, output.stdout), (0, want));
}

#[cfg(unix)]
#[test]
fn ac_0011_12_different_results() {
    let p = project(receipt_of(GO_ALL, &[("TestA", "pass"), ("TestB", "fail")]));
    let output = FakeGo::new(&events(&[("p", "TestB", "pass")]), 0).recheck(&p, &[]);
    let want = "受領証と再実行の結果が合いません：TestA（受領証：pass、再実行：結果なし）、TestB（受領証：fail、再実行：pass）\n";
    assert_eq!((output.code, output.stdout.as_str()), (1, want));
}

/// 本物の go で失敗するテストを実行し、受領証を合格に書き換えても、再実行で見つかることを確かめる。
#[test]
fn ac_0011_13_rewritten_receipt() {
    let p = ReceiptProject::new(&["AC@0001-01"]);
    p.write("go.mod", "module example.com/t\n\ngo 1.22\n");
    p.write("a/a_test.go", "package a\n\nimport \"testing\"\n\nfunc TestOne(t *testing.T) { t.Fatal(\"x\") }\n");
    let commit = p.commit();
    p.attest(&["--", "go", "test", "-json", "./..."]);
    let text = p.receipt_text();
    assert_eq!(text.matches("\"TestOne\": \"fail\"").count(), 1);
    p.write(&format!(".sdh/attest/{commit}.json"), text.replace("\"TestOne\": \"fail\"", "\"TestOne\": \"pass\""));
    p.commit();
    let output = p.recheck(&[]);
    assert_eq!(output.code, 1);
    assert!(output.stdout.contains("TestOne（受領証：pass、再実行：fail）"));
}

#[test]
fn ac_0011_15_tests_are_checked_before_the_command() {
    let output = project(receipt_of(&["mvn", "test"], &[("com.shop.OrderTest#placesOrder", "pass")])).recheck(&[]);
    assert_eq!((output.code, output.stdout.as_str()), (1, NO_TESTS));
}

#[cfg(unix)]
#[test]
fn ac_0011_16_go_is_not_installed() {
    let p = project(receipt_of(GO_ALL, &[("TestA", "pass")]));
    let tools = Workspace::empty();
    let path = std::env::var_os("PATH").unwrap();
    let git = std::env::split_paths(&path).map(|dir| dir.join("git")).find(|git| git.is_file()).expect("git がありません");
    std::os::unix::fs::symlink(git, tools.join("git")).unwrap();
    let output = p.in_child("recheck", &[], &[("PATH", tools.path().to_str().unwrap().into())]);
    let want = "受領証と再実行の結果が合いません：TestA（受領証：pass、再実行：結果なし）\n";
    assert_eq!((output.code, output.stdout.as_str()), (1, want));
}

#[test]
fn ac_0011_08_go_arguments() {
    let rerun = |command: &str| {
        let command: Vec<String> = command.split(' ').map(str::to_string).collect();
        let rerun = rerun_command(&command, &strings(&["TestA", "TestB.x"])).unwrap().join(" ");
        println!("実際: {rerun}");
        rerun
    };
    let want = "go test -json -count=1 -run ^(TestA|TestB\\.x)$ ./... -v";
    assert_eq!(rerun("go test -count=1 -run X ./... -v"), want);
    assert_eq!(rerun("go test -count=1 -run=X ./... -v"), want);
    assert_eq!(rerun("go test -json -run X ./..."), "go test -json -run ^(TestA|TestB\\.x)$ ./...");
}

#[test]
fn ac_0011_14_go_value_in_the_next_argument() {
    let mut got = vec![];
    for command in ["go test -timeout 30s ./...", "go test -count 1 ./...", "go test -tags x ./..."] {
        let p = ReceiptProject::new(&["AC@0001-01"]);
        p.write("go.mod", "module example.com/t\n\ngo 1.22\n");
        p.write("a/a_test.go", "package a\n\nimport \"testing\"\n\nfunc TestA(t *testing.T) {}\nfunc TestB(t *testing.T) {}\n");
        p.commit();
        let command = command.replace("go test", "go test -json");
        let args: Vec<&str> = std::iter::once("--").chain(command.split(' ')).collect();
        p.attest(&args);
        p.commit();
        let output = p.recheck(&[]);
        let words: Vec<String> = command.split(' ').map(str::to_string).collect();
        let rerun = rerun_command(&words, &strings(&["TestA", "TestB"])).unwrap().join(" ");
        println!("実際: {rerun} 終了コード={}", output.code);
        let (option, value) = (&words[3], &words[4]);
        assert_eq!(rerun, format!("go test -json {option} -run ^(TestA|TestB)$ {value} ./..."));
        got.push((output.code, ["TestA", "TestB"].iter().all(|test| output.stdout.contains(&format!("{test}（受領証：pass、再実行：結果なし）"))), output.stdout.contains("2 件を再実行し、結果が一致しました")));
    }
    println!("実際: {got:?}");
    // -tags では、-run がタグの値として読まれ、選んだテストに絞られない
    assert_eq!(got, [(1, true, false), (1, true, false), (0, false, true)]);
}
