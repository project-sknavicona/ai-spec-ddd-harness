//! FEAT-0015-DECISION の受入テストのうち、対処（sdh resolve）と受容（sdh accept）の記録。

use sdh::confirmation::domain::resolution::{Resolution, ResolutionRecords};
use sdh::confirmation::domain::waiver::Waiver;
use sdh::foundation::infrastructure::clock::today;
use sdh::verdict::domain::confirmed::SignoffStatus;
use sdh::verdict::domain::decision_point::resolution_key::ResolutionKey;

use super::support::Output;
use super::support::code_project::go_tests;
use super::support::confirming::*;
use super::support::spec_project::SpecProject;

const RESOLUTIONS: &str = "spec/resolutions/field.yaml";
const ACCEPTANCES: &str = "spec/acceptances.yaml";
const OUT: &str = "F6:field-out";

/// field の要判断事項が F6:field-out だけの案件。
fn with_out_of_field() -> Confirming {
    let field = "external_contracts: []\nout_of_field: [{ item: 決済, reason: r }]\n";
    Confirming::new(&full_project().replacing("spec/field.yaml", "external_contracts: []\n", field))
}

fn resolve(c: &Confirming, args: &[&str]) -> Output {
    c.run(AUTHOR, &[&["resolve"], args].concat(), "")
}

#[test]
fn ac_0015_57_resolve() {
    for pick in ["1", OUT] {
        let c = with_out_of_field();
        let title = c.points("field")[0].title.clone();
        assert_eq!(resolve(&c, &["--note", "決済を検査範囲に入れた", "field", pick]).code, 0);
        let written = c.0.read(RESOLUTIONS);
        println!("実際: {RESOLUTIONS}={written}");
        let head = "format: sdh/resolutions@1\nbundle: field\nentries:\n    - key: F6:field-out\n      rule: F6\n      title: ";
        assert!(written.starts_with(head));
        let keys: Vec<&str> = written.lines().skip(3).map(|line| line.trim_start_matches([' ', '-']).split(':').next().unwrap()).collect();
        assert_eq!(keys, ["key", "rule", "title", "how", "note", "by", "at", "via"]);
        let entry = &c.files().resolutions(&bundle("field")).unwrap().entries[0];
        let got = [&entry.title, &entry.how, &entry.note, &entry.by, &entry.via].map(String::as_str);
        assert_eq!(got, [title.as_str(), "fixed", "決済を検査範囲に入れた", AUTHOR, "resolve"]);
    }
}

#[test]
fn ac_0015_58_resolve() {
    let c = with_out_of_field();
    let key = ResolutionKey::written(OUT).unwrap();
    let past = vec![
        Resolution::accepted(&key, "題", "一つ目", AUTHOR, "2026-01-01T00:00:00Z", "examine"),
        Resolution::fixed(&key, "題", "二つ目", AUTHOR, "2026-01-02T00:00:00Z"),
    ];
    let mut records = ResolutionRecords::empty(&bundle("field"));
    records.add(&bundle("field"), past.clone());
    c.files().save_resolutions(&bundle("field"), &records).unwrap();
    assert_eq!(resolve(&c, &["--note", "直した", "field", OUT]).code, 0);
    let entries = c.files().resolutions(&bundle("field")).unwrap().entries;
    println!("実際: 対処={entries:#?}");
    assert_eq!((entries.len(), &entries[..2], entries[2].note.as_str()), (3, &past[..], "直した"));
    let listed = resolve(&c, &["field"]);
    let shown: Vec<&str> = listed.stdout.lines().filter(|line| line.contains("前の対処")).collect();
    assert_eq!((listed.code, shown.len()), (0, 3));
    for (line, note) in shown.iter().zip(["一つ目", "二つ目", "直した"]) {
        assert!(line.ends_with(note));
    }
}

#[test]
fn ac_0015_59_resolve() {
    let c = Confirming::new(&full_project());
    assert_eq!(c.points("field").len(), 0);
    let gone = resolve(&c, &["--note", "直した", "field", OUT]);
    assert!(gone.code == 0 && gone.stdout.contains("直して消えた項目として残しました"));
    let before = c.records();
    assert_eq!(resolve(&c, &["--note", "直した", "field", "abc"]).code, 2);
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0015_60_resolve() {
    let c = Confirming::new(&undecided_field());
    assert_eq!(c.points("field").len(), 2);
    let third = resolve(&c, &["--note", "直した", "field", "3"]);
    assert!(third.code == 2 && third.stderr.contains("field で決めることは 2 件です"));
    for args in [&["field", "1"][..], &["--note", " ", "field", "1"], &["--note", "直した"], &["--note", "直した", "field", "1", "2"]] {
        assert_eq!(resolve(&c, args).code, 2);
    }
    assert_eq!(c.records(), []);
}

/// 5 行目の要求が、どの要素に触れるかを書いていない、という警告がある案件。
fn blurred() -> SpecProject {
    full_project().touching("{ context: main }")
}

const BLUR: [&str; 4] = ["--law", "SPEC-BLUR", "--at", "spec/features/FEAT-0001.yaml:5"];

fn accept(c: &Confirming, more: &[&str], answer: &str) -> Output {
    c.run(AUTHOR, &[&["accept"], &BLUR[..], more].concat(), answer)
}

fn waivers(c: &Confirming) -> Vec<Waiver> {
    let waivers = c.files().waivers().unwrap().waivers;
    println!("実際: 受容={waivers:#?}");
    waivers
}

#[test]
fn ac_0015_61_accept() {
    let c = Confirming::new(&blurred());
    assert_eq!(accept(&c, &["--reason", "次のバージョンで直す"], "y\n").code, 0);
    let written = c.0.read(ACCEPTANCES);
    println!("実際: {ACCEPTANCES}={written}");
    assert!(written.starts_with("format: sdh/acceptances@1\nacceptances:\n    - law: SPEC-BLUR\n      trace: spec/features/FEAT-0001.yaml:5\n      message: "));
    let keys: Vec<&str> = written.lines().skip(2).map(|line| line.trim_start_matches([' ', '-']).split(':').next().unwrap()).collect();
    assert_eq!(keys, ["law", "trace", "message", "reason", "bundle", "by", "at"]);
    let waiver = &waivers(&c)[0];
    assert_eq!([&waiver.reason, &waiver.bundle, &waiver.by].map(String::as_str), ["次のバージョンで直す", "feature", AUTHOR]);
    assert!(waiver.message.starts_with("REQ-0001-01：どの集約・方針・流れに触れるかが書かれていません"));
}

#[test]
fn ac_0015_62_accept() {
    let c = Confirming::new(&blurred());
    let all = [&BLUR[..], &["--reason", "r"]].concat();
    let mut cases: Vec<Vec<&str>> = [0, 2, 4].map(|skipped| [&all[..skipped], &all[skipped + 2..]].concat()).to_vec();
    cases.push([&BLUR[..], &["--reason", "  "]].concat());
    for args in cases {
        let output = c.run_where(AUTHOR, &[&["accept"], &args[..]].concat(), "y\n", &|| Err("人の端末ではない".into()));
        assert!(output.code == 2 && output.stderr.starts_with("使い方: sdh accept --law"));
    }
    assert_eq!(c.records(), []);
}

#[test]
fn ac_0015_63_accept() {
    let project = blurred()
        .replacing("spec/flows/FLOW-0001.yaml", "carries: Money", "carries: Nothing")
        .with("go.mod", "module m\n\ngo 1.22\n")
        .with("src/main/domain/loan_test.go", &go_tests("domain", &["0009_01_Unknown"]));
    let c = Confirming::new(&project);
    for (law, at, want) in [
        ("SPEC-ID", "spec/flows/FLOW-0001.yaml:2", "エラーは受け容れられません"),
        ("SPEC-BLUR", "spec/features/FEAT-0001.yaml:1", "受け容れていない警告で、その法則と位置のものはありません"),
        ("AC-TEST", "src/main/domain/loan_test.go:3", "が、どの工程の工程成果物にも入っていません"),
    ] {
        let output = c.run(AUTHOR, &["accept", "--law", law, "--at", at, "--reason", "r"], "y\n");
        assert_eq!(output.code, 1);
        assert!(output.stderr.contains(want), "{want}");
    }
    assert_eq!(c.records(), []);
}

#[test]
fn ac_0015_64_accept() {
    let c = Confirming::new(&blurred());
    accept(&c, &["--reason", "r", "--until", "2999-12-31"], "y\n");
    let before = c.records();
    let output = accept(&c, &["--reason", "別の理由"], "n\n");
    assert!(output.code == 1 && output.stdout.ends_with("やめました\n"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0015_65_accept() {
    let earlier = ["field", "strategy", "model"];
    for with_verify in [false, true] {
        let c = Confirming::new(&blurred());
        c.confirmed(&[&earlier[..], &["feature", "verify"][..1 + usize::from(with_verify)]].concat());
        assert_eq!(accept(&c, &["--reason", "r"], "y\n").code, 0);
        assert!(earlier.iter().all(|name| c.is_valid(name)));
        assert_eq!(c.state("feature").status, SignoffStatus::Stale);
        let verify = c.state("verify");
        if with_verify {
            assert_eq!((verify.status, verify.reason.as_str()), (SignoffStatus::Stale, "前の工程（feature）の承認が有効でない"));
        } else {
            assert_eq!(verify.status, SignoffStatus::Missing);
        }
    }
}

#[test]
fn ac_0015_66_until() {
    let c = Confirming::new(&blurred());
    let today = today();
    let yesterday = chrono::NaiveDate::parse_from_str(&today, "%Y-%m-%d").unwrap().pred_opt().unwrap().to_string();
    let not_a_date = "--until は YYYY-MM-DD の日付です";
    for (until, want) in [(yesterday.as_str(), "より前です"), ("2999-02-30", not_a_date), ("2999/12/31", not_a_date)] {
        let output = accept(&c, &["--reason", "r", "--until", until], "y\n");
        assert!(output.code == 2 && output.stderr.contains(want));
    }
    assert_eq!(c.records(), []);
    assert_eq!(accept(&c, &["--reason", "r", "--until", &today], "y\n").code, 0);
    assert_eq!(waivers(&c)[0].until, today);
}

#[test]
fn ac_0015_67_until() {
    let c = Confirming::new(&blurred());
    accept(&c, &["--reason", "前の理由"], "y\n");
    let again = accept(&c, &["--reason", "後の理由"], "y\n");
    assert!(again.code == 1 && again.stderr.contains("期限の無い受容に期限を付けるときは --until"));
    // 期限は、実行日より後にする
    let until = "2999-03-31";
    assert_eq!(accept(&c, &["--reason", "後の理由", "--until", until], "y\n").code, 0);
    let got: Vec<_> = waivers(&c).into_iter().map(|w| (w.reason, w.until)).collect();
    assert_eq!(got, [("後の理由".to_string(), until.to_string())]);
}

#[test]
fn ac_0015_68_until() {
    let c = Confirming::new(&blurred());
    let waiver = |law: &str, trace: &str, bundle: &str| {
        format!("    - law: {law}\n      trace: {trace}\n      message: m\n      reason: r\n      bundle: {bundle}\n      by: a\n      at: x\n")
    };
    let (z, field, later) = (waiver("Z", "a:1", "feature"), waiver("Z", "a:1", "field"), waiver("A", "b:1", "feature"));
    c.0.write(ACCEPTANCES, format!("format: sdh/acceptances@1\nacceptances:\n{z}{field}{later}"));
    assert_eq!(accept(&c, &["--reason", "r"], "y\n").code, 0);
    let got: Vec<_> = waivers(&c).into_iter().map(|w| (w.bundle, w.law)).collect();
    let want = [("feature", "A"), ("feature", "SPEC-BLUR"), ("feature", "Z"), ("field", "Z")];
    assert_eq!(got, want.map(|(bundle, law)| (bundle.to_string(), law.to_string())));
}

#[test]
fn ac_0015_69_until() {
    let c = Confirming::new(&blurred());
    let waiver = |law: &str, until: &str| {
        format!("    - law: {law}\n      trace: a:1\n      message: m\n      reason: r\n      bundle: field\n      by: a\n      at: x\n{until}")
    };
    let (good, bad) = (waiver("A", ""), waiver("B", "      until: \"2027-02-30\"\n"));
    c.0.write(ACCEPTANCES, format!("format: sdh/acceptances@1\nacceptances:\n{good}{bad}"));
    let read = c.files().waivers();
    println!("実際: 読んだ結果={read:?}");
    assert!(read.unwrap_err().contains("until（2027-02-30）が YYYY-MM-DD の日付ではありません"));
    assert!(c.with(|p| p.waiver_entries()).is_err());
}

#[test]
fn ac_0015_76_until() {
    let c = Confirming::new(&blurred());
    accept(&c, &["--reason", "前の理由", "--until", "2999-12-31"], "y\n");
    assert_eq!(accept(&c, &["--reason", "後の理由"], "y\n").code, 0);
    let got: Vec<_> = waivers(&c).into_iter().map(|w| (w.reason, w.until)).collect();
    assert_eq!(got, [("後の理由".to_string(), String::new())]);
    assert!(!c.0.read(ACCEPTANCES).contains("until"));
}

#[test]
fn ac_0015_77_accept() {
    // 触れる要素を書いていない警告と、検証できない語の警告が、同じ要求に出る
    let c = Confirming::new(&blurred().replacing(FEATURE, "ears: e\n", "ears: 適切に知らせる\n"));
    let output = accept(&c, &["--reason", "r"], "y\n");
    assert_eq!((output.code, output.stdout.matches("[y/N]").count()), (0, 1));
    let messages: Vec<String> = waivers(&c).into_iter().map(|w| w.message).collect();
    assert!(messages.len() == 2 && messages[0] != messages[1]);

    let c = Confirming::new(&blurred());
    assert_eq!(c.run("", &[&["accept"], &BLUR[..], &["--reason", "r"]].concat(), "y\n").code, 0);
    assert_eq!(waivers(&c)[0].by, "");
}

/// field の要判断事項が、割り当ての無い include の F1:field-scope だけになる案件。
fn unplaced(include: &str) -> SpecProject {
    full_project().replacing("spec/field.yaml", "include: [src/**]", &format!("include: [{include}]"))
}

const SCOPE: &str = "F1:field-scope";

/// 項目の一覧と、鍵で選んで記録した題名。項目そのものは feat_0015_decision.rs で調べる。
#[test]
fn ac_0015_70_key_of_two_items() {
    let c = Confirming::new(&unplaced("src/**, tools/**, scripts/**"));
    let listed = resolve(&c, &["field"]).stdout;
    let lines: Vec<&str> = listed.lines().collect();
    assert_eq!((lines.len(), lines[0], lines[2]), (4, "決めること 1　F1:field-scope", "決めること 2　F1:field-scope"));
    assert!(lines[1].contains("tools/**") && lines[3].contains("scripts/**"));
    assert_eq!(resolve(&c, &["--note", "直した", "field", SCOPE]).code, 0);
    let entries = c.files().resolutions(&bundle("field")).unwrap().entries;
    assert_eq!(entries.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), [lines[1].trim_start()]);
}

#[test]
fn ac_0015_71_key_of_an_added_item() {
    let c = Confirming::new(&unplaced("src/**, tools/**"));
    let asked = |c: &Confirming, answer: &str| c.run(AUTHOR, &["examine", "field", "-y"], answer);
    // 前の対処が無ければ、理由を聞く
    assert!(asked(&c, "").stdout.contains("理由："));
    c.settle(&["field"]);
    c.replace("spec/field.yaml", "tools/**", "tools/**, scripts/**");
    c.commit_as(AUTHOR);
    assert_eq!(c.points("field").iter().map(|p| p.key.to_string()).collect::<Vec<_>>(), [SCOPE, SCOPE]);
    let output = asked(&c, "");
    assert_eq!((output.code, output.stdout.matches("理由：").count()), (0, 0));
    assert!(output.stdout.contains("2 件は、前にそのままでよいと決めたので、聞き直しません"));
}
