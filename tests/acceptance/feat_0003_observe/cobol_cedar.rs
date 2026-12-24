//! NetCOBOL と Cedar の読み方。

use std::time::{Duration, Instant};

use sdh::observation::application::observe::observe_with;
use sdh::observation::domain::reading::cobol_text::{Replacement, lines, replace_all};
use sdh::observation::domain::source_files::SourcesInMemory;
use sdh::specification::application::load::load;

use super::observing::{A_AND_B, field, project, see, telescope};

#[test]
fn ac_0003_43_cob_call() {
    let source = [
        "       IDENTIFICATION DIVISION.",
        "       PROGRAM-ID. BIL001.",
        "       PROCEDURE DIVISION.",
        "       MAIN.",
        "           call 'bil900'.",
        "           CALL 'OUTER'.",
        "           CALL WS-P.",
        "           STOP RUN.",
        "      *    CALL 'BIL900'.",
    ]
    .join("\n");
    let o = see("netcobol", &[("src/a/domain/BIL001.cbl", &source), ("src/a/infra/BIL900.cbl", "       PROGRAM-ID. BIL900.\n")]);
    o.has("declares_program", "subject", "src/a/domain/BIL001.cbl.BIL001");
    o.expect("depends_on", "target via program source", &["src/a/infra/BIL900.cbl call bil900 src/a/domain/BIL001.cbl:5"]);
    o.expect_unobserved(&["src/a/domain/BIL001.cbl:7 の CALL WS-P｜呼び出す先を変数で渡していて、ソースから決まらない"]);
    assert!(!o.output.stdout.contains("OUTER"));
}

#[test]
fn ac_0003_44_cob_copy() {
    let source = [
        "       IDENTIFICATION DIVISION.",
        "       PROGRAM-ID. BIL001.",
        "       PROCEDURE DIVISION.",
        "           COPY BILSQL REPLACING ==:T:== BY ==INVOICE==.",
        "",
        "",
        "",
        "           COPY NONE.",
    ]
    .join("\n");
    let copybook = "           EXEC SQL SELECT A FROM :T:_H END-EXEC.\n";
    let field = field(&["lang: netcobol, by: telescope, copybook_paths: [src/copy]"], A_AND_B);
    let o = telescope(&project(&field, &[("src/a/domain/BIL001.cbl", &source), ("src/copy/BILSQL.cpy", copybook)]));
    o.expect("depends_on", "target via", &["src/copy/BILSQL.cpy copy"]);
    o.expect("sql", "subject op table source", &["src/a/domain/BIL001.cbl SELECT INVOICE_H src/copy/BILSQL.cpy:1"]);
    o.expect_unobserved(&["src/a/domain/BIL001.cbl:8 の COPY NONE｜登録集が copybook_paths に見つからない"]);
}

const COPYBOOKS: &str = "lang: netcobol, by: telescope, copybook_paths: [src/copy]";

/// 詳細の「COPY の入れ子」：10 を超えたら読むのをやめ、未観測にする。
#[test]
fn copy_nested_too_deep() {
    // プログラムが C01 を、C01 が C02 を…と、続けて COPY する。C11 の COPY が、10 を超える入れ子になる
    let observed = |last: usize| {
        let copy = |n: usize| format!("           COPY C{n:02}.\n");
        let mut files = vec![("src/a/domain/P.cbl".to_string(), format!("       PROGRAM-ID. P.\n{}", copy(1)))];
        files.extend((1..=last).map(|n| (format!("src/copy/C{n:02}.cpy"), if n < last { copy(n + 1) } else { String::new() })));
        let files: Vec<(&str, &str)> = files.iter().map(|(path, content)| (path.as_str(), content.as_str())).collect();
        telescope(&project(&field(&[COPYBOOKS], A_AND_B), &files))
    };
    let read: Vec<String> = (1..=11).map(|n| format!("src/copy/C{n:02}.cpy")).collect();
    let read: Vec<&str> = read.iter().map(String::as_str).collect();
    let within = observed(11);
    within.expect("depends_on", "target", &read);
    within.expect_unobserved(&[]);
    let over = observed(12);
    over.expect("depends_on", "target", &read);
    over.expect_unobserved(&["src/copy/C11.cpy:1 の COPY C12｜COPY の入れ子が深すぎる"]);
}

/// 詳細の「COPY の入れ子」：登録集を探す順。大文字と小文字を区別しない OS でも確かめられるよう、メモリーの中のファイルを読む。
#[test]
fn order_of_copybook_extensions() {
    let reader = COPYBOOKS.replace("[src/copy]", "[src/first, src/second]");
    let spec = load(project(&field(&[&reader], A_AND_B), &[]).path()).unwrap().spec;
    let in_order: Vec<String> =
        ["src/first", "src/second"].iter().flat_map(|folder| ["", ".cpy", ".CPY", ".cbl", ".CBL", ".cob", ".COB"].map(|x| format!("{folder}/BOOK{x}"))).collect();
    let mut sources = SourcesInMemory::new([("src/a/domain/P.cbl", "       PROGRAM-ID. P.\n           COPY BOOK.\n")]);
    sources.0.extend(in_order.iter().map(|path| (path.clone(), vec![])));
    // 見つかったものを消すと、次の順のものが見つかる
    for want in &in_order {
        let result = observe_with(&spec, &sources, "0.9.19");
        let found: Vec<&str> = result.facts.iter().filter(|f| f.predicate() == "depends_on").map(|f| f.text("target")).collect();
        println!("実際: 見つかった登録集={found:?}");
        assert_eq!(found, [want]);
        sources.0.remove(want);
    }
    let missing = observe_with(&spec, &sources, "0.9.19").unobserved;
    println!("実際: 未観測={missing:?}");
    assert!(missing.iter().any(|u| u.what == "src/a/domain/P.cbl:2 の COPY BOOK" && u.reason == "登録集が copybook_paths に見つからない"));
}

#[test]
fn ac_0003_45_cob_sql() {
    let statements = [
        "INSERT INTO t1 VALUES (1)",
        "UPDATE pay SET A=1",
        "DELETE FROM T2",
        "SELECT A INTO :B FROM T3",
        "COMMIT WORK",
        "INSERT INTO T4 SELECT A FROM T5",
    ];
    let sql: String = statements.iter().map(|s| format!("           EXEC SQL {s} END-EXEC.\n")).collect();
    let o = see("netcobol", &[("src/a/domain/A.cbl", &format!("       PROGRAM-ID. A.\n{sql}"))]);
    let want = ["effect data INSERT T1", "effect data UPDATE PAY", "effect data DELETE T2", "effect data SELECT T3", "effect data INSERT T4"];
    o.expect("sql", "kind axis op table", &want);
}

#[test]
fn ac_0003_46_cob_columns() {
    // 「注」は Shift_JIS で 2 バイト（2 桁）。73 桁目から後に CALL 'TAIL' がある
    let area = [b"           DISPLAY '".as_slice(), &b"\x92\x8d".repeat(20), b"'."].concat();
    let tail = [&area[..], &b" ".repeat(72 - area.len()), b"CALL 'TAIL'."].concat();
    let source = [
        &tail[..],
        b"      *    CALL 'COMMENT'.",
        b"      /    CALL 'COMMENT'.",
        b"      D    CALL 'COMMENT'.",
        b"      d    CALL 'COMMENT'.",
        b"           CALL 'REAL'.",
        b"      -    'X'.",
    ]
    .join(&b'\n');
    let found: Vec<(usize, String)> = lines(&source, "shift_jis", false).unwrap().into_iter().map(|l| (l.number, l.text)).collect();
    println!("実際: 行={found:?}");
    let texts: Vec<(usize, &str)> = found.iter().map(|(n, text)| (*n, text.trim())).collect();
    assert_eq!(texts, [(1, format!("DISPLAY '{}'.", "注".repeat(20)).as_str()), (6, "CALL 'REAL'.X'.")]);
}

#[test]
fn ac_0003_47_cob_free() {
    let field = field(&["lang: netcobol, by: telescope, format: free"], A_AND_B);
    let files = [("src/a/domain/A.cob", "PROGRAM-ID. A1. *> CALL 'B1'.\nCALL 'B1'.\n"), ("src/a/infra/B.cobol", "program-id. b1.\n")];
    telescope(&project(&field, &files)).expect("depends_on", "via target source", &["call src/a/infra/B.cobol src/a/domain/A.cob:2"]);
}

#[test]
fn ac_0003_48_cob_replace() {
    for (text, from, to, want) in [
        ("INSERT INTO :P:_HEADER", ":P:", "INV", "INSERT INTO INV_HEADER"),
        ("MOVE WS-A TO WS-AB", "WS-A", "WS-X", "MOVE WS-X TO WS-AB"),
    ] {
        let found = replace_all(text, &[Replacement { from: from.into(), to: to.into() }]);
        println!("実際: {text}={found}");
        assert_eq!(found, want);
    }
}

#[test]
fn ac_0003_49_cedar_types() {
    let schema = r#"namespace N {
  @doc("entity F;")
  entity U in [G] { type: String, name: String };
  entity A, B;
  type M = { n: Long };
  action "v" appliesTo { principal: U, resource: A };
}
"#;
    let folder = "src/a/domain";
    let files = [
        (format!("{folder}/x.cedarschema"), schema),
        (format!("{folder}/x.cedarschema.json"), "{}"),
        (format!("{folder}/p.cedar"), "permit(principal, action, resource);"),
    ];
    let o = see("cedar", &files.each_ref().map(|(path, content)| (path.as_str(), *content)));
    o.expect("is_unit", "subject name lang", &["src/a/domain/x.cedarschema x cedar"]);
    o.expect("declares_type", "name", &["U", "A", "B", "M"]);
}

#[test]
fn ac_0003_50_cedar_broken() {
    for schema in
        ["entity", "entity A {", "namespace X {", "type T =", "\"abc", "@doc(", "entity A, ", "} } ;", "action \"x\" appliesTo {"]
    {
        let start = Instant::now();
        see("cedar", &[("src/a/domain/x.cedarschema", schema)]);
        println!("実際: {schema:?} を読む時間={:?}", start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(1), "{schema}");
    }
}
