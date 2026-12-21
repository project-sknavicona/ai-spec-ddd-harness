//! sdh external：外部のシステムの約束の写しを一覧にする。
//! sdh は写しを取得しない（ネットワークに出ない）。CI がこの一覧の取得元（source）を読んで写しを取り直し、
//! 差分があれば PR を作る。PR の中で sdh check の EXTERNAL-SNAPSHOT が、相手の変更を指摘する。

use super::flags::Flags;
use super::{EXIT_OK, EXIT_USAGE, Io, report_err, root_of};
use crate::gojson::{self, Value};
use crate::spec::{self, Spec, external_snapshot_path_ok};

/// 写しの状態。
const OK: &str = "ok";
const CHANGED: &str = "changed";
const MISSING: &str = "missing";
/// 置き場所が spec/external/ の下でない（SPEC-SCHEMA）。読まない
const INVALID: &str = "invalid";

pub(super) struct Row {
    pub context: String,
    pub provider: String,
    pub version: String,
    pub snapshot: String,
    pub source: String,
    pub digest: String,
    pub actual: String,
    pub status: &'static str,
}

pub(super) fn rows(s: &Spec) -> Vec<Row> {
    let Some(cm) = &s.context_map else { return vec![] };
    let mut out = vec![];
    for c in &cm.value.contexts {
        let Some(e) = &c.external else { continue };
        let actual = s.snapshots.get(&e.snapshot).cloned().flatten();
        let status = if !external_snapshot_path_ok(&e.snapshot) {
            INVALID
        } else {
            match &actual {
                None => MISSING,
                Some(a) if *a == e.digest => OK,
                Some(_) => CHANGED,
            }
        };
        out.push(Row {
            context: c.name.clone(),
            provider: e.provider.clone(),
            version: e.version.clone(),
            snapshot: e.snapshot.clone(),
            source: e.source.clone(),
            digest: e.digest.clone(),
            actual: actual.unwrap_or_default(),
            status,
        });
    }
    out
}

pub(super) fn cmd_external(args: &[String], io: &mut Io) -> i32 {
    let usage = "使い方: sdh external list [--format text|json]";
    if args.first().map(String::as_str) != Some("list") {
        let _ = writeln!(io.stderr, "{usage}");
        return EXIT_USAGE;
    }
    let mut fs = Flags::new("external list");
    fs.string("root", ".", "リポジトリの根").string("format", "text", "出力の形（text / json）");
    if !fs.parse(&args[1..], io.stderr) {
        return EXIT_USAGE;
    }
    if !fs.args().is_empty() {
        let _ = writeln!(io.stderr, "{usage}");
        return EXIT_USAGE;
    }
    let s = match spec::load(&root_of(&fs)) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let rs = rows(&s);
    if fs.str("format") == "json" {
        let arr = Value::Arr(
            rs.iter()
                .map(|r| {
                    Value::Obj(vec![
                        ("context".into(), Value::str(&r.context)),
                        ("provider".into(), Value::str(&r.provider)),
                        ("version".into(), Value::str(&r.version)),
                        ("snapshot".into(), Value::str(&r.snapshot)),
                        ("source".into(), Value::str(&r.source)),
                        ("digest".into(), Value::str(&r.digest)),
                        ("actual".into(), Value::str(&r.actual)),
                        ("status".into(), Value::str(r.status)),
                    ])
                })
                .collect(),
        );
        let _ = io.stdout.write_all(gojson::encode_indent(&Value::Obj(vec![("externals".into(), arr)])).as_bytes());
        return EXIT_OK;
    }
    if rs.is_empty() {
        let _ = writeln!(io.stdout, "外部のシステムはありません（context-map.yaml に external を書いたコンテキストが無い）");
        return EXIT_OK;
    }
    for r in &rs {
        let _ = writeln!(io.stdout, "{}（{}、版 {}）：{}", r.context, r.provider, r.version, status_text(r.status));
        let _ = writeln!(io.stdout, "  写し：{}", r.snapshot);
        let _ = writeln!(io.stdout, "  取得元：{}", if r.source.is_empty() { "（書いていない。写しは人が取り直す）" } else { &r.source });
        if r.status == CHANGED {
            let _ = writeln!(io.stdout, "  仕様の指紋：{}", r.digest);
            let _ = writeln!(io.stdout, "  写しの指紋：{}", r.actual);
        }
    }
    EXIT_OK
}

fn status_text(st: &str) -> &'static str {
    match st {
        OK => "写しは仕様の前提どおり",
        CHANGED => "写しが仕様の前提と違う（相手の変更を確かめる。sdh check の EXTERNAL-SNAPSHOT）",
        MISSING => "写しが無い",
        _ => "写しの置き場所が spec/external/ の下でない",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> (i32, String) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/testdata/cases/23-external/input");
        let mut a: Vec<String> = args.iter().map(|x| x.to_string()).collect();
        a.extend(["--root".to_string(), root.display().to_string()]);
        let (mut out, mut err) = (vec![], vec![]);
        let mut stdin: &[u8] = b"";
        let code = {
            let mut io = Io { stdout: &mut out, stderr: &mut err, stdin: &mut stdin, check_human: &|| Ok(()) };
            cmd_external(&a, &mut io)
        };
        (code, String::from_utf8(out).unwrap())
    }

    #[test]
    fn lists_status_of_each_snapshot() {
        let (code, out) = run(&["list", "--format", "json"]);
        assert_eq!(code, EXIT_OK);
        let v = gojson::parse(&out).unwrap();
        let st: Vec<(String, String, String)> = v
            .get("externals")
            .and_then(|x| x.as_arr())
            .unwrap()
            .iter()
            .map(|r| {
                let g = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap().to_string();
                (g("context"), g("status"), g("source"))
            })
            .collect();
        assert_eq!(
            st,
            vec![
                ("payment-gateway".into(), "changed".into(), "https://example.com/payment-gateway/openapi.yaml".into()),
                ("mailer".into(), "ok".into(), String::new()),
                ("points".into(), "missing".into(), String::new()),
                ("legacy".into(), "invalid".into(), String::new()),
            ]
        );
    }

    #[test]
    fn text_shows_both_digests_when_changed() {
        let (code, out) = run(&["list"]);
        assert_eq!(code, EXIT_OK);
        assert!(out.contains("payment-gateway（決済代行 A 社、版 2.3）：写しが仕様の前提と違う"), "{out}");
        assert!(out.contains("写しの指紋：sha256:eb387b93"), "{out}");
        assert!(out.contains("取得元：（書いていない。写しは人が取り直す）"), "{out}");
    }

    fn publish(args: &[&str]) -> (i32, String) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/testdata/cases/01-example-valid/input");
        let mut a: Vec<String> = args.iter().map(|x| x.to_string()).collect();
        a.extend(["--root".to_string(), root.display().to_string()]);
        let (mut out, mut err) = (vec![], vec![]);
        let mut stdin: &[u8] = b"";
        let code = {
            let mut io = Io { stdout: &mut out, stderr: &mut err, stdin: &mut stdin, check_human: &|| Ok(()) };
            cmd_publish(&a, &mut io)
        };
        (code, String::from_utf8(out).unwrap())
    }

    #[test]
    fn publish_writes_published_events_and_checks_the_file() {
        let (code, out) = publish(&[]);
        assert_eq!(code, EXIT_OK);
        assert!(out.contains("\"format\": \"sdh/published@1\""), "{out}");
        assert!(out.contains("\"name\": \"OrderConfirmed\""), "{out}");
        // 25-external-published の写しは、この例から書き出したもの
        let same = "../../25-external-published/input/spec/external/shop/published.json";
        assert_eq!(publish(&["--out", same, "--check"]).0, EXIT_OK);
        let other = "../../23-external/input/spec/external/payment-gateway/openapi.yaml";
        assert_eq!(publish(&["--out", other, "--check"]).0, super::super::EXIT_FAIL);
        assert_eq!(publish(&["--check"]).0, EXIT_USAGE);
    }

    #[test]
    fn usage_without_list() {
        assert_eq!(run(&[]).0, EXIT_USAGE);
    }
}

/// sdh publish：公開するイベントを、ほかの案件が外部の約束の写しとして取り込める形で書き出す。
/// --check は書き出さず、ファイルが今の仕様と同じかを確かめる（提供する側の CI で、書き出し忘れを止める）。
pub(super) fn cmd_publish(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("publish");
    fs.string("root", ".", "リポジトリの根")
        .string("out", "", "書き出すファイル（リポジトリの根からのパス）。省けば標準出力")
        .bool("check", "書き出さず、--out のファイルが今の仕様と同じかを確かめる（違えば終了コード 1）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let out = fs.str("out");
    if !fs.args().is_empty() || (fs.flag("check") && out.is_empty()) {
        let _ = writeln!(io.stderr, "使い方: sdh publish [--out <ファイル>] [--check]（--check には --out が要ります）");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let text = crate::published::render(&s);
    if out.is_empty() {
        let _ = io.stdout.write_all(text.as_bytes());
        return EXIT_OK;
    }
    let path = crate::util::join(&root, &out);
    if fs.flag("check") {
        let cur = std::fs::read(&path).ok();
        if cur.as_deref() == Some(text.as_bytes()) {
            let _ = writeln!(io.stdout, "{out} は今の仕様の公開の契約と同じです");
            return EXIT_OK;
        }
        let _ = writeln!(io.stdout, "{out} が今の仕様の公開の契約と違います。sdh publish --out {out} で書き出し直してください");
        return super::EXIT_FAIL;
    }
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = std::fs::write(&path, text.as_bytes()) {
        let _ = writeln!(io.stderr, "{out} に書けません：{e}");
        return EXIT_USAGE;
    }
    let _ = writeln!(io.stdout, "{out} に公開の契約を書き出しました（{} 件のイベント）", crate::published::events(&s).len());
    EXIT_OK
}
