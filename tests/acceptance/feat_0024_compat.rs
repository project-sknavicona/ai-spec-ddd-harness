//! FEAT-0024-COMPAT の受入テスト：0.9.19 との互換と、コードの構成の検査。
//! 0.9.19 の出力の記録との比較は feat_0024_baseline.rs にある。

use std::collections::BTreeSet;

use sdh::attestation::domain::receipt::Receipt;
use sdh::attestation::infrastructure::receipt_files;
use sdh::confirmation::domain::waiver::{Waiver, WaiverRecords};
use sdh::foundation::domain::args::{CommandOptions, ParsedArgs};
use sdh::foundation::domain::json::{self, JsonValue, ToJson};
use sdh::foundation::domain::path::match_path;
use sdh::foundation::domain::yaml_decode::{self, FromNode};
use sdh::foundation::domain::yaml_node;
use sdh::foundation::domain::yaml_write::{YamlValue, emit, scalar};
use sdh::foundation::domain::json_read;
use sdh::foundation::infrastructure::files;
use sdh::specification::application::load::load;
use sdh::specification::domain::bundle::BundleName;
use sdh::specification::domain::content_digest::ContentDigest;
use sdh::{json_map, yaml_fields};

use crate::support::judging::{input_on_disk, judged, messages};
use crate::support::rust_source::{Reference, Source, product_files, rust_files};
use crate::support::spec_project::{SpecProject, command, lines, raw_command};
use crate::support::yaml_write_0_9_19;
use crate::support::{Workspace, enter, repo_file, repo_root, strings};

// ---- REQ-0024-01-JSON

#[test]
fn ac_0024_01_number() {
    let floats = [1.0, 0.5, 123456789.0, 0.000001, 0.00000012, 1e21, 1e20, -0.0];
    let mut got: Vec<String> = floats.iter().map(|f| json::compact(&f.to_json())).collect();
    got.push(json::compact(&10i64.to_json()));
    println!("実際: 数={got:?}");
    assert_eq!(got, ["1", "0.5", "123456789", "0.000001", "1.2e-7", "1e+21", "100000000000000000000", "-0", "10"]);
}

#[test]
fn ac_0024_02_escape() {
    let v = JsonValue::Array(vec![JsonValue::str("\"\\\n\t\u{1}\u{2028}<>&日本")]);
    let kept = r#""\"\\\n\t\u0001\u2028<>&日本""#;
    let escaped = r#""\"\\\n\t\u0001\u2028\u003c\u003e\u0026日本""#;
    let cases = [
        ("(a)", json::compact_escaped(&v), format!("[{escaped}]")),
        ("(b)", json::compact(&v), format!("[{kept}]")),
        ("(c)", json::pretty(&v), format!("[\n  {kept}\n]\n")),
        ("(d)", json::pretty_escaped(&v), format!("[\n  {escaped}\n]")),
    ];
    for (style, got, want) in cases {
        println!("実際: {style}={got:?}");
        assert_eq!(got, want, "{style}");
    }
}

/// 受領証のファイルは (d)、hook.ndjson は (a)、フックの標準出力は (b) の書き方で書く。
#[test]
fn ac_0024_02_escape_in_written_files() {
    let w = SpecProject::new().on_disk();
    let receipt = Receipt { commit: "a".into(), command: strings(&["<>&日本"]), ..Receipt::default() };
    let written = w.read(&receipt_files::save(w.path(), &receipt).unwrap());
    println!("実際: 受領証={written}");
    assert!(written.contains("\n  \"command\": [\n    \"\\u003c\\u003e\\u0026日本\"\n  ]"));

    let input = json_map! {
        "cwd" => w.path().to_str().unwrap(), "tool_name" => "Write", "tool_input" => json_map! {"file_path" => "spec/approvals/<>&日本.yaml"},
    };
    let output = enter(&["hook", "pre-tool-use"], &json::compact(&input));
    let log = w.read(".sdh/log/hook.ndjson");
    println!("実際: 標準出力={}\n実際: hook.ndjson={log}", output.stdout);
    let answer = json_read::parse(&output.stdout).unwrap();
    assert_eq!(output.stdout.trim_end(), json::compact(&answer));
    assert!(log.contains(r"spec/approvals/\u003c\u003e\u0026日本.yaml") && log.lines().count() == 1);
    assert!(output.stdout.contains("spec/approvals/<>&日本.yaml") && output.stdout.trim_end().lines().count() == 1);
}

#[test]
fn ac_0024_03_layout() {
    let v = JsonValue::object([
        ("z", JsonValue::Array(vec![])),
        ("a", JsonValue::object::<String>([])),
        ("list", vec![1i64, 2].to_json()),
        ("table", json_map! {"z" => 1i64, "a" => 2i64}),
    ]);
    let got = json::pretty(&v);
    println!("実際: 出力={got:?}");
    assert_eq!(got, "{\n  \"z\": [],\n  \"a\": {},\n  \"list\": [\n    1,\n    2\n  ],\n  \"table\": {\n    \"a\": 2,\n    \"z\": 1\n  }\n}\n");
}

#[test]
fn ac_0024_04_parse() {
    let got = json_read::parse(r#"{"a": [1, 2.5, "x\u00e9"], "b": null, "c": true}"#).map(|v| json::compact(&v));
    println!("実際: 1 つ目={got:?}");
    assert_eq!(got.as_deref(), Ok(r#"{"a":[1,2.5,"xé"],"b":null,"c":true}"#));
    for src in ["{", "{} x"] {
        let got = json_read::parse(src);
        println!("実際: {src:?}={got:?}");
        assert!(got.is_err());
    }
}

// ---- REQ-0024-02-YAML-WRITE

#[test]
fn ac_0024_05_quote() {
    let double = [
        "", "1", "0x1F", "1e3", "true", "yes", "No", "2026-11-22T15:51:48Z", "~", "null", "y", "on", "off", "2026-12-31", "2026-12-31 に確認", "ab\tc",
    ];
    let single = ["m: x", "a #b", "- a", "a:", " a", "#a", "@a", "[a]", ",a"];
    let plain = ["a", "-a", "a:b", "?a", "0.1.0", "a'b", "注文：x", "spec/x.yaml:12"];
    let double = double.map(|s| (s, format!("\"{}\"", s.replace('\t', "\\t"))));
    let single = single.map(|s| (s, format!("'{s}'")));
    let plain = plain.map(|s| (s, s.to_string()));
    for (s, want) in double.iter().chain(&single).chain(&plain) {
        let got = scalar(s);
        let written = emit(&YamlValue::map([("k", (*s).into()), ("list", YamlValue::strs(&[s]))]));
        let top = yaml_node::parse(&written).unwrap().unwrap();
        let read = (String::from_node(top.get("k").unwrap(), &mut vec![]), top.get("list").unwrap().content[0].value.clone());
        println!("実際: {s:?} の書き方={got} 読み直した値={read:?}");
        assert_eq!(got, *want);
        assert_eq!(read, (s.to_string(), s.to_string()));
    }
}

#[test]
fn ac_0024_06_layout() {
    let file = YamlValue::map([("path", "a".into()), ("blob", "b".into())]);
    let record = YamlValue::map([
        ("format", "sdh/signoff@1".into()),
        ("at", "2026-11-22T15:51:48Z".into()),
        ("tool_version", "0.1.0".into()),
        ("files", YamlValue::Seq(vec![file])),
    ]);
    let got = emit(&record);
    println!("実際: 記録={got:?}");
    assert_eq!(got, "format: sdh/signoff@1\nat: \"2026-11-22T15:51:48Z\"\ntool_version: 0.1.0\nfiles:\n    - path: a\n      blob: b\n");
    let empty = emit(&YamlValue::map([("files", YamlValue::Seq(vec![]))]));
    println!("実際: 空の一覧={empty:?}");
    assert_eq!(empty, "files: []\n");
}

#[test]
fn ac_0024_07_multiline() {
    for (value, want) in [("あ\nい", "k: |-\n    あ\n    い\n"), ("あ\nい\n", "k: |\n    あ\n    い\n")] {
        let got = emit(&YamlValue::map([("k", value.into())]));
        let read = yaml_node::parse(&got).unwrap().unwrap().get("k").unwrap().value.clone();
        println!("実際: 書き方={got:?} 読み直した値={read:?}");
        assert_eq!((got.as_str(), read.as_str()), (want, value));
    }
}

/// 文字列を、項目の値・一覧の要素・一覧の中の項目の値にした YAML の値。
fn placed(s: &str) -> [YamlValue; 3] {
    let value = |v| YamlValue::map([("k", v), ("z", "t".into())]);
    [value(s.into()), value(YamlValue::strs(&[s])), value(YamlValue::Seq(vec![YamlValue::map([("p", s.into())])]))]
}

/// [`placed`] を書いた YAML から、文字列を読み直す。YAML として読めなければ None。
fn read_back(written: &str) -> Option<String> {
    let top = yaml_node::parse(written).ok()??;
    let mut node = top.get("k")?;
    while let Some(last) = node.content.last() {
        node = last;
    }
    (top.get("z")?.value == "t").then(|| node.value.clone())
}

#[test]
fn ac_0024_39_list_multiline() {
    let cases = [
        ("あ\nい", r#""あ\nい""#),
        ("あ\n", r#""あ\n""#),
        ("a を直す\nb: c", r#""a を直す\nb: c""#),
        ("\"a\" と \\\nい", r#""\"a\" と \\\nい""#),
    ];
    for (value, want) in cases {
        let got = emit(&placed(value)[1]);
        let read = read_back(&got);
        println!("実際: 書き方={got:?} 読み直した値={read:?}");
        assert_eq!(got, format!("k:\n    - {want}\nz: t\n"));
        assert_eq!(read.as_deref(), Some(value));
    }
}

#[test]
fn ac_0024_40_edge_multiline() {
    let cases = [("\n", r"\n"), (" あ\nい", r" あ\nい"), ("\n あ", r"\n あ"), ("あ\n\n", r"あ\n\n"), ("あ\r\nい", r"あ\x0D\nい")];
    for (value, want) in cases {
        let got = emit(&placed(value)[0]);
        let read = read_back(&got);
        println!("実際: 書き方={got:?} 読み直した値={read:?}");
        assert_eq!(got, format!("k: \"{want}\"\nz: t\n"));
        assert_eq!(read.as_deref(), Some(value));
    }
}

/// 部品を 1〜4 個つないだ、すべての組み合わせで比べる。
#[test]
fn ac_0024_41_keep_multiline() {
    let parts = ["\n", "\r", " ", "a", "あ", ":", "#", "-", "\"", "'", "\\", "\t", "\u{1}", "\0"];
    let mut texts = vec![String::new()];
    let mut from = 0;
    for _ in 0..4 {
        let until = texts.len();
        for i in from..until {
            texts.extend(parts.map(|part| format!("{}{part}", texts[i])));
        }
        from = until;
    }
    let (mut kept, mut changed) = (0, 0);
    for text in &texts {
        for value in placed(text) {
            let (now, before) = (emit(&value), yaml_write_0_9_19::emit(&value));
            assert_eq!(read_back(&now).as_ref(), Some(text), "{now:?}");
            if read_back(&before).as_ref() == Some(text) {
                assert_eq!(now, before);
                kept += 1;
            } else {
                assert!(text.contains(['\n', '\r']), "{text:?}");
                changed += 1;
            }
        }
    }
    println!("実際: 文字列={} 個 0.9.19 と同じ={kept} 件 書き方を変えた={changed} 件", texts.len());
    assert!(texts.len() >= 10_000 && kept > 0 && changed > 0);
}

/// 理由が reason の受容の、受容のハッシュ値と、今の書き方・0.9.19 の書き方のそれぞれから求めた値。
fn waiver_digests(reason: &str) -> [String; 3] {
    let waiver = Waiver { law: "L".into(), bundle: "field".into(), reason: reason.into(), ..Waiver::default() };
    let records = WaiverRecords { format: "sdh/acceptances@1".into(), waivers: vec![waiver] };
    let YamlValue::Map(items) = records.to_yaml() else { panic!("表ではない") };
    let own = &items[1].1;
    let written = [emit(own), yaml_write_0_9_19::emit(own)];
    println!("実際: 今の書き方と 0.9.19 の書き方={written:?}");
    let [now, before] = written.map(|text| ContentDigest::of(text.as_bytes(), false).to_string());
    [records.digest_for(&BundleName::parse("field").unwrap()).unwrap().blob, now, before]
}

#[test]
fn ac_0024_42_waiver_digest() {
    let [kept, changed] = ["あ\nい", " あ\nい"].map(waiver_digests);
    println!("実際: 元に戻る理由（受容のハッシュ値・今・0.9.19）={kept:?} 元に戻らない理由={changed:?}");
    assert_eq!(kept[0], kept[2]);
    assert_eq!(changed[0], changed[1]);
    assert_ne!(changed[0], changed[2]);
}

// ---- REQ-0024-03-YAML-READ

#[test]
fn ac_0024_08_lines() {
    let top = yaml_node::parse("format: a\nn: x\nfiles:\n    - path: p\n      blob: b\n").unwrap().unwrap();
    let first = &top.get("files").unwrap().content[0];
    let got = (top.line, first.line, first.get("blob").unwrap().line);
    println!("実際: 全体・files の 1 つ目・blob の値の行={got:?}");
    assert_eq!(got, (1, 4, 5));
}

/// BOM と CRLF のファイルを、元のファイルと同じ木（行番号を含む）に読む。sdh check の結果の比較は、feat_0024_command.rs の ac_0024_09_bom にある。
#[test]
fn yaml_with_bom_and_crlf_reads_as_the_same_tree() {
    let w = Workspace::from_case("01-example-valid");
    let yaml: Vec<String> = w.files().into_iter().filter(|f| f.starts_with("spec/") && f.ends_with(".yaml")).collect();
    println!("実際: 比較したファイルの数={}", yaml.len());
    assert!(!yaml.is_empty());
    for f in yaml {
        let text = w.read(&f).replace("\r\n", "\n");
        let windows = format!("\u{feff}{}", text.replace('\n', "\r\n"));
        assert_eq!(yaml_node::parse(&windows), yaml_node::parse(&text), "{f}");
    }
}

#[derive(Default)]
struct Typed {
    number: f64,
    integer: i64,
    flag: bool,
}
yaml_fields!(Typed { number: "number", integer: "integer", flag: "flag" });

#[test]
fn ac_0024_10_values() {
    let read = |key: &str, value: &str| yaml_decode::from_str::<Typed>(&format!("{key}: {value}\n"));
    let integers = ["0x10", "0o17", "0b11", "1_000"].map(|v| read("integer", v).unwrap().integer);
    println!("実際: 整数={integers:?}");
    assert_eq!(integers, [16, 15, 3, 1000]);
    let numbers = ["0x10", "0o17", "0b11", "1_000", ".inf", "~", "null"].map(|v| read("number", v).unwrap().number);
    println!("実際: 数={numbers:?}");
    assert_eq!(numbers, [16.0, 15.0, 3.0, 1000.0, f64::INFINITY, 0.0, 0.0]);
    let flags = ["True", "~", "null"].map(|v| read("flag", v).unwrap().flag);
    println!("実際: 真偽値={flags:?}");
    assert_eq!(flags, [true, false, false]);
    for (key, value) in [("flag", "yes"), ("integer", "\"3\""), ("number", "\"3\"")] {
        let e = read(key, value).err();
        println!("実際: {key} の {value} の誤り={e:?}");
        assert!(e.is_some_and(|e| e.starts_with("line 1: cannot unmarshal !!str ")));
    }
}

// ---- REQ-0024-04-FLAGS（読み取りの部分。コマンドの出力と終了コードは、feat_0024_command.rs にある）

fn parse(options: &CommandOptions, args: &[&str]) -> (Option<ParsedArgs>, String) {
    let mut stderr = vec![];
    let parsed = options.parse(&strings(args), &mut stderr);
    (parsed, String::from_utf8(stderr).unwrap())
}

fn check_options() -> CommandOptions {
    CommandOptions::new("check").text("root", ".", "リポジトリの根").text("base", "", "比較する基点").switch("new-only", "新しい指摘だけを出す")
}

fn story_options() -> CommandOptions {
    CommandOptions::new("story list").text("root", ".", "リポジトリの根").integer("depth", 0, "木の深さ")
}

#[test]
fn options_can_be_written_in_every_form() {
    for args in [&["--root", "p"][..], &["-root", "p"], &["--root=p"], &["-root=p", "--new-only=false"], &["--root", "q", "--root", "p"]] {
        let (given, stderr) = parse(&check_options(), args);
        let given = given.expect(&stderr);
        println!("実際: {args:?} の root={} new-only={}", given.text("root"), given.is_on("new-only"));
        assert_eq!((given.text("root"), given.is_on("new-only"), given.positional().len()), ("p", false, 0));
    }
    for args in [&["tree", "STORY-0001", "--root", "p"][..], &["tree", "--root", "p", "STORY-0001"]] {
        let given = parse(&story_options(), args).0.unwrap();
        println!("実際: {args:?} の位置引数={:?}", given.positional());
        assert_eq!((given.text("root"), given.positional()), ("p", &strings(&["tree", "STORY-0001"])[..]));
    }
    let given = parse(&story_options(), &["a", "--", "--root", "-", "--"]).0.unwrap();
    println!("実際: -- の右={:?}", given.positional());
    assert_eq!((given.text("root"), given.positional()), (".", &strings(&["a", "--root", "-", "--"])[..]));
}

#[test]
fn wrong_options_print_the_reason_and_usage() {
    let cases = [
        (check_options(), &["--nope"][..], "flag provided but not defined: -nope", "Usage of check:"),
        (check_options(), &["--root"], "flag needs an argument: -root", "Usage of check:"),
        (check_options(), &["---x"], "bad flag syntax: ---x", "Usage of check:"),
        (check_options(), &["--new-only=maybe"], "invalid boolean value \"maybe\" for -new-only: parse error", "Usage of check:"),
        (story_options(), &["--depth", "x"], "invalid value \"x\" for flag -depth: parse error", "Usage of story list:"),
    ];
    for (options, args, reason, usage) in cases {
        let (given, stderr) = parse(&options, args);
        let first: Vec<&str> = stderr.lines().take(2).collect();
        println!("実際: {args:?}={first:?}");
        assert!(given.is_none());
        assert_eq!(first, [reason, usage]);
    }
}

#[test]
fn help_lists_options_with_types_and_defaults() {
    let options = check_options().integer("depth", 0, "木の深さ").integer("n", 10, "テストの数").repeated("junit", "XML の場所");
    for args in [["-h"], ["--help"]] {
        let (given, stderr) = parse(&options, &args);
        println!("実際: {args:?}={stderr:?}");
        assert!(given.is_none());
        assert_eq!(
            stderr,
            "Usage of check:\n  -root string\n    \tリポジトリの根 (default \".\")\n  -base string\n    \t比較する基点\n  -new-only\n    \t新しい指摘だけを出す\n  -depth int\n    \t木の深さ\n  -n int\n    \tテストの数 (default 10)\n  -junit value\n    \tXML の場所\n"
        );
    }
}

// ---- REQ-0024-09-OFFLINE

/// ネットワークに接続する型を使う行。
fn network_uses(s: &Source) -> Vec<usize> {
    let types = ["TcpStream", "TcpListener", "UdpSocket"];
    let mut lines: BTreeSet<usize> = s.references().iter().filter(|r| r.is_in("std::net")).map(|r| r.line).collect();
    lines.extend(types.iter().flat_map(|t| s.lines_of(&[t])));
    lines.into_iter().collect()
}

#[test]
fn ac_0024_27_no_socket() {
    let using: Vec<String> = rust_files(repo_root(), "src").iter().filter(|s| !network_uses(s).is_empty()).map(|s| s.path.clone()).collect();
    println!("実際: ネットワークを使うファイル={using:?}");
    assert!(using.iter().all(|f| f.starts_with("src/showcase/infrastructure/")), "{using:?}");
    let sample = Source::parse("src/gate/domain/x.rs", "use std::{fs, net};\nfn f() { net::lookup(); }\nfn g(s: TcpStream) {}\n// TcpListener\n");
    println!("実際: 検査用の文字列で見つかった行={:?}", network_uses(&sample));
    assert_eq!(network_uses(&sample), [1, 2, 3]);
}

// ---- REQ-0024-11-ONEWAY

/// 左にあるものだけに依存してよい並び。
const ORDER: [&str; 8] = ["foundation", "specification", "observation", "attestation", "verdict", "confirmation", "showcase", "gate"];
/// foundation だけに依存してよいコンテキスト。
const PROCEDURE: &str = "procedure";

fn contexts() -> impl Iterator<Item = &'static str> {
    ORDER.into_iter().chain([PROCEDURE])
}

fn may_use(from: &str, to: &str) -> bool {
    let place = |c: &str| ORDER.iter().position(|x| *x == c);
    from == to
        || match (place(from), place(to)) {
            (Some(f), Some(t)) => t < f,
            (None, Some(t)) => t == 0,
            (_, None) => false,
        }
}

/// 並びに反する参照（「ファイル:行 → コンテキスト」）。
fn wrong_dependencies(s: &Source) -> Vec<String> {
    let Some(from) = contexts().find(|c| s.path.starts_with(&format!("src/{c}/"))) else { return vec![] };
    let mut out = vec![];
    for r in s.references() {
        if let Some(to) = contexts().find(|c| r.is_in(&format!("crate::{c}")))
            && !may_use(from, to)
        {
            out.push(format!("{}:{} → {to}", s.path, r.line));
        }
    }
    out
}

#[test]
fn ac_0024_30_order() {
    let sources = rust_files(repo_root(), "src");
    let wrong: Vec<String> = sources.iter().flat_map(wrong_dependencies).collect();
    println!("実際: 調べたファイルの数={} 並びに反する参照={wrong:?}", sources.len());
    assert!(!sources.is_empty() && wrong.is_empty(), "{wrong:#?}");

    // 検査用の逆向きの参照が見つかる
    let found = |path: &str, text: &str| wrong_dependencies(&Source::parse(path, text));
    let reversed = found("src/verdict/domain/x.rs", "use crate::confirmation::domain::Signoff;\nuse crate::foundation::domain::json;\n");
    println!("実際: 検査用の文字列の違反={reversed:?}");
    assert_eq!(reversed, ["src/verdict/domain/x.rs:1 → confirmation"]);
    assert_eq!(found("src/foundation/domain/x.rs", "use crate::{foundation::domain, gate::domain};").len(), 1);
    assert_eq!(found("src/procedure/domain/x.rs", "fn f() { crate::specification::domain::load() }").len(), 1);
    assert_eq!(found("src/observation/domain/x.rs", "fn f() { super::super::super::verdict::domain::run() }").len(), 1);
    assert_eq!(found("src/foundation/domain/x.rs", "use crate::procedure::domain::X;").len(), 1);
    assert!(found("src/gate/domain/x.rs", "use crate::showcase::domain::X; // crate::procedure\n").is_empty());
}

/// このリポジトリの検査範囲のコードを観測して判定する。
#[test]
fn ac_0024_31_boundaries_of_this_repository() {
    let input = input_on_disk(repo_root());
    assert!(input.observed.facts.iter().any(|f| f.predicate() == "depends_on" && f.source().as_str().starts_with("src/")));
    let report = judged(&input);
    for law in ["CONTEXT-BOUNDARY", "LAYER-DIRECTION"] {
        assert!(input.spec.selected_laws().contains(law), "{law}");
        assert_eq!(messages(&report, law), Vec::<&str>::new(), "{law}");
    }
}

/// モジュールの宣言（中かっこの中の宣言を含む）と属性だけでできているか。
fn only_module_declarations(s: &Source) -> bool {
    let words: Vec<&str> = s.tokens.iter().map(|t| t.text.as_str()).collect();
    let mut rest = &words[..];
    let mut open = 0;
    while !rest.is_empty() {
        rest = match rest {
            ["#", ..] => {
                let end = rest.iter().position(|t| *t == "]").unwrap_or(rest.len() - 1);
                &rest[end + 1..]
            }
            ["pub", "mod", _, ";", r @ ..] | ["mod", _, ";", r @ ..] => r,
            ["pub", "mod", _, "{", r @ ..] | ["mod", _, "{", r @ ..] => {
                open += 1;
                r
            }
            ["}", r @ ..] if open > 0 => {
                open -= 1;
                r
            }
            _ => return false,
        };
    }
    true
}

#[test]
fn ac_0024_32_reexport() {
    let lib = |text: &str| only_module_declarations(&Source::parse("src/lib.rs", text));
    let declarations = lib(&repo_file("src/lib.rs"));
    println!("実際: src/lib.rs がモジュールの宣言だけか={declarations}");
    assert!(declarations);
    assert!(!lib("pub mod a;\npub use a::B;\n") && !lib("mod a { fn f() {} }"));

    let sources = rust_files(repo_root(), "src");
    let places = |lines: &dyn Fn(&Source) -> Vec<usize>, allowed: &dyn Fn(&str) -> bool| -> Vec<String> {
        sources.iter().filter(|s| !allowed(&s.path)).flat_map(|s| lines(s).into_iter().map(|l| format!("{}:{l}", s.path)).collect::<Vec<_>>()).collect()
    };
    let reexports = places(&Source::reexports, &|_| false);
    let macros = places(&|s| s.lines_of(&["macro_export"]), &|p| p.starts_with("src/foundation/"));
    let entry_uses = |s: &Source| -> Vec<usize> { s.references().iter().filter(|r| r.is_in("crate::entry")).map(|r| r.line).collect() };
    let entry = places(&entry_uses, &|p| p.starts_with("src/entry/") || p == "src/main.rs");
    println!("実際: pub use={reexports:?} foundation の外の macro_export={macros:?} entry の参照={entry:?}");
    assert!(reexports.is_empty() && macros.is_empty() && entry.is_empty());

    let sample = Source::parse("src/gate/domain/x.rs", "pub use a::B;\npub(crate) use a::C;\nuse crate::entry::start;\npub fn f() {}\n");
    assert_eq!((sample.reexports(), entry_uses(&sample)), (vec![1, 2], vec![3]));
}

#[test]
fn ac_0024_33_covered() {
    let field = yaml_node::parse(&repo_file("spec/field.yaml")).unwrap().unwrap();
    let mapped = field.get("code").and_then(|c| c.get("contexts")).expect("code.contexts がありません");
    let patterns: Vec<&str> = mapped.content.iter().filter_map(|c| c.get("match")).map(|m| m.value.as_str()).collect();
    let without_context = |f: &str| !patterns.iter().any(|p| match_path(p, f));
    let expected = |f: &str| f == "src/lib.rs" || f == "src/main.rs" || f.starts_with("src/entry/");

    let all = files::walk(repo_root(), &|d| d != "src" && !d.starts_with("src/"));
    let all: Vec<String> = all.into_iter().filter(|f| f.starts_with("src/") && f.ends_with(".rs")).collect();
    let unmapped: Vec<&String> = all.iter().filter(|f| without_context(f)).collect();
    println!("実際: 対応の無いファイル={unmapped:?}");
    assert!(!all.is_empty() && unmapped.iter().all(|f| expected(f)), "{unmapped:?}");

    let direct: Vec<&String> = all.iter().filter(|f| contexts().any(|c| match_path(&format!("src/{c}/*.rs"), f))).collect();
    println!("実際: コンテキストの直下のファイル={direct:?}");
    assert!(direct.is_empty());
    assert!(without_context("src/gate/x.rs") && without_context("src/util.rs") && !without_context("src/gate/domain/a/b.rs"));
}

// ---- REQ-0024-12-CRATES

const CRATES: [&str; 10] =
    ["yaml-rust2", "regex", "encoding_rs", "sha2", "quick-xml", "sha1_smol", "sevenz-rust2", "chrono", "rusty_mp3", "libc"];

/// Cargo.toml の、ビルドに使うクレートの名前（dev-dependencies は除く）。package で別名を付けたものは、元の名前。
fn crate_names(toml: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut table = String::new();
    for line in toml.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(name) = line.strip_prefix('[') {
            table = name.trim_matches(['[', ']']).to_string();
        }
        let (kind, own_table) = match table.split_once("dependencies") {
            Some((kind, "")) => (kind, None),
            Some((kind, rest)) => (kind, rest.strip_prefix('.')),
            None => continue,
        };
        let counted = kind.is_empty() || kind == "build-" || (kind.starts_with("target.") && !kind.ends_with("dev-"));
        let entry = line.split_once('=').filter(|_| !line.starts_with('['));
        let renamed = line.split_once("package").and_then(|(_, r)| r.trim_start().strip_prefix('=')).and_then(|r| r.split('"').nth(1));
        let name = match (own_table, entry) {
            _ if !counted => continue,
            (_, Some(_)) if renamed.is_some() => renamed,
            (Some(name), None) => Some(name),
            (None, Some((name, _))) => Some(name.trim()),
            _ => None,
        };
        out.extend(name.map(|n| n.trim_matches('"').to_string()));
    }
    out
}

#[test]
fn ac_0024_34_list() {
    let toml = repo_file("Cargo.toml");
    let others: Vec<String> = crate_names(&toml).into_iter().filter(|c| !CRATES.contains(&c.as_str())).collect();
    println!("実際: 一覧の外のクレート={others:?}");
    assert!(others.is_empty());
    let name_in = |table: &str| {
        let body = toml.split(&format!("{table}\n")).nth(1).unwrap_or_else(|| panic!("{table} がありません"));
        body.lines().take_while(|l| !l.starts_with('[')).find_map(|l| l.strip_prefix("name = ")).map(|n| n.trim_matches('"').to_string())
    };
    let names = (name_in("[package]"), name_in("[[bin]]"));
    println!("実際: パッケージと実行ファイルの名前={names:?}");
    assert_eq!(names, (Some("sdh".into()), Some("sdh".into())));

    let sample = "[dependencies]\na = \"1\"\nb = { package = \"real\", version = \"1\" }\n[target.'cfg(unix)'.dependencies]\nc = \"1\"\n[build-dependencies]\nd = \"1\"\n[dependencies.e]\nversion = \"1\"\n[dev-dependencies]\nf = \"1\"\n[profile.release]\nlto = true\n";
    println!("実際: 検査用の文字列のクレート={:?}", crate_names(sample));
    assert!(["a", "real", "c", "d", "e"].iter().all(|c| crate_names(sample).contains(*c)));
    assert!(!crate_names(sample).contains("f") && !crate_names(sample).contains("lto"));
}

// ---- REQ-0024-13-COLLECTOR

/// 判定を実行する関数の名前。src/verdict/application/ に `pub fn judge` として 1 つだけ置く。
const JUDGE: &str = "judge";

fn uses_judge(s: &Source) -> bool {
    s.references().iter().any(|r| r.is_in("crate::verdict::application") && r.path.ends_with(&format!("::{JUDGE}")))
}

#[test]
fn ac_0024_35_caller() {
    let sample = |text: &str| uses_judge(&Source::parse("src/gate/application/x.rs", text));
    assert!(sample("use crate::verdict::application::run::judge;") && sample("use crate::verdict::application::run;\nfn f() { run::judge(1); }"));
    assert!(!sample("fn judge() {}\nfn f() { judge(); }"));

    let sources = product_files(repo_root(), "src");
    let defined: Vec<&str> =
        sources.iter().filter(|s| s.path.starts_with("src/verdict/application/") && !s.lines_of(&["pub", "fn", JUDGE]).is_empty()).map(|s| s.path.as_str()).collect();
    let callers: Vec<&str> = sources.iter().filter(|s| uses_judge(s)).map(|s| s.path.as_str()).collect();
    println!("実際: 判定を実行する関数のあるファイル={defined:?} 呼ぶファイル={callers:?}");
    assert_eq!(defined.len(), 1, "src/verdict/application/ に pub fn {JUDGE} が 1 つ要ります");
    assert!(callers.len() == 1 && callers[0].starts_with("src/confirmation/application/"), "{callers:?}");
}

/// 判定の型（審査・承認の種類 SignoffKind は除く）と、判定を実行する層を使う行。
fn verdict_uses(s: &Source) -> Vec<usize> {
    let is_judging = |path: &Reference| path.is_in("crate::verdict::application") || path.is_in("crate::verdict::domain");
    s.references().iter().filter(|r| is_judging(r) && !r.is_in("crate::verdict::domain::confirmed::SignoffKind")).map(|r| r.line).collect()
}

/// 入口は、判定を confirmation に頼み、自分では判定の値を扱わない。
#[test]
fn ac_0024_35_entry_does_not_use_verdict() {
    let sources = product_files(repo_root(), "src/entry");
    let found: Vec<String> = sources.iter().flat_map(|s| verdict_uses(s).into_iter().map(|l| format!("{}:{l}", s.path)).collect::<Vec<_>>()).collect();
    println!("実際: 調べたファイル={} 件 判定を直接使う所={found:?}", sources.len());
    assert!(!sources.is_empty() && found.is_empty(), "{found:#?}");

    let sample = "use crate::verdict::domain::confirmed::SignoffKind;\nuse crate::verdict::domain::{finding::Finding};\nfn f() { crate::verdict::application::judge::judge(1); }\nuse crate::verdict::presentation::impact;\n";
    let lines = verdict_uses(&Source::parse("src/entry/x.rs", sample));
    println!("実際: 検査用の文字列で見つかった行={lines:?}");
    assert_eq!(lines, [2, 3]);
}

// ---- REQ-0024-14-PURE

/// ファイル・環境変数・時刻・ネットワーク・プロセスを使う行。
fn impure_lines(s: &Source) -> Vec<usize> {
    let modules = ["std::fs", "std::process", "std::env", "std::net"];
    let clocks = ["SystemTime::now", "Instant::now", "Utc::now", "Local::now"];
    let methods = ["exists", "is_file", "is_dir", "read_dir", "metadata", "canonicalize"];
    let used = s.references().into_iter().filter(|r| modules.iter().any(|m| r.is_in(m)) || clocks.iter().any(|c| r.path == *c || r.path.ends_with(&format!("::{c}"))));
    let mut lines: BTreeSet<usize> = used.map(|r| r.line).collect();
    lines.extend(s.method_calls().iter().filter(|(name, _)| methods.contains(name)).map(|(_, line)| *line));
    lines.into_iter().collect()
}

#[test]
fn ac_0024_37_no_read() {
    let mut found = vec![];
    for dir in ["src/verdict/domain", "src/verdict/application"] {
        for s in product_files(repo_root(), dir) {
            found.extend(impure_lines(&s).iter().map(|l| format!("{}:{l}", s.path)));
        }
    }
    println!("実際: 判定の中で使っている所={found:?}");
    assert!(found.is_empty(), "{found:#?}");

    let sample = |text: &str| impure_lines(&Source::parse("src/verdict/domain/x.rs", text).without_tests());
    let lines = sample("fn f() { std::fs::read(\"a\"); }\nuse std::{env, fs};\nfn g() { SystemTime::now(); }\n");
    println!("実際: 検査用の文字列で見つかった行={lines:?}");
    assert_eq!(lines, [1, 2, 3]);
    assert_eq!(sample("fn f(p: &Path) { p.exists(); }\nuse chrono::Utc as Clock;\nfn g() { Clock::now(); }\n#[cfg(test)]\nmod tests { use std::fs; }\n"), [1, 3]);
}

// ---- 仕様のコマンド（story・new・external list）と読み込みで確かめられる部分。実行ファイルで確かめる部分は feat_0024_command.rs にある

/// AC-0024-09 の形の検査の部分：適合テストの案件の YAML を BOM と CRLF にしても、形の誤りは変わらない。
#[test]
fn ac_0024_09_problems_do_not_depend_on_bom_and_newlines() {
    for case in ["01-example-valid", "02-schema", "03-ids", "05-references"] {
        let w = Workspace::from_case(case);
        let problems = |w: &Workspace| lines(&load(w.path()).unwrap().all_problems("0.9.19"));
        let before = problems(&w);
        for f in w.files().iter().filter(|f| f.starts_with("spec/") && f.ends_with(".yaml")) {
            let text = w.read(f).replace("\r\n", "\n");
            w.write(f, format!("\u{feff}{}", text.replace('\n', "\r\n")));
        }
        let after = problems(&w);
        println!("実際: {case} の形の誤り={after:?}");
        assert_eq!(after, before, "{case}");
    }
}

/// ストーリーが 2 つある案件。
fn with_stories() -> Workspace {
    let story = |id: &str| format!("format: sdh/story@1\nid: {id}\nas: a\nwant: w\nso_that: s\n");
    SpecProject::new().with("spec/stories/STORY-0001.yaml", &story("STORY-0001")).with("spec/stories/STORY-0002.yaml", &story("STORY-0002")).on_disk()
}

/// AC-0024-11 の sdh story の部分。
#[test]
fn ac_0024_11_options_before_and_after_positional() {
    let w = with_stories();
    let root = w.path().to_str().unwrap();
    let first = raw_command("story", &["tree", "STORY-0001", "--root", root]);
    assert_eq!(first.code, 0);
    assert!(first.stdout.starts_with("ストーリー STORY-0001") && !first.stdout.contains("STORY-0002"));
    assert_eq!(raw_command("story", &["tree", "--root", root, "STORY-0001"]), first);
    let after = raw_command("story", &["tree", "--root", root, "--", "-x"]);
    assert_eq!((after.code, after.stderr.as_str()), (1, "ストーリー -x はありません\n"));
}

/// AC-0024-12 の sdh story の部分。
#[test]
fn ac_0024_12_wrong_value_of_story_depth() {
    let output = command(&with_stories(), &["story", "--depth", "x"]);
    assert_eq!((output.code, output.stdout.as_str()), (2, ""));
    let head: Vec<&str> = output.stderr.lines().take(2).collect();
    assert_eq!(head, ["invalid value \"x\" for flag -depth: parse error", "Usage of story list:"]);
}

/// AC-0024-16 の story・external list・new feature の部分。
#[test]
fn ac_0024_16_commands_without_a_spec_folder() {
    let w = Workspace::empty();
    for args in [&["story"][..], &["external", "list"], &["new", "feature"]] {
        let output = command(&w, args);
        assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (2, "", "spec/ がありません。--root でリポジトリの根を指定してください\n"));
    }
    assert!(w.files().is_empty());
}

/// AC-0024-38 の sdh story の部分。
#[test]
fn ac_0024_38_default_of_story_depth() {
    let output = raw_command("story", &["-h"]);
    let help: Vec<&str> = output.stderr.lines().collect();
    let at = help.iter().position(|line| *line == "  -depth int").expect("-depth の行");
    assert_eq!((output.code, help[0]), (2, "Usage of story list:"));
    assert!(help[at + 1].starts_with("    \t") && !help[at + 1].contains("(default"));
}
