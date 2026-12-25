//! FEAT-0004-VISUAL の受入テスト：AI の目視を検査し、観測事実にする。

use sdh::foundation::domain::json_read;
use sdh::observation::application::observe::observe;
use sdh::observation::domain::source_digest::SourceDigest;
use sdh::observation::presentation;
use sdh::specification::application::load::load;

use super::support::spec_project::HARNESS;
use super::support::{Output, Workspace, strings};

const V: &str = ".sdh/visual/v.ndjson";
const X: &str = "src/a/domain/X.cs";
const Y: &str = "src/a/infra/Y.cs";
const USAGE: &str = "使い方: sdh visual verify|plan [--root <パス>] [--format text|json]\n";
const NO_SPEC: &str = "spec/ がありません。--root でリポジトリの根を指定してください\n";
const NOT_VISUAL: &str = "evidence.origin は visual でなければならない";
const CONTEXTS: &str = r#"
    - { match: "src/a/domain/**", context: a, layer: domain }
    - { match: "src/a/infra/**", context: a, layer: infrastructure }"#;

/// 内容が「L1」と改行の X.cs がある案件。C# は目視で読む。
fn project() -> Workspace {
    with_readers("    - { lang: csharp, by: visual, extensions: [.cs] }")
}

fn with_readers(readers: &str) -> Workspace {
    let w = Workspace::empty();
    let field = format!(
        "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\ncode:\n  include: [\"src/**\"]\n  readers:\n{readers}\n  contexts:{CONTEXTS}\n"
    );
    w.write("spec/harness.yaml", HARNESS).write("spec/field.yaml", field);
    w.write("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - name: a\n").write(X, "L1\n");
    w
}

fn digest(content: &str) -> String {
    SourceDigest::of(content.as_bytes()).as_str().to_string()
}

/// ファイル path の今の内容に対する、有効な目視の行。
fn entry(path: &str, content: &str) -> String {
    let digest = digest(content);
    format!(
        r#"{{"kind":"effect","axis":"data","subject":"S","predicate":"p","content":{{"value":"str","evidence":{{"origin":"visual","source":"{path}:1","digest":"{digest}"}}}}}}"#
    )
}

/// X.cs への有効な行。
fn valid() -> String {
    entry(X, "L1\n")
}

fn changed(from: &str, to: &str) -> String {
    let line = valid();
    assert!(line.contains(from), "{from}");
    line.replacen(from, to, 1)
}

/// 今の内容と合わないハッシュ値を書いた、X.cs への行。
fn stale() -> String {
    changed(&digest("L1\n"), "sha256:0")
}

fn not_visual() -> String {
    changed(r#""origin":"visual""#, r#""origin":"telescope""#)
}

fn sdh_visual(w: &Workspace, args: &[&str]) -> Output {
    let args = [&strings(args)[..], &strings(&["--root", w.path().to_str().unwrap()])].concat();
    let (mut out, mut err) = (vec![], vec![]);
    let code = presentation::visual::visual(&args, &mut out, &mut err);
    let output = Output { code, stdout: String::from_utf8(out).unwrap(), stderr: String::from_utf8(err).unwrap() };
    println!("実際: visual {} 終了コード={} 標準出力={:?} 標準エラー={:?}", args[0], output.code, output.stdout, output.stderr);
    output
}

/// 目視の行 lines を書いて verify を実行する。
fn verify(w: &Workspace, lines: &[String]) -> Output {
    w.write(V, lines.join("\n") + "\n");
    sdh_visual(w, &["verify"])
}

fn expect(output: &Output, code: i32, stdout: &str) {
    assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (code, stdout, ""));
}

/// 目視を観測事実にした行。
fn facts(w: &Workspace) -> Vec<String> {
    let args = strings(&["--root", w.path().to_str().unwrap(), "--origin", "visual"]);
    let (mut out, mut err) = (vec![], vec![]);
    assert_eq!(presentation::observe::observe(&args, "0.9.19", &mut out, &mut err), 0);
    let lines: Vec<String> = String::from_utf8(out).unwrap().lines().map(str::to_string).collect();
    println!("実際: 目視の観測事実={lines:?}");
    lines
}

#[test]
fn ac_0004_01_fields() {
    let evidence = valid().split_once(r#""evidence":"#).unwrap().1.strip_suffix("}}").unwrap().to_string();
    let digest = format!(r#","digest":"{}""#, digest("L1\n"));
    let no_content = r#"{"kind":"effect","axis":"data","subject":"S","predicate":"p"}"#;
    for (line, reason) in [
        ("bad".to_string(), "JSON として読めない"),
        (no_content.to_string(), "content が無いか、形が違う"),
        (changed(r#""axis":"data""#, r#""axis":"""#), "kind・axis・subject・predicate のどれかが無い"),
        (changed("effect", "nope"), "kind \"nope\" は観測事実の種類にない"),
        (not_visual(), NOT_VISUAL),
        (changed(&digest, ""), "evidence の source か digest が無い"),
        (changed(r#""effect""#, "1"), "JSON として読めない"),
        (changed(&evidence, r#""x""#), "content が無いか、形が違う"),
    ] {
        let output = verify(&project(), &[line]);
        expect(&output, 1, &format!("目視 1 件：誤り 1 件、古い 0 件\n[誤り] {V}:1  {reason}\n"));
    }
}

#[test]
fn ac_0004_02_kinds() {
    let kinds =
        ["component", "relation", "capability", "state", "effect", "authority", "contract", "convention", "translation", "runtime", "trace"];
    let lines = kinds.map(|kind| changed("effect", kind));
    expect(&verify(&project(), &lines), 0, "目視 11 件：誤り 0 件、古い 0 件\n");
}

#[test]
fn ac_0004_03_files() {
    let w = project();
    w.write(".sdh/visual/sub/x.ndjson", "bad\n").write(".sdh/visual/x.json", "bad\n");
    let output = verify(&w, &[valid(), String::new(), "bad".into()]);
    expect(&output, 1, &format!("目視 2 件：誤り 1 件、古い 0 件\n[誤り] {V}:3  JSON として読めない\n"));
}

/// 出典を変えた行。
fn sourced(source: &str) -> String {
    changed(&format!("{X}:1"), source)
}

#[test]
fn ac_0004_04_path() {
    let output = verify(&project(), &["../x.cs:1", "/etc/hosts:1", "src/none.cs:3"].map(sourced));
    let relative = "出典のパスは、根からの相対パスでなければならない";
    let want = format!(
        "目視 3 件：誤り 3 件、古い 0 件\n[誤り] {V}:1  {relative}\n[誤り] {V}:2  {relative}\n[誤り] {V}:3  出典のファイル src/none.cs が無い\n"
    );
    expect(&output, 1, &want);
}

/// ドライブの文字で始まるパスは、Windows でだけ絶対パスになる。
#[cfg(windows)]
#[test]
fn ac_0004_04_path_with_drive() {
    let output = verify(&project(), &["C:/x.cs:1", r"C:\\x.cs:1"].map(sourced));
    let relative = "出典のパスは、根からの相対パスでなければならない";
    expect(&output, 1, &format!("目視 2 件：誤り 2 件、古い 0 件\n[誤り] {V}:1  {relative}\n[誤り] {V}:2  {relative}\n"));
}

#[test]
fn ac_0004_05_line() {
    let output = verify(&project(), &["", ":1", ":2", ":3"].map(|line| sourced(&format!("{X}{line}"))));
    expect(&output, 1, &format!("目視 4 件：誤り 1 件、古い 0 件\n[誤り] {V}:4  出典の行 3 が、{X} に無い\n"));
}

#[test]
fn ac_0004_06_changed() {
    let w = project();
    w.write(X, "L1\r\n");
    let output = verify(&w, &[valid()]);
    expect(&output, 0, &format!("目視 1 件：誤り 0 件、古い 1 件\n[古い] {V}:1  出典のファイルが、目視の後に変わった\n"));
}

#[test]
fn ac_0004_07_invalid_wins() {
    let line = stale().replace(&format!("{X}:1"), &format!("{X}:9"));
    expect(&verify(&project(), &[line]), 1, &format!("目視 1 件：誤り 1 件、古い 0 件\n[誤り] {V}:1  出典の行 9 が、{X} に無い\n"));
}

#[test]
fn ac_0004_08_json() {
    for (line, code, status, reason) in
        [(not_visual(), 1, "invalid", NOT_VISUAL), (stale(), 0, "stale", "出典のファイルが、目視の後に変わった")]
    {
        let w = project();
        w.write(V, format!("{}\n{line}\n", valid()));
        let output = sdh_visual(&w, &["verify", "--format", "json"]);
        assert_eq!(output.code, code);
        let want = format!(r#"[{{"file":"{V}:2","status":"{status}","reason":"{reason}"}}]"#);
        assert_eq!(sorted(&output.stdout), sorted(&want));
    }
}

/// JSON のオブジェクトの配列を、キーの順によらずに比べる形にする。
fn sorted(json: &str) -> Vec<Vec<(String, String)>> {
    let of = |v: &sdh::foundation::domain::json::JsonValue| {
        let sdh::foundation::domain::json::JsonValue::Object(items) = v else { panic!("オブジェクトではない：{v:?}") };
        let mut items: Vec<(String, String)> = items.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string())).collect();
        items.sort();
        items
    };
    json_read::parse(json).unwrap().as_array().unwrap().iter().map(of).collect()
}

#[test]
fn ac_0004_09_empty() {
    expect(&sdh_visual(&project(), &["verify"]), 0, "目視 0 件：誤り 0 件、古い 0 件\n");
}

#[test]
fn ac_0004_10_usage() {
    let w = project();
    let mut err = vec![];
    let code = presentation::visual::visual(&[], &mut vec![], &mut err);
    println!("実際: visual 終了コード={code} 標準エラー={:?}", String::from_utf8_lossy(&err));
    assert_eq!((code, String::from_utf8(err).unwrap().as_str()), (2, USAGE));
    for (output, want) in [(sdh_visual(&w, &["foo"]), USAGE), (sdh_visual(&Workspace::empty(), &["verify"]), NO_SPEC)] {
        assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (2, "", want));
    }
}

/// X.cs の目視が古く、Y.cs の目視が無く、Z.cs の目視が今の内容と合う案件。
fn listed() -> Workspace {
    let w = with_readers("    - { lang: csharp, by: visual, extensions: [.CS] }");
    w.write(X, "L2\n").write(Y, "Y\n").write("src/a/infra/Z.cs", "Z\n");
    w.write(V, format!("{}\n{}\n", valid(), entry("src/a/infra/Z.cs", "Z\n")));
    w
}

const Y_DIGEST: &str = "sha256:d08c5f95ebb8581ee4e5c0a2ee534d5a10d3c8e7f3a18d961adf902602bbd8a3";

#[test]
fn ac_0004_11_list() {
    let want = format!("{X}  目視が古い  {}\n{Y}  目視が無い  {Y_DIGEST}\n", digest("L2\n"));
    expect(&sdh_visual(&listed(), &["plan"]), 0, &want);
}

#[test]
fn ac_0004_12_plan_json() {
    let output = sdh_visual(&listed(), &["plan", "--format", "json"]);
    let x = digest("L2\n");
    let want = format!(
        r#"[{{"file":"{X}","digest":"{x}","reason":"stale"}},{{"file":"{Y}","digest":"{Y_DIGEST}","reason":"no_visual"}}]"#
    );
    assert_eq!(output.code, 0);
    assert_eq!(sorted(&output.stdout), sorted(&want));
}

#[test]
fn ac_0004_13_both() {
    let w = project();
    w.write(V, format!("{}\n{}\n", valid(), stale()));
    expect(&sdh_visual(&w, &["plan"]), 0, &format!("{X}  目視が古い  {}\n", digest("L1\n")));
}

#[test]
fn ac_0004_14_done() {
    let w = project();
    w.write(V, valid());
    expect(&sdh_visual(&w, &["plan"]), 0, "目視が要る部分はありません\n");
}

#[test]
fn ac_0004_15_valid_only() {
    let w = project();
    w.write(V, [valid(), not_visual(), stale()].join("\n"));
    let facts = facts(&w);
    assert_eq!(facts.len(), 1);
    assert!(facts[0].contains(r#""observer":".sdh/visual/v.ndjson#1""#));
}

#[test]
fn ac_0004_16_context() {
    let w = project();
    w.write("src/z/X.cs", "L1\n");
    let with = |line: String, subject: &str, value: &str| line.replace(r#""S""#, &format!("\"{subject}\"")).replace(r#""str""#, value);
    let writes = with(valid(), "X", r#"{"b":"<x>&","a":1.0,"context":"zzz"}"#).replace(r#""p""#, r#""writes""#);
    let depends = with(valid(), "X", r#"{"target":"src/a/infra/Y.cs"}"#)
        .replace(r#""p""#, r#""depends_on""#)
        .replace(r#""kind":"effect","axis":"data""#, r#""kind":"relation","axis":"dependency""#);
    let outside = with(entry("src/z/X.cs", "L1\n"), "Z", r#"{"context":"zzz"}"#);
    w.write(V, [writes, depends, outside, valid()].join("\n"));
    let facts = facts(&w);
    assert_eq!(facts.len(), 4);
    for (id, value) in [
        (r#""id":"F-ec03a6680a3b2e48""#, r#""value":{"a":1,"b":"<x>&","context":"a","layer":"domain"}"#),
        (
            r#""id":"F-d74ee0eba16266e9""#,
            r#""value":{"from_context":"a","from_layer":"domain","target":"src/a/infra/Y.cs","to_context":"a","to_layer":"infrastructure"}"#,
        ),
        (r#""subject":"Z""#, r#""value":{"context":"zzz"}"#),
        (r#""subject":"S""#, r#""value":"str""#),
    ] {
        assert!(facts.iter().any(|line| line.contains(id) && line.contains(value)), "{id} {value}");
    }
}

#[test]
fn ac_0004_17_missing() {
    let w = project();
    w.write(V, valid()).write(Y, "Y\n");
    let found: Vec<(String, String)> =
        observe(&load(w.path()).unwrap(), "0.9.19").unobserved.into_iter().map(|u| (u.what, u.reason)).collect();
    println!("実際: 未観測={found:?}");
    let reason = "目視が無い（読み方が目視の言語）。sdh visual plan で、目視をする部分が分かる";
    assert_eq!(found, [(Y.to_string(), reason.to_string())]);
}

#[test]
fn ac_0004_18_trailing() {
    expect(&verify(&project(), &[valid() + " trailing"]), 0, "目視 1 件：誤り 0 件、古い 0 件\n");
}

#[test]
fn ac_0004_19_plan_scope() {
    let w = with_readers("    - { lang: csharp, by: visual, extensions: [.cs] }\n    - { lang: java, by: telescope }");
    let java = "src/a/domain/J.java";
    w.write(java, "class J {}\n").write("out/o.txt", "o\n");
    w.write(V, [not_visual(), entry(java, "old"), entry("out/o.txt", "old")].join("\n"));
    let want = format!(
        "out/o.txt  目視が古い  {}\n{java}  目視が古い  {}\n{X}  目視が無い  {}\n",
        digest("o\n"),
        digest("class J {}\n"),
        digest("L1\n")
    );
    expect(&sdh_visual(&w, &["plan"]), 0, &want);
}

#[test]
fn ac_0004_20_other_format() {
    expect(&sdh_visual(&project(), &["verify", "--format", "xml"]), 0, "目視 0 件：誤り 0 件、古い 0 件\n");
}
