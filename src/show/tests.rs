use super::*;
use crate::check::TempDir;
use crate::spec;
use std::collections::BTreeSet;

fn spec_with(files: &[(&str, &str)]) -> (TempDir, Spec) {
    let d = TempDir::new("sdh-show").unwrap();
    for (p, s) in files {
        let path = d.path().join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, s).unwrap();
    }
    let (s, _) = spec::load(d.path()).unwrap();
    (d, s)
}

const MAP: &str = "format: sdh/context-map@1\ncontexts:\n  - { name: a, title: A }\n  - { name: b, title: B }\n";

fn rules(qs: &[Question]) -> Vec<&str> {
    qs.iter().map(|q| q.rule).collect()
}

#[test]
fn field_rules() {
    let field = r#"format: sdh/field@1
contexts: [a, b, c]
laws: [project/*]
code:
  include: [src/**, test/**]
  readers:
    - { lang: cedar, by: visual, extensions: [.cedarschema] }
  contexts:
    # 決まった置き場所
    - { match: "src/a/domain/**", context: a, layer: domain }
    - { match: "src/a/app/**",    context: a, layer: app }
    - { match: "src/b/domain/**", context: b, layer: domain }
    - { match: "src/b/schema/**", context: b, layer: domain }  # 例外
out_of_field:
  - { item: 外部の振る舞い, reason: ソースが無い }
"#;
    let (_d, s) = spec_with(&[("spec/field.yaml", field), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    assert_eq!(rules(&v.questions), vec!["F1", "F2", "F3", "F4", "F5", "F6"]);
    assert!(v.questions[0].title.contains("`test/**`"));
    assert!(v.questions[1].title.contains("`c`"));
    assert!(v.questions[2].title.contains("`src/b/schema/**`"));
    assert_eq!(v.questions[5].items, vec![("外部の振る舞い".to_string(), "ソースが無い".to_string())]);

    // 全体には、YAML のコメントがそのまま出る
    let html = page(&s, &v);
    assert!(html.contains("# 決まった置き場所"));
    assert!(html.contains("# 例外"));
    // 要チェック項目は本文（全体解説）に出さず、別のページと審査・承認の端末に出す
    assert!(!html.contains("要チェック項目"));
    // 要チェック項目のページは、各項目から全体解説の本文の場所へ移れる
    let cp = checks_page(&v);
    assert!(with_notice(&cp, "N").contains("<main class=\"solo\"><div class=\"notice\">N</div>"));
    assert!(cp.contains("要チェック項目") && cp.contains("href=\"/b/field#"), "{cp}");
    let t = checks_text(&v);
    assert!(t.contains("1. ") && t.contains("勧める案"), "{t}");
    assert!(!t.contains("決まった置き場所"));
}

#[test]
fn field_without_questions() {
    let field = r#"format: sdh/field@1
contexts: [a]
laws: [builtin/*]
code:
  include: [src/**]
  contexts:
    - { match: "src/a/**", context: a, layer: domain }
"#;
    let (_d, s) = spec_with(&[("spec/field.yaml", field), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    assert!(v.questions.is_empty());
    assert!(!page(&s, &v).contains("要チェック項目"));
}

#[test]
fn strategy_rules() {
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "strategy").unwrap();
    assert_eq!(rules(&v.questions), vec!["S1"]);
    assert!(page(&s, &v).contains("<svg"));

    let map = r#"format: sdh/context-map@1
contexts:
  - { name: a }
  - { name: b }
  - { name: c }
relations:
  - id: REL-0001
    upstream: a
    downstream: b
    pattern: customer-supplier
    translations:
      - id: TR-0001
        value: Money
        source: raw
        from: { rounding: half_up, applied_at: per_line }
        to:   { rounding: floor,   applied_at: per_line }
        rationale: 会計の決まり
"#;
    let flow = r#"format: sdh/flow@1
id: FLOW-0001
title: 通し
carries: Money
steps:
  - { context: a }
  - { context: b, via: REL-0001 }
end_to_end:
  - { id: E2E-0001, statement: 一致する, tolerance: 0, rationale: 請求と計上を揃える }
"#;
    let gl = r#"format: sdh/glossary@1
terms:
  - term: 金額
    meanings:
      - { context: a, definition: 明細の合計 }
      - { context: b, definition: 切り捨てた額 }
"#;
    let (_d, s) = spec_with(&[
        ("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b, c]\n"),
        ("spec/strategic/context-map.yaml", map),
        ("spec/flows/FLOW-0001.yaml", flow),
        ("spec/strategic/glossary.yaml", gl),
    ]);
    let v = build(&s, "strategy").unwrap();
    assert_eq!(rules(&v.questions), vec!["S2", "S3", "S4", "S6"]);
    assert_eq!(v.questions[1].evidence[0], ("rounding".to_string(), "half_up → floor".to_string()));
    assert_eq!(v.questions[2].evidence[0], ("許容差".to_string(), "0".to_string()));
}

const CHANGE_BASE: &[(&str, &str)] = &[
    ("spec/harness.yaml", "format: sdh/harness@1\n"),
    ("spec/strategic/context-map.yaml", MAP),
    ("spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Order\n"),
    ("spec/laws.yaml", "format: sdh/laws@1\nlaws:\n  - id: LAW-0001\n    title: t\n    forbid: { kind: relation, subject: { context: a }, predicate: depends_on, object: { context: b } }\n    rationale: r\n"),
    (
        "spec/flows/FLOW-0001.yaml",
        "format: sdh/flow@1\nid: FLOW-0001\ntitle: 精算\ncarries: Money\nsteps:\n  - { context: a }\n  - { context: b }\nend_to_end:\n  - { id: E2E-0001, statement: 一致する, rationale: r }\n",
    ),
];

fn change_spec(field: &str, change: &str) -> (TempDir, Spec) {
    let mut files = CHANGE_BASE.to_vec();
    files.push(("spec/field.yaml", field));
    files.push(("spec/changes/CHG-0001.yaml", change));
    spec_with(&files)
}

#[test]
fn change_rules() {
    // 物差し（通しの約束・法則・コンテキスト）を変え、たどれない部分（視野外）があり、削除で、原因の種類が無い：C1〜C4 がすべて出る
    let (_d, s) = change_spec(
        "format: sdh/field@1\ncontexts: [a, b]\nout_of_field:\n  - { item: 外部の決済, reason: ソースが無い }\n",
        "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [\"#12\"]\nkind: remove\naffects: [E2E-0001, LAW-0001, a, Order]\nrationale: r\n",
    );
    let v = build(&s, "change:CHG-0001").unwrap();
    assert!(!v.no_rules);
    assert_eq!(rules(&v.questions), vec!["C1", "C2", "C3", "C4"]);
    assert_eq!(
        v.questions[0].items,
        vec![("E2E-0001".to_string(), "通しの約束".to_string()), ("LAW-0001".to_string(), "法則".to_string()), ("a".to_string(), "コンテキスト".to_string())]
    );
    assert_eq!(v.questions[0].kind, P7_RULER);
    let un: Vec<&str> = v.questions[1].items.iter().map(|(i, _)| i.as_str()).collect();
    assert!(un.contains(&"外部の決済（視野外）") && un.iter().any(|u| u.starts_with("LAW-0001（")), "{un:?}");
    assert!(v.questions[2].title.contains("削除") && v.questions[2].title.contains("kind: remove"));
    assert!(v.questions[3].title.contains("cause"));
    // どの項目も、本文の変更要求の場所を指す。本文には原因の種類の行がある
    let ids: BTreeSet<String> = targets(&s, &v).into_iter().map(|(id, _)| id).collect();
    assert!(v.questions.iter().all(|q| ids.contains(&q.target)), "{ids:?}");
    assert!(page(&s, &v).contains("<th>原因の種類</th><td>―</td>"));
    let t = checks_text(&v);
    assert!(t.contains("- LAW-0001") && t.contains("- 外部の決済（視野外）"), "{t}");

    // 物差しでない要素だけを変え、たどれない部分が無く、変更（modify）で、原因の種類がある：1 件も出ない
    let (_d, s) = change_spec(
        "format: sdh/field@1\ncontexts: [a, b]\n",
        "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [\"#12\"]\nkind: modify\ncause: correction\naffects: [Order]\nrationale: r\n",
    );
    let v = build(&s, "change:CHG-0001").unwrap();
    assert!(!v.no_rules && v.questions.is_empty(), "{:?}", rules(&v.questions));
    assert!(page(&s, &v).contains("<th>原因の種類</th><td>correction（初期の要求定義の不備の訂正）</td>"));
    assert!(checks_page(&v).contains("要チェック項目はありません"));

    // 縮小（shrink）は C3 だけ
    let (_d, s) = change_spec(
        "format: sdh/field@1\ncontexts: [a, b]\n",
        "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [\"#12\"]\nkind: shrink\ncause: environment\naffects: [Order]\nrationale: r\n",
    );
    let v = build(&s, "change:CHG-0001").unwrap();
    assert_eq!(rules(&v.questions), vec!["C3"]);
    assert!(v.questions[0].title.contains("縮小"));
    assert!(build(&s, "change:CHG-9999").is_err());
}

#[test]
fn other_bundles_have_no_rules_yet() {
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "model").unwrap();
    assert!(v.no_rules);
    assert!(v.files.iter().any(|(p, _)| p == "spec/field.yaml"));
    assert!(build(&s, "nothing").is_err());
}

#[test]
fn same_input_same_output() {
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let a = page(&s, &build(&s, "field").unwrap());
    let b = page(&s, &build(&s, "field").unwrap());
    assert_eq!(a, b);
}

#[test]
fn comments() {
    let lines = vec!["# 上の注記", "key: v  # 行末", "s: 'a # b'"];
    assert_eq!(notes(&lines, 2), vec!["上の注記".to_string(), "行末".to_string()]);
    assert!(notes(&lines, 3).is_empty());
}

#[test]
fn html_shows_every_value() {
    let field = r#"format: sdh/field@1
# 先頭の注記
contexts: [a, b]
laws: [builtin/*]
code:
  include: [src/**]
  exclude: [src/legacy/**]
  readers:
    - { lang: typescript, by: telescope, tsconfig: tsconfig.json }
  contexts:
    - { match: "src/a/domain/**", context: a, layer: domain }
    - { match: "src/b/domain/**", context: b, layer: domain }  # b の注記
out_of_field:
  - { item: 外部の振る舞い, reason: ソースが無い }
"#;
    let (_d, s) = spec_with(&[("spec/field.yaml", field), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    let h = page(&s, &v).replace("<wbr>", "");
    for want in ["src/a/domain/**", "src/b/domain/**", "src/legacy/**", "tsconfig.json", "sdh コマンドが構文を解析して読む", "外部の振る舞い", "ソースが無い", "先頭の注記", "b の注記", "builtin/*", "<svg"] {
        assert!(h.contains(want), "{want} がありません");
    }
    let ids: Vec<String> = targets(&s, &v).into_iter().map(|(id, _)| id).collect();
    for want in ["field-scope", "field-row-a", "field-map-2", "field-reader-typescript", "field-out-1", "raw"] {
        assert!(ids.iter().any(|i| i == want), "{want} がありません: {ids:?}");
    }
}

#[test]
fn explain_is_checked_and_played() {
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    let ids: BTreeSet<String> = targets(&s, &v).into_iter().map(|(id, _)| id).collect();
    let fp = fingerprint(&v);
    let good = format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  z: {{ name: ずんだもん, speaker: 3, credit: \"VOICEVOX:ずんだもん\" }}\n  m: {{ name: 聞き手 }}\nsteps:\n  - {{ target: field-scope, who: z, text: \"見る範囲です。</script>\" }}\n  - {{ target: field-out, who: m, text: 視野の外は？ }}\n");
    let p = script_path(d.path(), "field");
    assert!(p.ends_with(".sdh/explain/field.yaml"), "{}", p.display());
    assert!(script_path(d.path(), "change:CHG-0001").ends_with(".sdh/explain/change-CHG-0001.yaml"));
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, &good).unwrap();
    let e = load_explain(&p, "field", &fp, &ids).unwrap();
    assert_eq!(e.steps.len(), 2);
    // 音声の名前は、話者・速さ・読み上げる文から決まる。話者の無い人は字幕だけ
    assert_eq!(e.steps[0].audio, audio_name("3", 1.1, "見る範囲です。</script>"));
    assert!(e.steps[1].audio.is_empty());
    assert!(matches!(script_state(&s, "field"), ScriptState::Ok(_)));
    assert!(matches!(script_state(&s, "strategy"), ScriptState::None));
    let h = render(&s, &v, Some(&e)).html;
    assert!(h.contains("VOICEVOX:ずんだもん"));
    assert!(h.contains(&format!("/{}", e.steps[0].audio)));
    // 台本の文字は、script を閉じられない
    assert!(!h.contains("です。</script>"));

    let bad = "format: sdh/explain@1\nbundle: strategy\nvoices:\n  z: { name: ずんだもん, speaker: 3, speed: 9 }\nsteps:\n  - { target: nowhere, who: m, text: \"\" }\n";
    let errs = parse_explain(bad, "field", &fp, &ids).unwrap_err();
    let all = errs.join("\n");
    for want in ["fingerprint がありません", "工程成果物", "credit", "speed", "nowhere", "who m", "text は"] {
        assert!(all.contains(want), "{want} がありません: {all}");
    }
}

#[test]
fn json_escapes() {
    assert_eq!(explain::json_str("a\"b\\c\n<>&"), "\"a\\\"b\\\\c\\n\\u003c\\u003e\\u0026\"");
}

#[test]
fn voice_jobs_use_say_and_merge_same_audio() {
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    let ids: BTreeSet<String> = targets(&s, &v).into_iter().map(|(id, _)| id).collect();
    let fp = fingerprint(&v);
    let y = format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  z: {{ name: ずんだもん, speaker: 3, speed: 1.2, credit: \"VOICEVOX:ずんだもん\" }}\nsteps:\n  - {{ target: field-scope, who: z, text: \"FLOW-0001 です。\", say: フロー、いちです。 }}\n  - {{ target: field-out, who: z, text: \"FLOW-0001 です。\", say: フロー、いちです。 }}\n");
    let e = parse_explain(&y, "field", &fp, &ids).unwrap();
    let jobs = voice_jobs(&e);
    assert_eq!(jobs.len(), 1, "同じ音声は 1 つにまとめる");
    assert_eq!((jobs[0].speaker.as_str(), jobs[0].speed, jobs[0].say.as_str(), jobs[0].text.as_str()), ("3", 1.2, "フロー、いちです。", "FLOW-0001 です。"));
}

#[test]
fn stale_script() {
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    let fp = fingerprint(&v);
    let p = script_path(d.path(), "field");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  z: {{ name: 説明 }}\nsteps:\n  - {{ target: field-scope, who: z, text: 見る範囲です。 }}\n")).unwrap();
    assert!(matches!(script_state(&s, "field"), ScriptState::Ok(_)));
    // 本文（YAML）が変わると、指紋が変わり、台本は古い
    std::fs::write(d.path().join("spec/field.yaml"), "format: sdh/field@1\ncontexts: [a, b]\nlaws: [builtin/*]\n").unwrap();
    let (s2, _) = spec::load(d.path()).unwrap();
    match script_state(&s2, "field") {
        ScriptState::Problems(ps) => assert!(ps.iter().any(|p| p.starts_with("台本が古い")), "{ps:?}"),
        other => panic!("古いと判定されない: {other:?}"),
    }
}

#[test]
fn images_and_mascots() {
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    let fp = fingerprint(&v);
    let p = script_path(d.path(), "field");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    let write = |z: &str, m: &str| {
        std::fs::write(&p, format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  z: {{ name: ミル, image: \"{z}\" }}\n  m: {{ name: トイ, image: \"{m}\" }}\nsteps:\n  - {{ target: field-scope, who: m, text: 何ですか？ }}\n  - {{ target: field-scope, who: z, text: 見る範囲です。 }}\n")).unwrap();
    };
    // 組み込みのマスコットは、ファイルが無くても使える
    write("sdh:miru", "sdh:toi");
    let ScriptState::Ok(e) = script_state(&s, "field") else { panic!("組み込みのマスコットを使えない") };
    assert!(mascot("sdh:miru").unwrap().starts_with("<svg"));
    let h = render(&s, &v, Some(&e)).html;
    // 話す人は、台本に初めて出てくる順（m が先）
    assert!(h.find("data-w=\"m\"").unwrap() < h.find("data-w=\"z\"").unwrap());
    assert!(h.contains("/img/field/z"));
    // 無いマスコット、無いファイル、根の外のパスは問題
    write("sdh:nobody", "docs/none.png");
    match script_state(&s, "field") {
        ScriptState::Problems(ps) => {
            let all = ps.join("\n");
            assert!(all.contains("sdh:nobody"), "{all}");
        }
        other => panic!("{other:?}"),
    }
    write("sdh:miru", "docs/none.png");
    let ScriptState::Problems(ps) = script_state(&s, "field") else { panic!("無いファイルを見逃した") };
    assert!(ps.join("\n").contains("docs/none.png"));
    write("../x.png", "sdh:toi");
    let ScriptState::Problems(ps) = script_state(&s, "field") else { panic!("根の外のパスを見逃した") };
    assert!(ps.join("\n").contains("相対パス"));
}

#[test]
fn diff_marks_added_changed_removed() {
    let l = |v: &[&str]| -> Vec<(String, String)> { v.iter().map(|i| (i.to_string(), format!("行 {i}"))).collect() };
    let base = "<main><h2 id=\"sec\">節</h2><table><tbody><tr id=\"a\"><td>1</td></tr><tr id=\"b\"><td>2</td></tr><tr id=\"c\"><td>3</td></tr></tbody></table><h2 id=\"raw\">原文</h2></main>";
    let now = "<main><h2 id=\"sec\">節</h2><table><tbody><tr id=\"a\"><td>1</td></tr><tr id=\"b\"><td>22</td></tr><tr id=\"d\"><td>4</td></tr></tbody></table><h2 id=\"raw\">原文</h2></main>";
    let d = diff::mark(now, base, &l(&["sec", "a", "b", "d", "raw"]), &l(&["sec", "a", "b", "c", "raw"]), "HEAD~1");
    assert_eq!(d.added.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["d"]);
    assert_eq!(d.changed.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["b"]);
    assert_eq!(d.removed.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["c"]);
    // 変えた行は、前の中身を直前に並べる。足した行・変えた行に印
    assert!(d.html.contains("<tr data-d=\"old\" id=\"old-b\"><td>2</td></tr><tr data-d=\"chg\" id=\"b\"><td>22</td></tr>"), "{}", d.html);
    assert!(d.html.contains("<tr data-d=\"add\" id=\"d\">"), "{}", d.html);
    // 消した行は、概要の下に
    assert!(d.html.contains("id=\"del-c\""), "{}", d.html);
    // 節は「変更あり」。変わらない行には印を付けない
    assert!(d.html.contains("<h2 id=\"sec\"><span class=\"dbadge\">変更あり</span>"), "{}", d.html);
    assert!(d.html.contains("<tr id=\"a\"><td>1</td></tr>"));
    let ids: Vec<String> = diff::extra_targets(&d).into_iter().map(|x| x.0).collect();
    assert_eq!(ids, ["diff", "diff-removed", "del-c", "old-b"]);
}

#[test]
fn bundles_are_shown_by_their_japanese_names() {
    use super::html::bundle_name;
    assert_eq!(bundle_name("field"), "視野");
    assert_eq!(bundle_name("model"), "戦術設計");
    assert_eq!(bundle_name("feature:FEAT-0001"), "機能仕様 FEAT-0001");
    assert_eq!(bundle_name("verify:FEAT-0001"), "実装と検証 FEAT-0001");
    assert_eq!(bundle_name("change:CHG-0003"), "変更要求 CHG-0003");
    let page = super::index_page(&[super::IndexRow { bundle: "strategy".into(), signoff: "審査：有効".into(), script: "—".into(), script_bad: false, checks: Some(2) }]);
    assert!(page.contains("<td>戦略設計</td>"), "{page}");
    // 一覧の上に、工程成果物どうしの関係の図を出す
    assert!(page.contains("class=\"bmap\"") && page.contains("機能仕様"), "{page}");
    // 図にある種類は、まだ 1 件も無くても表に行を出す（図と表が食い違わないように）
    for kind in ["機能仕様", "実装と検証", "変更要求"] {
        assert!(page.contains(&format!("<td>{kind}</td>")), "{kind} の行がありません: {page}");
    }
    assert!(page.contains("まだありません"), "{page}");
    assert!(page.contains("<a href=\"/b/strategy\">全体解説</a>") && page.contains("<a href=\"/c/strategy\">要チェック項目</a>（2 件）"), "{page}");
}
