use super::*;
use crate::check::TempDir;
use crate::spec;
use std::collections::BTreeSet;
use crate::signoff;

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

/// 工程成果物の全文（詳細のページをすべてまとめたもの）。
fn full(s: &Spec, v: &View) -> String {
    render_detail(s, v, "*").html
}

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
    assert_eq!(rules(&v.questions), vec!["F1", "F2", "F3", "F4", "F5", "F6", "F8"]);
    assert!(v.questions[0].title.contains("`test/**`"));
    assert!(v.questions[1].title.contains("`c`"));
    assert!(v.questions[2].title.contains("`src/b/schema/**`"));
    // 検査対象外の全文は本文の表にあるので、要チェック項目では書き出しだけを並べる
    assert_eq!(v.questions[5].items, vec![("外部の振る舞い".to_string(), "代わりの確認方法：ソースが無い".to_string())]);

    // 全体には、YAML のコメントがそのまま出る
    let html = render_raw(&v);
    assert!(html.contains("# 決まった置き場所"));
    assert!(html.contains("# 例外"));
    // 要チェック項目は本文（全体解説）に出さず、別のページと審査・承認の端末に出す
    assert!(!html.contains("要チェック項目"));
    // 要チェック項目のページは、各項目から全体解説の本文の場所へ移れる
    let cp = checks_page(&s, &v);
    assert!(with_notice(&cp, "N").contains("<main class=\"solo\"><div class=\"notice\">N</div>"));
    assert!(cp.contains("要チェック項目") && cp.contains("href=\"/b/field#"), "{cp}");
    let t = checks_text(&v);
    assert!(t.contains("1. ") && t.contains("勧める案"), "{t}");
    assert!(!t.contains("決まった置き場所"));
}

#[test]
fn long_out_of_field_and_explained_placement() {
    let long = "長い説明。".repeat(50);
    let field = format!(
        "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\ncode:\n  include: [src/**, cmd/**]\n  contexts:\n    - {{ match: \"src/a/domain/**\", context: a, layer: domain }}\n    - {{ match: \"src/a/app/**\", context: a, layer: app }}\n    # 入口は振り分けるだけなので、a の app に置く\n    - {{ match: \"cmd/**\", context: a, layer: app }}\nout_of_field:\n  - {{ item: {long}, reason: ソースが無い }}\n"
    );
    let (_d, s) = spec_with(&[("spec/field.yaml", field.as_str()), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    assert_eq!(rules(&v.questions), vec!["F3", "F6", "F7", "F8"]);
    // 置き場所の理由が書いてあれば、根拠に添えて、理由が正しいかを問う
    assert!(v.questions[0].evidence.iter().any(|(k, x)| k == "書いてある理由" && x.contains("振り分けるだけ")), "{:?}", v.questions[0]);
    assert!(v.questions[0].advice.contains("理由が書いてある"));
    assert_eq!(v.questions[2].target, "field-out-1");
    // タイトルは「検査範囲の審査」（名前と「の」の間を空けない）
    assert!(page(&s, &v).contains("<title>検査範囲の要判断事項の一覧</title>"));
    assert!(render_detail(&s, &v, "all").html.contains("<title>検査範囲の詳細：本文</title>"));
}

#[test]
fn review_fixes() {
    // 数でない言葉は、漢数字の数として扱わない
    assert_eq!(super::explain::kanji_number_for_test("八百屋で買う"), None);
    assert_eq!(super::explain::kanji_number_for_test("十三の機能"), Some("十三".to_string()));
    // 表の「共通の理由」の印は、数え方と同じ判定（書き出しの 1 文が同じときだけ略す）
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n"), ("spec/strategic/context-map.yaml", MAP), ("spec/contexts/a/model.yaml", MODEL_A)]);
    let v = build(&s, "model").unwrap();
    let html = render_detail(&s, &v, "main").html;
    assert!(!html.contains("共通の理由</span><span class=\"dim\">補足：</span>監査"), "{html}");
    // 比べる前回が無くても、「前回から変わったもの」の場所はある（承認した後も台本が壊れないように）
    let r = render_with_base(&s, &v, "", None).unwrap();
    assert!(r.html.contains("id=\"diff\"") && r.targets.iter().any(|(id, _)| id == "diff"));
    // ハッシュ値は、前回の承認からの変化（M3）や手元の状態で変わらない
    let mut v2 = v.clone();
    v2.questions.push(Question { rule: "M3", title: "手本コード".into(), ..Default::default() });
    assert_eq!(fingerprint(&v), fingerprint(&v2));
}

#[test]
fn single_context_flow_and_adr_pages() {
    let fl = "format: sdh/flow@1\nid: FLOW-0001\ntitle: 内側\ncarries: Money\nsteps:\n  - { context: a }\n";
    let adr = "---\nformat: sdh/decision@1\nid: ADR-0001\ntitle: 旧版と同じにする\nrejected:\n  - { option: 作り直す, reason: 移行が重い }\n---\n# 決めたこと\n旧版と同じ。\n";
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\n"), ("spec/strategic/context-map.yaml", MAP), ("spec/flows/FLOW-0001.yaml", fl), ("spec/decisions/ADR-0001.md", adr)]);
    let v = build(&s, "strategy").unwrap();
    assert!(rules(&v.questions).contains(&"S5"), "{:?}", rules(&v.questions));
    // 設計判断の記録のページ（題名・選ばなかった案・本文）。無い ID は、無いと書く
    let p = render_adr(&s, "ADR-0001");
    assert!(p.contains("旧版と同じにする") && p.contains("作り直す：移行が重い") && p.contains("旧版と同じ。"), "{p}");
    assert!(render_adr(&s, "ADR-0009").contains("spec/decisions/ にありません"));
    // AI の目視の結果のページ
    std::fs::create_dir_all(d.path().join(".sdh/visual")).unwrap();
    std::fs::write(d.path().join(".sdh/visual/x.ndjson"), "{\"kind\":\"relation\",\"axis\":\"dependency\",\"subject\":\"a/Dockerfile\",\"predicate\":\"depends_on\",\"content\":{\"value\":{\"target\":\"a/x.ps1\"},\"evidence\":{\"source\":\"a/Dockerfile:3\"}}}\n").unwrap();
    let vp = render_visual(d.path());
    assert!(vp.contains("a/<wbr>Dockerfile:3") && vp.contains("depends_on"), "{vp}");
}

#[test]
fn record_paths_outside_spec_are_not_written() {
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let git = |args: &[&str]| crate::gitx::run(d.path(), args).unwrap();
    git(&["init", "-q"]);
    let mut files = signoff::snapshot(&s, "field").unwrap();
    // 細工した記録：一時フォルダーの外を指すパス
    files.push(signoff::FileBlob { path: "../../escaped.txt".into(), blob: files[0].blob.clone() });
    let rec = signoff::Record { format: signoff::FORMAT.into(), kind: "examination".into(), bundle: "field".into(), at: "2026-12-01T09:00:00+09:00".into(), files, round: 1, ..Default::default() };
    signoff::save(d.path(), &rec).unwrap();
    git(&["add", "-A"]);
    std::fs::write(d.path().join("spec/field.yaml"), "format: sdh/field@1\ncontexts: [a]\nout_of_field:\n  - { item: 端末, reason: 外 }\n").unwrap();
    let (s, _) = spec::load(d.path()).unwrap();
    let v = build(&s, "field").unwrap();
    let _ = render_with_base(&s, &v, "", None).unwrap();
    assert!(!std::env::temp_dir().join("escaped.txt").exists());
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
external_contracts: []
"#;
    let (_d, s) = spec_with(&[("spec/field.yaml", field), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    assert!(v.questions.is_empty());
    assert!(!full(&s, &v).contains("要チェック項目"));
}

#[test]
fn strategy_rules() {
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "strategy").unwrap();
    assert_eq!(rules(&v.questions), vec!["S1", "S8", "S9", "S7"]);
    assert!(full(&s, &v).contains("<svg"));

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
    assert_eq!(rules(&v.questions), vec!["S2", "S3", "S4", "S6", "S8", "S9", "S7"]);
    assert_eq!(v.questions[1].evidence[0], ("rounding".to_string(), "half_up → floor".to_string()));
    // 個別の理由を持つ通しの約束は、流れごとに問う（許容差の意味を添える）
    assert_eq!(v.questions[2].items, vec![("E2E-0001（許容差 0（ずれを許さない））：一致する".to_string(), "理由：請求と計上を揃える".to_string())]);
    assert_eq!(v.questions[2].target, "sec-e2e-FLOW-0001");
    // 要チェック項目のページは、種類を読む人の言葉で出す
    assert!(checks_page(&s, &v).contains("合否の判定基準を決める・変える"));
}

#[test]
fn promises_with_the_common_reason_are_asked_together() {
    let fl = |id: &str, e: &str| format!("format: sdh/flow@1\nid: {id}\ntitle: 流れ {id}\ncarries: Money\nsteps:\n  - {{ context: a }}\n  - {{ context: b }}\nend_to_end:\n{e}");
    let f1 = fl("FLOW-0001", "  - { id: E2E-0001, statement: s1, tolerance: 0, rationale: 旧版と同じ。理由 1 }\n  - { id: E2E-0002, statement: s2, tolerance: 0, rationale: 旧版と同じ。 }\n");
    let f2 = fl("FLOW-0002", "  - { id: E2E-0003, statement: s3, tolerance: 0, rationale: 旧版と同じ }\n  - { id: E2E-0004, statement: s4, tolerance: 0, rationale: 請求を揃える }\n");
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\n"), ("spec/strategic/context-map.yaml", MAP), ("spec/flows/FLOW-0001.yaml", f1.as_str()), ("spec/flows/FLOW-0002.yaml", f2.as_str())]);
    let v = build(&s, "strategy").unwrap();
    let s4: Vec<&Question> = v.questions.iter().filter(|q| q.rule == "S4").collect();
    assert_eq!(s4.len(), 2);
    assert!(s4[0].title.starts_with("2 本の流れの通しの約束 3 件を、共通の理由でまとめて決めています"), "{}", s4[0].title);
    // 約束ごとに要旨と、その約束だけの補足の理由を並べる
    assert_eq!(s4[0].items[0], ("E2E-0001（FLOW-0001）：s1".to_string(), "補足の理由：理由 1".to_string()));
    assert_eq!(s4[0].items[1], ("E2E-0002（FLOW-0001）：s2".to_string(), String::new()));
    assert!(s4[1].title.contains("FLOW-0002") && s4[1].items[0].0.starts_with("E2E-0004"), "{:?}", s4[1]);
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
    // 基準（通しの約束・法則・コンテキスト）を変え、たどれない部分（検査対象外）があり、削除で、原因の種類が無い：C1〜C4 がすべて出る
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
    assert!(un.contains(&"外部の決済（検査対象外）") && un.iter().any(|u| u.starts_with("LAW-0001（")), "{un:?}");
    assert!(v.questions[2].title.contains("削除") && v.questions[2].title.contains("kind: remove"));
    assert!(v.questions[3].title.contains("cause"));
    // どの項目も、本文の変更要求の場所を指す。本文には原因の種類の行がある
    let ids: BTreeSet<String> = targets(&s, &v).into_iter().map(|(id, _)| id).collect();
    assert!(v.questions.iter().all(|q| ids.contains(&q.target)), "{ids:?}");
    assert!(full(&s, &v).contains("<th>原因の種類</th><td>―</td>"));
    let t = checks_text(&v);
    assert!(t.contains("- LAW-0001") && t.contains("- 外部の決済（検査対象外）"), "{t}");

    // 基準でない要素だけを変え、たどれない部分が無く、変更（modify）で、原因の種類がある：1 件も出ない
    let (_d, s) = change_spec(
        "format: sdh/field@1\ncontexts: [a, b]\n",
        "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [\"#12\"]\nkind: modify\ncause: correction\naffects: [Order]\nrationale: r\n",
    );
    let v = build(&s, "change:CHG-0001").unwrap();
    assert!(!v.no_rules && v.questions.is_empty(), "{:?}", rules(&v.questions));
    assert!(full(&s, &v).contains("<th>原因の種類</th><td>correction（初期の"));
    assert!(checks_page(&s, &v).contains("要チェック項目はありません"));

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
fn every_bundle_has_rules() {
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "model").unwrap();
    assert!(!v.no_rules && v.questions.is_empty());
    assert!(v.files.iter().any(|(p, _)| p == "spec/field.yaml"));
    assert!(build(&s, "nothing").is_err());
}

const MODEL_A: &str = "format: sdh/model@1
context: a
aggregates:
  - name: Order
    invariants:
      - { id: INV-0001, statement: s1, rationale: 旧版と同じ（ADR-0001）。 }
      - { id: INV-0002, statement: s2, rationale: 旧版と同じ（ADR-0001）。順を守るため }
      - { id: INV-0003, statement: s3, rationale: 旧版と同じ（ADR-0001） }
      - { id: INV-0004, statement: s4, rationale: 監査で求められた }
      - { id: INV-0005, statement: s5, rationale: '' }
";

#[test]
fn model_rules_and_common_rationale() {
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n"), ("spec/strategic/context-map.yaml", MAP), ("spec/contexts/a/model.yaml", MODEL_A)]);
    let v = build(&s, "model").unwrap();
    assert_eq!(rules(&v.questions), vec!["M1", "M4", "M2"]);
    assert_eq!(v.questions[0].items[0].0, "INV-0005");
    // 共通の理由でまとめて決めたこと自体を問う（内訳を添える）
    assert!(v.questions[1].title.starts_with("3 件の要素を、共通の理由でまとめて決めています"), "{:?}", v.questions[1]);
    assert_eq!(v.questions[1].evidence[1].1, "不変条件 3 件（そのうち 1 件は、共通の理由に、その要素だけの補足を追加しています）");
    // 違う理由の要素は、決まりの文と理由を並べる
    assert_eq!(v.questions[2].evidence[0].1, "旧版と同じ（ADR-0001）");
    assert_eq!(v.questions[2].items, vec![("INV-0004　ルール：s4".to_string(), "理由：監査で求められた".to_string())]);
    assert_eq!(v.questions[2].target, "inv-INV-0004");
    // 本文：共通の理由は先頭で 1 度だけ書き、表では略す。その要素だけの理由は残す
    let html = render_detail(&s, &v, "main").html;
    assert!(html.contains("id=\"common-rationale\"") && html.contains("「旧版と同じ（ADR-0001）」"), "{html}");
    assert!(html.contains("<span class=\"cmn\" title=\"ページの先頭の「共通の理由」\">共通の理由</span><span class=\"dim\">補足：</span>順を守るため"), "{html}");
    assert!(html.contains("監査で求められた"));
    // 言葉が初めて出る所に、意味を添える
    assert!(page(&s, &v).contains("<dfn class=\"t\" title=\"集約がいつも守るルール\">不変条件</dfn>"));
    // 前の工程の再掲は、別のページにする
    assert_eq!(detail_parts(&s, &v).into_iter().map(|x| x.0).collect::<Vec<_>>(), ["main", "prev"]);
    assert!(render_detail(&s, &v, "prev").html.contains("このページは、前の工程の再掲です（検査範囲と戦略設計）"));
    assert!(!html.contains("field-scope"));
    // 要判断事項と要約：決めることと、要約。共通の理由で決めた要素は件数だけ
    let sheet = page(&s, &v);
    assert!(sheet.contains("この承認で決めること（3 件）") && sheet.contains("id=\"q-3\""), "{sheet}");
    assert!(sheet.contains("href=\"/d/model/main#inv-INV-0004\""), "{sheet}");
    // 共通の理由の内訳（種類ごとの数と、補足のある数）
    // 共通の理由の内訳は、決まっていることなので概要に出す（要判断事項の一覧には出さない）
    let design = super::render_design(&s, &v).replace('\u{a0}', " ");
    assert!(design.contains("同じ理由「旧版と同じ（ADR-0001）」で決めています。内訳は 不変条件 3 件（そのうち 1 件は、共通の理由に、その要素だけの補足を追加しています）"), "{design}");
    assert!(!design.contains("決めること 1") && design.contains("data-k=\"ctx:a\""), "{design}");
    // 要判断事項の一覧の先頭に、前の工程の状態と、記録のしかた
    assert!(sheet.contains("先に、前の工程を順に済ませます") && sheet.contains("<code>sdh examine field</code>") && sheet.contains("<code>sdh examine strategy</code>") && sheet.contains("<code>sdh approve model</code>"), "{sheet}");
    // 要判断事項の一覧には、決めることだけを書く（言葉の一覧・全文の一覧は載せず、概要への入口だけを置く）
    assert!(!sheet.contains("id=\"terms\"") && sheet.contains("href=\"/s/model\"") && !sheet.contains("href=\"/d/model/prev\""), "{sheet}");
    let t: Vec<String> = targets(&s, &v).into_iter().map(|x| x.0).collect();
    assert_eq!(&t[..3], &["page-top", "sheet-point", "sheet-decide"]);
}

const FEAT_1: &str = "format: sdh/feature@1
id: FEAT-0001
title: 入口
requirements:
  - { id: REQ-0001-01, ears: e1, rationale: 旧版と同じ。, touches: { context: a, flows: [FLOW-0001] } }
  - { id: REQ-0001-02, ears: e2, rationale: 旧版と同じ。 }
  - { id: REQ-0001-03, ears: e3, rationale: 旧版と同じ。 }
  - { id: REQ-0001-04, ears: e4, rationale: 人が選んだ }
  - { id: REQ-0001-05, ears: e5, rationale: '' }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }
  - { id: AC-0001-02, requirement: REQ-0001-02, given: g, when: w, then: 結果は REQ-0001-01 と同じ }
  - { id: AC-0001-03, requirement: REQ-0001-03, given: g, when: w, then: t }
  - { id: AC-0001-04, requirement: REQ-0001-04, given: g, when: w, then: t }
";

fn feature_spec() -> (TempDir, Spec) {
    let fl = |id: &str| format!("format: sdh/flow@1\nid: {id}\ntitle: 流れ {id}\ncarries: Money\nsteps:\n  - {{ context: a }}\n  - {{ context: b }}\n");
    let (f1, f2) = (fl("FLOW-0001"), fl("FLOW-0002"));
    spec_with(&[
        ("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\n"),
        ("spec/strategic/context-map.yaml", MAP),
        ("spec/flows/FLOW-0001.yaml", f1.as_str()),
        ("spec/flows/FLOW-0002.yaml", f2.as_str()),
        ("spec/features/FEAT-0001.yaml", FEAT_1),
    ])
}

#[test]
fn feature_rules_and_flow_coverage() {
    let (_d, s) = feature_spec();
    let v = build(&s, "feature").unwrap();
    assert_eq!(rules(&v.questions), vec!["R1", "R2", "R3", "R5", "R6", "R4", "R9"]);
    // 要求の一覧には、要求の文を添える
    assert_eq!(v.questions[0].items[0], ("REQ-0001-05".to_string(), "要求：e5".to_string()));
    assert_eq!(v.questions[1].items[0], ("REQ-0001-05（FEAT-0001）".to_string(), "要求：e5\n理由：（無い）".to_string()));
    // 問いの行き先は、本文にある要求の場所（ID に添えた機能仕様の名前を含めない）
    assert_eq!(v.questions[1].target, "req-REQ-0001-05");
    // 無い区切り（prev）は返さない
    let keys: Vec<String> = detail_parts(&s, &v).into_iter().map(|x| x.0).collect();
    assert!(keys.contains(&part_of(&s, &v, "sheet-summary")) && keys.contains(&part_of(&s, &v, "nowhere")));
    // 触れない流れには、経路と、経路のコンテキストに触れる機能を添える
    assert_eq!(
        v.questions[2].items,
        vec![("FLOW-0002：流れ FLOW-0002".to_string(), "照らす候補の機能（コンテキストに関わる要求の多い順）：FEAT-0001（入口。そのコンテキストに関わる要求 1 件）\n経路：A（a） → B（b）".to_string())]
    );
    assert_eq!(v.questions[3].items.len(), 4);
    assert_eq!(v.questions[5].items[0].0, "REQ-0001-04　要求：e4");
    // 詳細は、機能仕様ごとのページと、前の工程の再掲のページに分ける
    assert_eq!(detail_parts(&s, &v).into_iter().map(|x| x.0).collect::<Vec<_>>(), ["FEAT-0001", "prev"]);
    assert_eq!(part_of(&s, &v, "ac-AC-0001-02"), "FEAT-0001");
    assert_eq!(part_of(&s, &v, "flow-FLOW-0001"), "prev");
    let html = full(&s, &v);
    // 載せる流れと、載せない流れ（どの要求も触れない）
    assert!(html.contains("id=\"feat-flows\"") && html.contains("（どの要求も関わらない）：<code>FLOW-0002</code>"), "{html}");
    // 本文の ID は、その要素へのリンクになる（自分の行の ID はリンクにしない）
    assert!(html.contains("<a class=\"idl\" href=\"#flow-FLOW-0001\""), "{html}");
    assert!(!html.contains("href=\"#ac-AC-0001-01\""), "{html}");
    // 機能仕様には、テストの合否の列は無い
    assert!(!html.contains("<th>テスト</th>"));
}

#[test]
fn verify_shows_results() {
    let (_d, s) = feature_spec();
    let mut v = build(&s, "verify").unwrap();
    // git の無い一時フォルダーでは、受領証は見つからない
    assert_eq!(rules(&v.questions), vec!["V1"]);
    assert!(page(&s, &v).contains("受領証がありません"));
    // 要約は、機能仕様ごとの 1 行
    assert!(super::render_design(&s, &v).contains("id=\"sum-FEAT-0001\""));
    // 受領証があれば、本文の先頭に要約を、受入基準の行に合否を出す
    let mut results = std::collections::BTreeMap::new();
    for (ac, r) in [("AC-0001-01", "pass"), ("AC-0001-02", "pass"), ("AC-0001-03", "fail")] {
        results.insert(ac.to_string(), r.to_string());
    }
    let rc = crate::attest::Receipt { commit: "0123456789abcdef".into(), at: "2026-12-16T10:00:00+09:00".into(), command: vec!["go".into(), "test".into()], results, ..Default::default() };
    let finding = signoff::ReviewFinding { summary: "名前が違う".into(), resolution: "declined".into(), reason: "利用者に見えない".into(), ..Default::default() };
    let review = signoff::Review { bundle: "verify".into(), round: 2, reviews: vec![signoff::ReviewerResult { reviewer: "code-reviewer".into(), findings: vec![finding] }], ..Default::default() };
    let vi = VerifyInfo { receipt: Some(rc), commit: "0123456789abcdef".into(), head: "0123456789abcdef".into(), review: Some(review), ..Default::default() };
    v.questions = rules_verify(&s, &vi);
    v.verify = Some(vi);
    // 合格の根拠・カバレッジ・静的解析が無ければ、それぞれ決めることに出る
    assert_eq!(rules(&v.questions), vec!["V3", "V10", "V7", "V8", "V4"]);
    assert_eq!(v.questions[0].items, vec![("AC-0001-03".to_string(), "不合格".to_string()), ("AC-0001-04".to_string(), "結果なし".to_string())]);
    let html = page(&s, &v).replace('\u{a0}', " ");
    assert!(html.contains("4 件の受入基準のうち、合格 2 件</b>　不合格 1 件　未実行 0 件　結果なし 1 件"), "{html}");
    assert!(html.contains("id=\"verify-notpass\"") && html.contains("id=\"verify-review\"") && html.contains("意図どおりなので直さない"), "{html}");
    assert!(html.contains("href=\"/d/verify/FEAT-0001#ac-AC-0001-03\""), "{html}");
    let detail = render_detail(&s, &v, "FEAT-0001").html;
    assert!(detail.contains("<th>期待する結果（どうあるべきか）</th>") && detail.contains("<th>実際の結果（テストの記録）</th>") && detail.contains("<span class=\"res ng\">不合格</span>"), "{detail}");
    assert!(detail.contains("テストが、確認した実際の値を出力していません") || detail.contains("結び付くテストがありません"), "{detail}");
    // 機能仕様の全文の受入基準は「どうあるべきか」だけ
    let fv = build(&s, "feature").unwrap();
    let fd = render_detail(&s, &fv, "FEAT-0001").html;
    assert!(fd.contains("<th>期待する結果（どうあるべきか）</th>") && !fd.contains("実際の結果"), "{fd}");
    // 根拠・カバレッジ・静的解析を記録すれば、V10・V7・V8 は消え、静的解析の指摘は V9 で問う
    {
        let rc = v.verify.as_mut().unwrap().receipt.as_mut().unwrap();
        rc.tests.insert("TestAC_0001_01_X".into(), "pass".into());
        rc.tests.insert("TestAC_0001_02_Y".into(), "pass".into());
        rc.evidence.insert("TestAC_0001_01_X".into(), "実際: 合計=1200".into());
        rc.evidence.insert("TestAC_0001_02_Y".into(), "実際: 端数=0".into());
        rc.coverage = Some(crate::attest::Coverage { format: "go-coverprofile".into(), unit: "statements".into(), files: [("a/x.go".to_string(), (8, 10))].into_iter().collect() });
        rc.lint = Some(crate::attest::Lint { tools: vec!["go vet".into()], findings: vec![crate::attest::Finding { tool: "go vet".into(), rule: "printf".into(), level: "warning".into(), file: "a/x.go".into(), line: 3, message: "bad".into() }] });
    }
    let vi2 = v.verify.clone().unwrap();
    assert_eq!(rules(&rules_verify(&s, &vi2)), vec!["V3", "V9", "V4"]);
    let detail = render_detail(&s, &v, "FEAT-0001").html;
    assert!(detail.contains("<pre class=\"verb vact\">合計=1200</pre>"), "{detail}");
    let q = render_detail(&s, &v, "quality").html;
    assert!(q.contains("80.0%") && q.contains("printf") && q.contains("4 件のうち"), "{q}");
    assert!(super::render_design(&s, &v).contains("80.0"));
    // 検証の結果が変われば、ハッシュ値も変わる（古い結果を語る台本を残さない）
    let fp = fingerprint(&v);
    v.verify.as_mut().unwrap().receipt.as_mut().unwrap().results.insert("AC-0001-04".into(), "pass".into());
    assert_ne!(fp, fingerprint(&v));
}

#[test]
fn script_checks_numbers_and_verify_claims() {
    let (_d, s) = feature_spec();
    let v = build(&s, "verify").unwrap();
    let ids: BTreeSet<String> = targets(&s, &v).into_iter().map(|x| x.0).collect();
    let script = |text: &str, target: &str| format!("format: sdh/explain@1\nbundle: verify\nfingerprint: {}\nvoices:\n  z: {{ name: ミル }}\nsteps:\n  - {{ target: {target}, who: z, text: {text} }}\n", fingerprint(&v));
    let errs = |t: &str, g: &str| parse_explain(&script(t, g), "verify", &fingerprint(&v), &ids).err().unwrap_or_default().join("\n");
    assert!(errs("受入基準は四百二十四件です。", "sheet-point").contains("「四百二十四」"));
    assert!(errs("十分に確かめました。", "sheet-point").is_empty());
    assert!(errs("424 件がすべて合格です。", "sheet-decide").contains("合否・受領証の話は"));
    assert!(errs("424 件がすべて合格です。", "verify-receipt").is_empty());
    // 字幕の数は、指す場所の本文にあること（1 桁の数は問わない）
    let ex = |text: &str, target: &str| parse_explain(&script(text, target), "verify", &fingerprint(&v), &ids).unwrap();
    let html = page(&s, &v);
    let texts = diff::element_texts(&html, &ids);
    // 要約の表は概要に移したので、要判断事項の一覧の要点を指す（1 桁の数は問わない）
    assert!(explain::number_problems(&ex("決めることは 1 件です。", "sheet-point"), &texts).is_empty());
    let p = explain::number_problems(&ex("指摘は 23 件でした。", "sheet-point"), &texts);
    assert!(p.len() == 1 && p[0].contains("「23」"), "{p:?}");
}

#[test]
fn stale_bundle_is_compared_with_the_last_record() {
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let git = |args: &[&str]| crate::gitx::run(d.path(), args).unwrap();
    git(&["init", "-q"]);
    // 審査の記録を残し、中身を git に入れる（記録はブロブ ID を持つ）
    let files = signoff::snapshot(&s, "field").unwrap();
    let rec = signoff::Record { format: signoff::FORMAT.into(), kind: "examination".into(), bundle: "field".into(), at: "2026-12-01T09:00:00+09:00".into(), files, round: 1, ..Default::default() };
    signoff::save(d.path(), &rec).unwrap();
    git(&["add", "-A"]);
    // 記録の後に、検査対象外を 1 件足す
    std::fs::write(d.path().join("spec/field.yaml"), "format: sdh/field@1\ncontexts: [a]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n  - { item: 端末, reason: 外のソフト }\n").unwrap();
    let (s, _) = spec::load(d.path()).unwrap();
    let v = build(&s, "field").unwrap();
    // 要判断事項の一覧には、変わった要素の一覧と、詳細へのリンク
    let r = render_with_base(&s, &v, "", None).unwrap();
    assert!(r.html.contains("前回から変わったもの（追加した 1・変えた 0・削除した 0）"), "{}", r.html);
    assert!(r.html.contains("前回の審査（2026-12-01T09:00:00+09:00）の記録からの違いです"), "{}", r.html);
    assert!(r.html.contains("href=\"/d/field/all#field-out-2\""), "{}", r.html);
    assert_eq!(r.changes, Some((1, 0, 0)));
    // 詳細のページには、変わった要素の印
    let d = render_detail_with_base(&s, &v, "all", "").unwrap();
    assert!(d.html.contains("<tr data-d=\"add\" id=\"field-out-2\">"), "{}", d.html);
    // 台本も、変更の概要を指せる
    assert!(targets_with_base(&s, &v, "").unwrap().iter().any(|(id, _)| id == "diff"));
}

#[test]
fn sheet_drops_the_items_of_a_stage_whose_record_is_valid() {
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let git = |args: &[&str]| crate::gitx::run(d.path(), args).unwrap();
    git(&["init", "-q"]);
    let sheet = |s: &Spec| {
        let sec = page(s, &build(s, "field").unwrap());
        combine_sheets(s, &[("field".to_string(), sec)])
    };
    // 記録が無い間は、決めることを出す
    let before = sheet(&s);
    let qn = build(&s, "field").unwrap().questions.len();
    assert!(qn > 0);
    assert!(before.contains("id=\"field--q-1\""), "{before}");
    // 審査を記録すると、項目と解説を外し、済んだことと記録の場所だけを出す
    let files = signoff::snapshot(&s, "field").unwrap();
    let rec = signoff::Record { format: signoff::FORMAT.into(), kind: "examination".into(), bundle: "field".into(), by: "担当".into(), at: "2026-12-01T09:00:00+09:00".into(), files, round: 1, ..Default::default() };
    signoff::save(d.path(), &rec).unwrap();
    git(&["add", "-A"]);
    let (s, _) = spec::load(d.path()).unwrap();
    assert_eq!(signoff::evaluate(&s, "field", crate::cli::VERSION).status, signoff::VALID);
    let after = sheet(&s);
    assert!(!after.contains("id=\"field--q-1\""), "{after}");
    assert!(!after.contains("この工程の解説を聞く"), "{after}");
    assert!(after.contains("この工程は審査が済んでいます（2026-12-01・担当）。決めたこと（"), "{after}");
    assert!(after.contains("spec/examinations/field.yaml"), "{after}");
    assert!(after.contains(&format!("全部で 0 件。審査・承認が済んだ工程の {qn} 件は除いています")), "{after}");
    assert!(after.contains("spec/resolutions/field.yaml"), "{after}");
    // 審査で、1 件目をそのまま認めたと残す
    let q1 = build(&s, "field").unwrap().questions[0].clone();
    let r = signoff::Resolution { key: signoff::resolution_key(q1.rule, &q1.target), rule: q1.rule.into(), title: q1.title.clone(), how: signoff::HOW_ACCEPTED.into(), note: "外部は別の担当が見る".into(), by: "担当".into(), at: "2026-12-01T09:00:00+09:00".into(), via: "examine".into() };
    signoff::add_resolutions(&s, "field", vec![r]).unwrap();
    // 記録の後に仕様が変わる（失効する）と、また出す。前と同じ項目には、前の対処を添える
    std::fs::write(d.path().join("spec/field.yaml"), "format: sdh/field@1\ncontexts: [a]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n  - { item: 端末, reason: 外のソフト }\n").unwrap();
    let (s, _) = spec::load(d.path()).unwrap();
    let again = sheet(&s);
    assert!(again.contains("id=\"field--q-1\""));
    let q1now = build(&s, "field").unwrap().questions.iter().position(|q| q.rule == q1.rule && q.target == q1.target);
    assert!(q1now.is_some(), "同じ項目がまた出る");
    assert!(again.contains("前にも出た項目です。前の対処") && again.contains("<b>そのまま認めた</b>（2026-12-01・担当）：外部は別の担当が見る"), "{again}");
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
    let h = full(&s, &v).replace("<wbr>", "");
    for want in ["src/a/domain/**", "src/b/domain/**", "src/legacy/**", "tsconfig.json", "sdh コマンドが構文を解析する", "外部の振る舞い", "ソースが無い", "先頭の注記", "b の注記", "builtin/*", "<svg"] {
        assert!(h.contains(want), "{want} がありません");
    }
    let ids: Vec<String> = render_detail(&s, &v, "*").targets.into_iter().map(|(id, _)| id).collect();
    for want in ["field-scope", "field-row-a", "field-map-2", "field-reader-typescript", "field-out-1"] {
        assert!(ids.iter().any(|i| i == want), "{want} がありません: {ids:?}");
    }
}

#[test]
fn explain_is_checked_and_played() {
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let v = build(&s, "field").unwrap();
    let ids: BTreeSet<String> = targets(&s, &v).into_iter().map(|(id, _)| id).collect();
    let fp = fingerprint(&v);
    let good = format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  z: {{ name: ずんだもん, speaker: 3, credit: \"VOICEVOX:ずんだもん\" }}\n  m: {{ name: 聞き手 }}\nsteps:\n  - {{ target: page-top, who: z, text: \"見る範囲です。</script>\" }}\n  - {{ target: sheet-decide, who: m, text: 検査範囲の外は？ }}\n");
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
    let y = format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  z: {{ name: ずんだもん, speaker: 3, speed: 1.2, credit: \"VOICEVOX:ずんだもん\" }}\nsteps:\n  - {{ target: page-top, who: z, text: \"FLOW-0001 です。\", say: フロー、いちです。 }}\n  - {{ target: sheet-decide, who: z, text: \"FLOW-0001 です。\", say: フロー、いちです。 }}\n");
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
    std::fs::write(&p, format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  z: {{ name: 説明 }}\nsteps:\n  - {{ target: page-top, who: z, text: 見る範囲です。 }}\n")).unwrap();
    assert!(matches!(script_state(&s, "field"), ScriptState::Ok(_)));
    // 本文（YAML）が変わると、ハッシュ値が変わり、台本は古い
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
        std::fs::write(&p, format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  z: {{ name: ミル, image: \"{z}\" }}\n  m: {{ name: トイ, image: \"{m}\" }}\nsteps:\n  - {{ target: page-top, who: m, text: 何ですか？ }}\n  - {{ target: page-top, who: z, text: 見る範囲です。 }}\n")).unwrap();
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
    assert_eq!(bundle_name("field"), "検査範囲");
    assert_eq!(bundle_name("model"), "戦術設計");
    assert_eq!(bundle_name("feature:FEAT-0001"), "機能仕様 FEAT-0001");
    assert_eq!(bundle_name("verify:FEAT-0001"), "実装と検証 FEAT-0001");
    assert_eq!(bundle_name("change:CHG-0003"), "変更要求 CHG-0003");
    let page = super::index_page(
        &[super::IndexRow { bundle: "strategy".into(), how: "審査".into(), status: signoff::VALID.into(), script: "—".into(), script_bad: false, checks: Some(2), ..Default::default() }],
        &super::IndexInfo::default(),
    );
    assert!(page.contains("<td><a href=\"/s/strategy\">戦略設計</a></td>"), "{page}");
    // 一覧の上に、工程の並びの図を出す（左から右へ、確かめ方と、後の承認が前の中身を含むこと）
    assert!(page.contains("class=\"wfl\"") && page.contains("いまここ") && page.contains("④ 機能仕様") && page.contains("変更要求"), "{page}");
    // 図にある種類は、まだ 1 件も無くても表に行を出す（図と表が食い違わないように）
    for kind in ["機能仕様", "実装と検証", "変更要求"] {
        assert!(page.contains(&format!("<td>{kind}</td>")), "{kind} の行がありません: {page}");
    }
    assert!(page.contains("まだありません"), "{page}");
    assert!(page.contains("<a href=\"/b/strategy\">決めること 2 件</a>") && page.contains("<span class=\"sg valid\"") && page.contains("✓ 審査済み"), "{page}");
    // 審査と承認の説明は、表より前に置く（表を読む時点で区別できるように）
    assert!(page.find("<b>審査</b>") < page.find("<table class=\"idx\""), "{page}");
}

#[test]
fn diff_words_says_what_was_added() {
    assert_eq!(super::diff_words("旧版と同じ（ADR-0001・ADR-0003）", "旧版と同じ（ADR-0001）").as_deref(), Some("（共通の理由との違い：共通の理由に「・ADR-0003」を追加している）"));
    assert_eq!(super::diff_words("旧版と同じ", "旧版と同じ（ADR-0001）").as_deref(), Some("（共通の理由との違い：共通の理由から「（ADR-0001）」を除いている）"));
    assert_eq!(super::diff_words("まったく別の長い理由の文がここに入っていて共通の理由とはほとんど重ならないもの", "旧版と同じにするという理由の文で、ほかの多くが使っているもの"), None);
}

#[test]
fn diff_parts_handles_quotes_in_the_added_text() {
    assert_eq!(super::diff_parts("「至急」旧版どおりにする", "旧版どおりにする"), ("「至急」".to_string(), String::new()));
}

#[test]
fn other_decisions_in_supplements_are_asked_separately() {
    let els: Vec<(&'static str, String, String)> = vec![
        ("要求", "REQ-1".into(), "旧版と同じ（ADR-0001）。".into()),
        ("要求", "REQ-2".into(), "旧版と同じ（ADR-0001）。".into()),
        ("要求", "REQ-3".into(), "旧版と同じ（ADR-0001）。人が決めた：順を固定する。".into()),
        ("要求", "REQ-4".into(), "旧版と同じ（ADR-0001）。プロジェクトごとに決めておけるように。".into()),
    ];
    let texts: std::collections::BTreeMap<String, String> = [("REQ-3".to_string(), "要求：三".to_string())].into_iter().collect();
    let q = super::other_decision_question("R8", &els, &texts).expect("問う");
    // 「決めた」と書いた補足だけを拾い、「決めておける」は拾わない
    assert_eq!(q.items.len(), 1);
    assert_eq!(q.items[0].0, "REQ-3（要求）　決定：人が決めた：順を固定する。");
    assert!(q.items[0].1.starts_with("本文：三"), "{:?}", q.items);
    // 共通の理由でまとめて問う一覧からは除く
    let c = super::common_reason_question("R6", &els, &texts, &Default::default(), "x").expect("問う");
    assert!(c.items.iter().all(|(k, _)| !k.contains("REQ-3")), "{:?}", c.items);
}

#[test]
fn sentences_and_comments_helpers() {
    assert_eq!(super::split_sentences("一つ目（中に。がある）。二つ目。"), vec!["一つ目（中に。がある）。".to_string(), "二つ目。".to_string()]);
    let yaml = "relations:\n  # 上の関係とは別\n\n  # 理由その一\n  # 理由その二\n  - id: REL-0002\n    upstream: a\n";
    assert_eq!(super::comments_above(yaml, "REL-0002"), "理由その一 理由その二");
    assert_eq!(super::comments_above(yaml, "REL-0009"), "");
}

#[test]
fn acceptance_is_linked_to_tests_by_name() {
    // 対応を残していない古い受領証は、名前で探す。区切りの記号と大文字・小文字は問わない。別の ID の頭（AC-0001-010）には結び付けない
    let mut rc = crate::attest::Receipt::default();
    for (n, st) in [("TestAC_0001_01_Usage", "pass"), ("TestAC_0001_010_Other", "pass"), ("test_ac_0002_03", "fail"), ("TestBoth", "pass")] {
        rc.tests.insert(n.into(), st.into());
    }
    assert_eq!(rc.tests_of("AC-0001-01"), vec![("TestAC_0001_01_Usage".to_string(), "pass".to_string())]);
    assert_eq!(rc.tests_of("AC-0002-03").len(), 1);
    assert!(rc.tests_of("AC-0003-01").is_empty());
    // 受入基準の ID にキーワードがあっても、テストは核（AC-0001-01）で結ぶ
    assert_eq!(rc.tests_of("AC-0001-01-USAGE").len(), 1);
    // 古い受領証も、コメントに ID を書いたテストの対応をコードから補う（#73）
    let acs = vec!["AC-0001-01-USAGE".to_string(), "AC-0003-01-X".to_string()];
    let refs = vec![crate::attest::TestRef { ac: "AC-0003-01-X".into(), test: "TestBoth".into(), file: "a_test.go".into() }];
    crate::attest::fill_links(&mut rc, &acs, &refs);
    assert_eq!(rc.tests_of("AC-0003-01-X").len(), 1);
    assert_eq!(rc.tests_of("AC-0001-01-USAGE").len(), 1, "名前で結び付くものも残る");
}

#[test]
fn ids_may_carry_a_keyword() {
    let feat = "format: sdh/feature@1\nid: FEAT-0001-ORDER\ntitle: t\npurpose: 注文を受けるため\nrequirements:\n  - id: REQ-0001-01-PLACE\n    ears: e\n    rationale: r\nacceptance:\n  - id: AC-0001-01-PLACE\n    requirement: REQ-0001-01-PLACE\n    given: g\n    when: w\n    then: t\n";
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\n"), ("spec/features/FEAT-0001-ORDER.yaml", feat)]);
    let errs: Vec<String> = crate::spec::validate(&s, "0").into_iter().filter(|f| f.law == "SPEC-ID").map(|f| f.message).filter(|m| m.contains("ID") || m.contains("要求")).collect();
    assert!(errs.is_empty(), "{errs:?}");
    // 目的が書いてあれば、R9 は出ない
    let v = build(&s, "feature").unwrap();
    assert!(!rules(&v.questions).contains(&"R9"));
}

#[test]
fn figure_read_aloud_uses_voicevox_audio() {
    let (_d, s) = feature_spec();
    // 聞かせる文は、見せる文と別に作る。数と単位の間の空きを詰め、読み違えやすい語（値）は読みに書き換える
    assert_eq!(super::interact::spoken(&s, "渡す値 8 個（ContainerSpec）"), "渡すあたい8個");
    assert_eq!(super::interact::spoken(&s, "<b>REL-0001</b> 既定値と数値"), "きていちとすうち");
    // 読みに書き換えた語のまわりの空きも詰める。「（続きは詳細）」と、名前の _ やオプションの -- は読まない
    assert_eq!(super::interact::spoken(&s, "値 が 8 件 です…（続きは詳細）"), "あたいが8件です");
    assert_eq!(super::interact::spoken(&s, "removed_outside を実行"), "removed outside を実行");
    // コードの名前は読まない（並べた括弧は括弧ごと）
    assert_eq!(super::interact::spoken(&s, "作業ディレクトリを目印 koya.workdir に記録する"), "作業ディレクトリを目印に記録する");
    assert_eq!(super::interact::spoken(&s, "要求に目印（koya.managed・koya.hash、使い捨てなら koya.oneshot）を入れる"), "要求に目印を入れる");
    // 見せる行に、聞かせる文と音声を付ける。ページから、VOICEVOX で作る一覧にする
    let html = format!("<template data-k=\"x\">{}</template><script>{{\"end\":{}}}</script>", super::interact::line(&s, "要求 8 件", "要求は8件です。"), super::interact::say_json(&s, "流れの手順です"));
    let jobs = super::fig_jobs(&html);
    assert_eq!(jobs.len(), 2, "{html}");
    assert!(jobs.iter().all(|j| j.audio.starts_with("audio/") && j.speaker == super::interact::FIG_SPEAKER));
    assert!(jobs.iter().any(|j| j.say == "要求は8件です。"));
    // 長い説明は、文の切れ目で切って、続きは画面にあると言う
    let long = "あ".repeat(120) + "。" + &"い".repeat(120) + "。";
    let j = super::fig_jobs(&super::interact::line(&s, "x", &long));
    assert_eq!(j[0].say, "あ".repeat(120) + "。続きは画面にあります。");
}

#[test]
fn every_page_says_where_it_is_and_the_map_lists_destinations() {
    let (_d, s) = feature_spec();
    let v = build(&s, "feature").unwrap();
    let design = super::render_design(&s, &v);
    assert!(design.contains("class=\"gnav\"") && design.contains("href=\"/m/\"") && design.contains("gk on"), "{design}");
    let map = super::render_map(&s);
    assert!(map.contains("資料の案内") && map.contains("やりたいことから探す") && map.contains("href=\"/b/feature\"") && map.contains("href=\"/s/feature\""), "{map}");
}

#[test]
fn system_name_comes_from_the_context_map() {
    // 名前を書けば、図と目的の囲みにその名前が出て、S8 は名前を問わない
    let named = "format: sdh/context-map@1\nname: 店舗注文システム\npurpose: 注文を受ける\nbackground: 手作業で困っている\ncontexts:\n  - { name: a, title: A }\n  - { name: b, title: B }\n";
    let (_d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\n"), ("spec/strategic/context-map.yaml", named)]);
    assert_eq!(super::system_name(&s).as_deref(), Some("店舗注文システム"));
    assert!(super::system_overview(&s).contains("店舗注文システム"));
    assert!(super::why_box(&s, true).contains("店舗注文システム"));
    assert!(!build(&s, "strategy").unwrap().questions.iter().any(|q| q.rule == "S8"));

    // 書かなければ、フォルダーの名前ではなく「このシステム」と出し、S8 で名前を問う
    let (d, s) = spec_with(&[("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\n"), ("spec/strategic/context-map.yaml", MAP)]);
    let folder = d.path().canonicalize().unwrap().file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(super::system_name(&s), None);
    let fig = super::system_overview(&s);
    assert!(fig.contains("このシステム"));
    assert!(!fig.contains(&folder));
    let s8 = build(&s, "strategy").unwrap().questions.into_iter().find(|q| q.rule == "S8").unwrap();
    assert!(s8.title.contains("名前"), "{}", s8.title);
}

// 審査・承認の状態は、色の種類と記号と文字で区別する。
#[test]
fn signoff_tags_differ_by_status() {
    let t = |how, st| super::signoff_tag(how, st);
    assert!(t("審査", signoff::VALID).contains("sg valid") && t("審査", signoff::VALID).contains("✓ 審査済み"));
    assert!(t("承認", signoff::STALE).contains("sg stale") && t("承認", signoff::STALE).contains("！ 再承認が必要"));
    assert!(t("承認", "none").contains("sg none") && t("承認", "none").contains("○ 未承認"));
}

// 層のある図は、初めに全部を見せる（「すべて」が押された状態）。層の無い図には「すべて」を出さない。
#[test]
fn layered_figures_start_with_everything() {
    use super::interact::{Fig, render};
    let fig = |layers: Vec<(String, String)>| render(Fig { layers, bar: String::new(), stage: "<svg></svg>".into(), hint: String::new(), tpls: vec![], tail: String::new(), caption: String::new(), attrs: String::new() });
    let h = fig(vec![("箱".into(), "箱の説明".into()), ("線".into(), "線の説明".into())]);
    assert!(h.contains("data-go=\"0\" aria-pressed=\"true\">すべて") && h.contains("data-cap=\"0\"") && h.contains("表示する範囲"), "{h}");
    assert!(!fig(vec![]).contains("すべて"));
}

// 公開契約：書いた項目が、戦略設計と検査範囲の概要・全文に出る。書いていなければ問い、[] なら「無い」と出す。
#[test]
fn contracts_are_shown_and_asked_for() {
    let map = |x: &str| format!("format: sdh/context-map@1\nname: 店\npurpose: 注文を受ける\nbackground: 手作業だった\ncontexts:\n  - {{ name: a, title: 注文 }}\n{x}");
    let field = |x: &str| format!("format: sdh/field@1\ncontexts: [a]\n{x}");
    let load = |f: &str, m: &str| spec_with(&[("spec/field.yaml", &field(f)), ("spec/strategic/context-map.yaml", &map(m))]);
    let asked = |s: &Spec, b: &str, r: &str| build(s, b).unwrap().questions.iter().any(|q| q.rule == r);
    let (_d, s) = load(
        "external_contracts:\n  - { name: 決済の API, kind: Web API, provider: 決済 A 社, contexts: [a], items: [{ name: POST /pay, description: 支払う }] }\n",
        "public_contracts:\n  - { name: 注文の API, kind: Web API, used_by: 店舗の端末, items: [{ name: POST /orders, description: 注文を受ける }] }\n",
    );
    assert!(!asked(&s, "field", "F8") && !asked(&s, "strategy", "S9"));
    for (b, name, item, who) in [("strategy", "注文の API", "POST /orders", "店舗の端末"), ("field", "決済の API", "POST /pay", "決済 A 社")] {
        let v = build(&s, b).unwrap();
        let full = render_detail(&s, &v, "all").html.replace("<wbr>", "");
        assert!(full.contains(name) && full.contains(item) && full.contains(who), "{full}");
        let sum = super::render_design(&s, &v);
        assert!(sum.contains(name) && sum.contains(who), "{sum}");
    }
    let (_d, s) = load("", "");
    assert!(asked(&s, "field", "F8") && asked(&s, "strategy", "S9"));
    let (_d, s) = load("external_contracts: []\n", "public_contracts: []\n");
    assert!(!asked(&s, "field", "F8") && !asked(&s, "strategy", "S9"));
    assert!(render_detail(&s, &build(&s, "strategy").unwrap(), "all").html.contains("外部に公開しているものはありません"));
}

// 今のコミットの受領証が無くても、実装と検証の表には「実際の結果」を出す（いちばん新しい受領証の結果と、その断り書き）。
#[test]
fn verify_detail_falls_back_to_the_latest_receipt() {
    let (_d, s) = feature_spec();
    let mut v = build(&s, "verify").unwrap();
    let none = render_detail(&s, &v, "FEAT-0001").html;
    assert!(none.contains("<th>実際の結果（テストの記録）</th>") && none.contains("まだテストを実行していません"), "{none}");
    let mut rc = crate::attest::Receipt { commit: "fedcba9876543210".into(), at: "2026-12-01T09:00:00Z".into(), ..Default::default() };
    rc.results.insert("AC-0001-01".into(), "pass".into());
    rc.tests.insert("TestAC_0001_01_X".into(), "pass".into());
    rc.evidence.insert("TestAC_0001_01_X".into(), "    x_test.go:12: 実際: 合計=1200\n    x_test.go:12: 実際: 合計=1200".into());
    v.verify.as_mut().unwrap().latest = Some(rc);
    let old = render_detail(&s, &v, "FEAT-0001").html;
    assert!(old.contains("<pre class=\"verb vact\">合計=1200</pre>") && old.contains("fedcba987654") && old.contains("今のコミットでは"), "{old}");
}

// CSS は生の文字列なので、行末に \\ を残すと、次の規則が効かなくなる（図の箱が黒くなる）。
#[test]
fn page_css_has_no_stray_backslash_at_line_end() {
    let (_d, s) = feature_spec();
    let h = render_detail(&s, &build(&s, "feature").unwrap(), "FEAT-0001").html;
    let css = &h[h.find("<style>").unwrap()..h.find("</style>").unwrap()];
    assert!(css.contains(".wfn{") && !css.contains("\\\n"));
}
