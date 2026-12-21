//! ホスティング（GitHub・GitHub Actions）に固有の処理を 1 か所にまとめる（04 の「CI とホスティング」）。
//! ほかのホスティングへ移すときは、これに相当するモジュールを足す。sdh コマンドの判定は、ここに書かない。
//! ネットワークには出ない。GitHub Actions が渡す環境変数とイベントのファイルだけを読む。

use std::io::Write;

use crate::gojson::{self, Value};

/// GitHub Actions の中で動いているか。
pub fn detected() -> bool {
    std::env::var("GITHUB_ACTIONS").is_ok_and(|v| v == "true")
}

/// Go の json の項目の引き方（大文字と小文字を区別しない一致も受け付け、後に書いたものが勝つ）。
fn get<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    match v {
        Value::Obj(kv) => kv.iter().rev().find(|(k, _)| k == name || k.eq_ignore_ascii_case(name)).map(|(_, v)| v),
        _ => None,
    }
}

fn get_str(v: &Value, name: &str) -> Result<String, String> {
    match get(v, name) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(_) => Err(format!("{name} が文字列ではありません")),
    }
}

/// このイベントで確かめるコミットの範囲（基点と先端）を返す。
/// push は before..after、pull_request は base..head。基点が無い（新しい枝の最初の push）ときは base を空で返す。
pub fn range() -> Result<(String, String), String> {
    let path = std::env::var("GITHUB_EVENT_PATH").unwrap_or_default();
    if path.is_empty() {
        return Err("GITHUB_EVENT_PATH がありません".into());
    }
    range_file(std::path::Path::new(&path))
}

/// イベントのファイルから範囲を読む（range の中身）。
pub fn range_file(path: &std::path::Path) -> Result<(String, String), String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    let bad = |e: String| format!("イベントのファイルを読めません: {e}");
    let ev = gojson::parse(&String::from_utf8_lossy(&b)).map_err(bad)?;
    if !matches!(ev, Value::Obj(_) | Value::Null) {
        return Err(bad("オブジェクトではありません".into()));
    }
    match get(&ev, "pull_request") {
        None | Some(Value::Null) => {}
        Some(pr @ Value::Obj(_)) => {
            let sha = |k: &str| -> Result<String, String> {
                match get(pr, k) {
                    None | Some(Value::Null) => Ok(String::new()),
                    Some(x @ Value::Obj(_)) => get_str(x, "sha").map_err(bad),
                    Some(_) => Err(bad(format!("{k} がオブジェクトではありません"))),
                }
            };
            return Ok((sha("base")?, sha("head")?));
        }
        Some(_) => return Err(bad("pull_request がオブジェクトではありません".into())),
    }
    let before = get_str(&ev, "before").map_err(bad)?;
    let after = get_str(&ev, "after").map_err(bad)?;
    if before.trim_matches('0').is_empty() {
        return Ok((String::new(), after));
    }
    Ok((before, after))
}

/// GitHub Actions の注記（画面のファイルの行に出るエラー）を出す。
pub fn annotate(w: &mut dyn Write, level: &str, file: &str, line: usize, msg: &str) {
    let msg = msg.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A");
    let _ = if file.is_empty() {
        writeln!(w, "::{level}::{msg}")
    } else if line > 0 {
        writeln!(w, "::{level} file={file},line={line}::{msg}")
    } else {
        writeln!(w, "::{level} file={file}::{msg}")
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotate_like_go() {
        let mut b = vec![];
        annotate(&mut b, "error", "spec/a.yaml", 0, "a%b\nc");
        annotate(&mut b, "error", "", 0, "x");
        annotate(&mut b, "warning", "f", 3, "y");
        assert_eq!(String::from_utf8(b).unwrap(), "::error file=spec/a.yaml::a%25b%0Ac\n::error::x\n::warning file=f,line=3::y\n");
    }

    #[test]
    fn event_range() {
        let p = std::env::temp_dir().join(format!("sdh-ev-{}.json", std::process::id()));
        let r = |s: &str| {
            std::fs::write(&p, s).unwrap();
            range_file(&p)
        };
        assert_eq!(r(r#"{"before":"a1","after":"b2"}"#).unwrap(), ("a1".into(), "b2".into()));
        assert_eq!(r(r#"{"before":"0000","after":"b2"}"#).unwrap(), ("".into(), "b2".into()));
        assert_eq!(r(r#"{"before":"x","pull_request":{"base":{"sha":"B"},"head":{"sha":"H"}}}"#).unwrap(), ("B".into(), "H".into()));
        assert!(r("{").unwrap_err().starts_with("イベントのファイルを読めません: "));
        let _ = std::fs::remove_file(&p);
    }
}

/// 外部の写しを取り直すワークフロー（.github/workflows/ の中で `sdh external list` を呼ぶもの）のパス。無ければ None。
/// templates/github/sdh-external.yml を写したかを、EXTERNAL-REFRESH が確かめるため。
pub fn refresh_workflow(root: &std::path::Path) -> Option<String> {
    let dir = root.join(".github/workflows");
    let mut names: Vec<String> = std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names.into_iter().filter(|n| n.ends_with(".yml") || n.ends_with(".yaml")).find_map(|n| {
        let text = std::fs::read_to_string(dir.join(&n)).ok()?;
        text.lines().any(|l| !l.trim_start().starts_with('#') && l.contains("sdh external list")).then(|| format!(".github/workflows/{n}"))
    })
}
