//! Go の標準ライブラリに合わせた小さな道具（文字列の引用・パス・glob）。

use std::path::{Path, PathBuf};

/// Go の %q（strconv.Quote）。表示できる文字はそのまま、それ以外は逃がす。
pub fn q(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\u{b}' => out.push_str("\\v"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Go の path.Base（/ 区切り）。
pub fn base(p: &str) -> &str {
    if p.is_empty() {
        return ".";
    }
    let t = p.trim_end_matches('/');
    if t.is_empty() {
        return "/";
    }
    match t.rfind('/') {
        Some(i) => &t[i + 1..],
        None => t,
    }
}

/// Go の path.Dir（/ 区切り。整えはしない簡易版）。
pub fn dir(p: &str) -> String {
    match p.rfind('/') {
        Some(0) => "/".into(),
        Some(i) => p[..i].to_string(),
        None => ".".into(),
    }
}

/// Go の path.Ext。
pub fn ext(p: &str) -> &str {
    let b = base(p);
    match b.rfind('.') {
        Some(i) => &b[i..],
        None => "",
    }
}

/// Go の filepath.Match（* ? [..] と \ の逃がし。* は / を越えない）。形が壊れていれば false。
pub fn match_glob(pattern: &str, name: &str) -> bool {
    fn m(p: &[char], n: &[char]) -> Option<bool> {
        if p.is_empty() {
            return Some(n.is_empty());
        }
        match p[0] {
            '*' => {
                // 続く * はまとめる
                let rest = &p[1..];
                for i in 0..=n.len() {
                    if i > 0 && n[i - 1] == '/' {
                        break;
                    }
                    if m(rest, &n[i..])? {
                        return Some(true);
                    }
                }
                Some(false)
            }
            '?' => {
                if n.is_empty() || n[0] == '/' {
                    return Some(false);
                }
                m(&p[1..], &n[1..])
            }
            '[' => {
                if n.is_empty() || n[0] == '/' {
                    // 形の検査のため、閉じ括弧を探す
                    p.iter().position(|&c| c == ']')?;
                    return Some(false);
                }
                let mut i = 1;
                let neg = p.get(1) == Some(&'^');
                if neg {
                    i += 1;
                }
                let c = n[0];
                let mut hit = false;
                let mut first = true;
                loop {
                    let ch = *p.get(i)?;
                    if ch == ']' && !first {
                        i += 1;
                        break;
                    }
                    first = false;
                    let mut lo = ch;
                    if lo == '\\' {
                        i += 1;
                        lo = *p.get(i)?;
                    }
                    i += 1;
                    let mut hi = lo;
                    if p.get(i) == Some(&'-') && p.get(i + 1).is_some_and(|&x| x != ']') {
                        hi = p[i + 1];
                        if hi == '\\' {
                            hi = *p.get(i + 2)?;
                            i += 1;
                        }
                        i += 2;
                    }
                    if lo <= c && c <= hi {
                        hit = true;
                    }
                }
                if hit == neg {
                    return Some(false);
                }
                m(&p[i..], &n[1..])
            }
            '\\' => {
                let c = *p.get(1)?;
                if n.first() != Some(&c) {
                    return Some(false);
                }
                m(&p[2..], &n[1..])
            }
            c => {
                if n.first() != Some(&c) {
                    return Some(false);
                }
                m(&p[1..], &n[1..])
            }
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    m(&p, &n).unwrap_or(false)
}

/// Go の filepath.Glob（root からの / 区切りのパターン）。戻り値は root からの相対パス（/ 区切り）を並べたもの。
pub fn glob(root: &Path, pattern: &str) -> Vec<String> {
    let parts: Vec<&str> = pattern.split('/').collect();
    let mut cur: Vec<String> = vec![String::new()];
    for (i, part) in parts.iter().enumerate() {
        let last = i == parts.len() - 1;
        let mut next = vec![];
        for c in &cur {
            let dirp = if c.is_empty() { root.to_path_buf() } else { root.join(c) };
            let has_meta = part.contains(['*', '?', '[', '\\']);
            if !has_meta {
                let rel = if c.is_empty() { part.to_string() } else { format!("{c}/{part}") };
                let p = root.join(&rel);
                if (last && p.exists()) || (!last && p.is_dir()) {
                    next.push(rel);
                }
                continue;
            }
            let Ok(rd) = std::fs::read_dir(&dirp) else { continue };
            let mut names: Vec<String> = rd.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_string().ok()).collect();
            names.sort();
            for name in names {
                if !match_glob(part, &name) {
                    continue;
                }
                let rel = if c.is_empty() { name.clone() } else { format!("{c}/{name}") };
                if !last && !root.join(&rel).is_dir() {
                    continue;
                }
                next.push(rel);
            }
        }
        cur = next;
    }
    cur.sort();
    cur
}

/// root からの相対パス（/ 区切り）。root の外なら None。
pub fn rel_slash(root: &Path, p: &Path) -> Option<String> {
    let r = p.strip_prefix(root).ok()?;
    let s: Vec<String> = r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    Some(s.join("/"))
}

/// / 区切りの相対パスを root に付ける。
pub fn join(root: &Path, rel: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    for part in rel.split('/') {
        if !part.is_empty() {
            p.push(part);
        }
    }
    p
}

/// 16 進。
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// sha256 の 16 進。
pub fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(b))
}

/// root の下のファイルを、ディレクトリを含めずに辿る（名前の順）。f が false を返したディレクトリには入らない。
pub fn walk_files(root: &Path, skip_dir: &dyn Fn(&str) -> bool, out: &mut Vec<String>) {
    fn rec(root: &Path, rel: &str, skip_dir: &dyn Fn(&str) -> bool, out: &mut Vec<String>) {
        let d = if rel.is_empty() { root.to_path_buf() } else { join(root, rel) };
        let Ok(rd) = std::fs::read_dir(&d) else { return };
        let mut ents: Vec<(String, bool)> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let is_dir = e.file_type().ok()?.is_dir();
                Some((name, is_dir))
            })
            .collect();
        ents.sort();
        for (name, is_dir) in ents {
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            if is_dir {
                if !skip_dir(&r) {
                    rec(root, &r, skip_dir, out);
                }
            } else {
                out.push(r);
            }
        }
    }
    rec(root, "", skip_dir, out);
}

/// 今の時刻を、Go の time.Now().Format(time.RFC3339) と同じ形で返す（手元の時間帯。UTC なら Z）。
pub fn now_rfc3339() -> String {
    local_now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// 今日の日付（手元の時間帯）を YYYY-MM-DD で返す。判定には使わない（判定に使う今日の日付は、引数 --today で受け取る）。
pub fn today_local() -> String {
    local_now().format("%Y-%m-%d").to_string()
}

/// YYYY-MM-DD の形の、暦にある日付か。桁を揃えた形だけを受け付ける（文字として比べれば、日付の前後になる）。
pub fn is_date(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok_and(|d| d.format("%Y-%m-%d").to_string() == s)
}

/// 今の時刻を、手元の時間帯で返す。
/// Unix 系（Linux・macOS）では、時差を OS の localtime_r から取る。chrono::Local（chrono の clock 機能）は
/// macOS で CoreFoundation を要し、macOS 向けを Mac 以外でビルドできなくなるため使わない。
pub fn local_now() -> chrono::DateTime<chrono::FixedOffset> {
    #[cfg(windows)]
    {
        chrono::Local::now().fixed_offset()
    }
    #[cfg(not(windows))]
    {
        let now = chrono::Utc::now();
        let offset = chrono::FixedOffset::east_opt(local_offset_secs(now.timestamp())).unwrap_or_else(|| chrono::FixedOffset::east_opt(0).unwrap());
        now.with_timezone(&offset)
    }
}

/// UTC からの時差（秒）を、OS の時間帯の設定（TZ・/etc/localtime）から求める。求められなければ 0。
#[cfg(not(windows))]
fn local_offset_secs(ts: i64) -> i32 {
    unsafe extern "C" {
        fn tzset();
    }
    let t = ts as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: tzset は引数を取らない。localtime_r には有効な time_t と tm の場所を渡す
    unsafe {
        tzset();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return 0;
        }
    }
    tm.tm_gmtoff as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_match_like_go() {
        assert!(match_glob("spec/contexts/*/model.yaml", "spec/contexts/a/model.yaml"));
        assert!(!match_glob("spec/*.yaml", "spec/a/b.yaml"));
        assert!(match_glob("FLOW-*.yaml", "FLOW-0001.yaml"));
        assert!(match_glob("[a-c]x", "bx"));
        assert!(!match_glob("[^a-c]x", "bx"));
    }

    #[test]
    fn date_shape() {
        assert!(is_date("2026-06-30"));
        assert!(is_date("2028-02-29"));
        for bad in ["", "2026-6-30", "2026-02-30", "2026-13-01", "2026/06/30", "2026-06-30T00:00:00Z", " 2026-06-30"] {
            assert!(!is_date(bad), "{bad}");
        }
    }

    #[test]
    fn quote_like_go() {
        assert_eq!(q("注文"), "\"注文\"");
        assert_eq!(q("a\"b\n"), "\"a\\\"b\\n\"");
    }

    #[test]
    fn paths_like_go() {
        assert_eq!(base("spec/flows/FLOW-0001.yaml"), "FLOW-0001.yaml");
        assert_eq!(dir("spec/contexts/a/model.yaml"), "spec/contexts/a");
        assert_eq!(ext("a/b.test.ts"), ".ts");
    }
}
