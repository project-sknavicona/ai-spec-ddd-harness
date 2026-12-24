//! `/` で区切ったパスの処理。文字列だけを見て、ファイルには触れない。

use std::path::Path;

/// 最後の `/` の右。空なら `.`、`/` だけなら `/`。
pub fn base(p: &str) -> &str {
    if p.is_empty() {
        return ".";
    }
    match p.trim_end_matches('/') {
        "" => "/",
        t => t.rsplit('/').next().unwrap_or(t),
    }
}

/// 最後の `/` の左。`/` が無ければ `.`。`..` などの整理はしない。
pub fn dir(p: &str) -> String {
    match p.rsplit_once('/') {
        Some(("", _)) => "/".into(),
        Some((d, _)) => d.into(),
        None => ".".into(),
    }
}

/// 拡張子（`.` を含む）。無ければ空。`a.test.ts` は `.ts`。
pub fn ext(p: &str) -> &str {
    let b = base(p);
    b.rfind('.').map_or("", |i| &b[i..])
}

/// Windows の `\` を `/` に直す。ほかの OS では、`\` もファイル名に使える文字なので、そのまま返す。
pub fn to_slash(p: &str) -> String {
    if cfg!(windows) { p.replace('\\', "/") } else { p.to_string() }
}

/// `.`・`..`・続いた `/` を整理する。空になれば `.`。
pub fn clean(p: &str) -> String {
    let absolute = p.starts_with('/');
    let mut parts: Vec<&str> = vec![];
    for part in p.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|l| *l != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            _ => parts.push(part),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".into()
    } else {
        joined
    }
}

/// `/` で始まるか、OS の決まりで絶対パスか。
pub fn is_absolute(p: &str) -> bool {
    p.starts_with('/') || Path::new(p).is_absolute()
}

/// パス p（絶対パスか、root からの相対パス）を、root からの整理した相対パスにする。
/// root そのものは `.`、root の外と空の文字列は None。シンボリックリンクはたどらない。
pub fn relative_to(root: &Path, p: &str) -> Option<String> {
    if p.is_empty() {
        return None;
    }
    let root = clean(&to_slash(&root.to_string_lossy()));
    let p = to_slash(p);
    let full = if is_absolute(&p) { clean(&p) } else { clean(&format!("{root}/{p}")) };
    let rel = if full == root {
        ".".to_string()
    } else if root == "." && !full.starts_with('/') {
        full
    } else {
        full.strip_prefix(&format!("{}/", root.trim_end_matches('/')))?.to_string()
    };
    (!rel.starts_with("..")).then_some(rel)
}

/// 名前がパターンに当てはまるか。`*`・`?`・`[a-c]`・`[^a-c]`・`\` による打ち消しを使える。
/// `*` と `?` は `/` に当てはまらない。形の壊れたパターンは、どの名前にも当てはまらない。
pub fn match_glob(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    match_chars(&pattern, &name)
}

fn match_chars(pattern: &[char], name: &[char]) -> bool {
    let Some((&p, rest)) = pattern.split_first() else {
        return name.is_empty();
    };
    if p == '*' {
        // * に当てはめる長さを、0 文字から次の / の前まで試す
        let longest = name.iter().position(|&c| c == '/').unwrap_or(name.len());
        return (0..=longest).any(|n| match_chars(rest, &name[n..]));
    }
    let Some((&c, name_rest)) = name.split_first() else {
        return false;
    };
    match p {
        '?' => c != '/' && match_chars(rest, name_rest),
        '[' => c != '/' && match_class(rest, c).is_some_and(|(hit, after)| hit && match_chars(after, name_rest)),
        '\\' => rest.first() == Some(&c) && match_chars(&rest[1..], name_rest),
        _ => p == c && match_chars(rest, name_rest),
    }
}

/// `[` の右を読み、文字 c が当てはまるかと、`]` の右の残りを返す。閉じていなければ None。
fn match_class(pattern: &[char], c: char) -> Option<(bool, &[char])> {
    /// 1 文字を読む（`\` があれば、その右の文字）。
    fn one(p: &[char]) -> Option<(char, &[char])> {
        match p {
            ['\\', x, rest @ ..] => Some((*x, rest)),
            ['\\'] | [] => None,
            [x, rest @ ..] => Some((*x, rest)),
        }
    }
    let (negated, mut p) = match pattern {
        ['^', rest @ ..] => (true, rest),
        _ => (false, pattern),
    };
    let mut hit = false;
    let mut first = true;
    loop {
        // 最初の ] は、閉じる印ではなく文字として扱う
        if let [']', rest @ ..] = p
            && !first
        {
            return Some((hit != negated, rest));
        }
        first = false;
        let (low, rest) = one(p)?;
        p = rest;
        let mut high = low;
        if let ['-', x, ..] = p
            && *x != ']'
        {
            (high, p) = one(&p[1..])?;
        }
        hit |= (low..=high).contains(&c);
    }
}

/// パスがパターンに当てはまるか。`**` は 0 個以上のフォルダーに、ほかの部分は [`match_glob`] の決まりで当てはまる。
/// `src/**` は `src` そのものにも当てはまる。
pub fn match_path(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    match_parts(&pattern, &path)
}

fn match_parts(pattern: &[&str], path: &[&str]) -> bool {
    match pattern {
        [] => path.is_empty(),
        ["**"] => true,
        ["**", rest @ ..] => (0..=path.len()).any(|i| match_parts(rest, &path[i..])),
        [p, rest @ ..] => path.split_first().is_some_and(|(s, after)| match_glob(p, s) && match_parts(rest, after)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_of_a_path() {
        assert_eq!((base("a/b.yaml"), base("a/b/"), base(""), base("//")), ("b.yaml", "b", ".", "/"));
        assert_eq!((dir("a/b/c").as_str(), dir("/a").as_str(), dir("a").as_str()), ("a/b", "/", "."));
        assert_eq!((ext("a/b.test.ts"), ext("a.d/b"), ext(".gitignore")), (".ts", "", ".gitignore"));
    }

    #[test]
    fn cleans_and_relates_to_root() {
        let cases = [("a/./b//c/..", "a/b"), ("/../a", "/a"), ("../../a", "../../a"), ("", "."), ("a/..", "."), ("/", "/")];
        for (p, want) in cases {
            assert_eq!(clean(p), want, "{p}");
        }
        let root = Path::new("/w/p");
        assert_eq!(relative_to(root, "/w/p/spec/../src/a"), Some("src/a".into()));
        assert_eq!(relative_to(root, "src/a"), Some("src/a".into()));
        assert_eq!(relative_to(root, "/w/p"), Some(".".into()));
        assert_eq!(relative_to(root, "/w/px/a"), None);
        assert_eq!(relative_to(root, "../a"), None);
        assert_eq!(relative_to(root, ""), None);
        assert_eq!(relative_to(Path::new("."), "a/b"), Some("a/b".into()));
    }

    #[test]
    fn glob_patterns() {
        let cases = [
            ("spec/contexts/*/model.yaml", "spec/contexts/a/model.yaml", true),
            ("spec/*.yaml", "spec/a/b.yaml", false),
            ("*", "", true),
            ("a?c", "a/c", false),
            ("[a-c]x", "bx", true),
            ("[^a-c]x", "bx", false),
            ("[]a]", "]", true),
            ("[a-]", "a", true),
            ("[\\]]", "]", true),
            ("[\\a-\\c]", "b", true),
            ("[a", "a", false),
            ("a*[", "ab", false),
            ("\\*", "*", true),
            ("\\", "\\", false),
            ("a**b", "axxb", true),
        ];
        for (p, n, want) in cases {
            assert_eq!(match_glob(p, n), want, "{p} {n}");
        }
    }

    #[test]
    fn double_star_matches_folders() {
        let cases = [
            ("src/**", "src/a/b.go", true),
            ("src/**", "src", true),
            ("src/**", "test/a.go", false),
            ("src/ordering/domain/**", "src/ordering/domainx/order.go", false),
            ("src/**/domain/*.go", "src/ordering/domain/order.go", true),
            ("src/**/domain/*.go", "src/domain/order.go", true),
            ("src/cobol/STL*.cbl", "src/cobol/sub/STL001.cbl", false),
        ];
        for (p, n, want) in cases {
            assert_eq!(match_path(p, n), want, "{p} {n}");
        }
    }
}
