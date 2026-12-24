//! 仕様の YAML に書いたコメント。人が確認する資料で、要素の隣に出す。

/// 行 line（1 から数える）の直前に続くコメントと、その行の行末のコメント。書いた順。
pub fn comments_at(text: &str, line: usize) -> Vec<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    if line == 0 || line > lines.len() {
        return vec![];
    }
    let mut comments: Vec<String> = lines[..line - 1]
        .iter()
        .rev()
        .map_while(|l| l.trim_start().starts_with('#').then(|| l.trim_start().trim_start_matches('#').trim().to_string()))
        .collect();
    comments.reverse();
    comments.extend(trailing_comment(lines[line - 1]));
    comments
}

/// `- id: <ID>` の行の直前に続くコメントを、空白で連結したもの。無ければ空。
pub fn comment_above_id(text: &str, id: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let is_id_line = |l: &&str| l.trim_start().trim_start_matches("- ").trim_start().strip_prefix("id: ") == Some(id);
    let Some(at) = lines.iter().position(is_id_line) else { return String::new() };
    let mut comments: Vec<&str> = lines[..at].iter().rev().map_while(|l| l.trim().strip_prefix('#')).map(str::trim).collect();
    comments.reverse();
    comments.join(" ")
}

/// 行末のコメント（引用符の外で、空白の後の `#` から後ろ）。
fn trailing_comment(line: &str) -> Option<String> {
    if line.trim_start().starts_with('#') {
        return None;
    }
    let mut quoted_by = None;
    let mut before = ' ';
    for (i, c) in line.char_indices() {
        match (c, quoted_by) {
            ('\'' | '"', None) => quoted_by = Some(c),
            (_, Some(q)) if q == c => quoted_by = None,
            ('#', None) if before.is_whitespace() => return Some(line[i + 1..].trim().to_string()),
            _ => {}
        }
        before = c;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "a: 1\n# 理由その一\n## 理由その二\n- id: REL-0002 # 行末\nb: \"x # y\"\nc: 'z' # 補足\n";

    #[test]
    fn comments_before_and_after_a_line() {
        assert_eq!(comments_at(TEXT, 4), ["理由その一", "理由その二", "行末"]);
        assert!(comments_at(TEXT, 5).is_empty());
        assert_eq!(comments_at(TEXT, 6), ["補足"]);
        assert!(comments_at(TEXT, 0).is_empty() && comments_at(TEXT, 99).is_empty());
    }

    #[test]
    fn comment_above_an_id() {
        assert_eq!(comment_above_id("# 一\n# 二\n- id: REL-0002\n", "REL-0002"), "一 二");
        assert_eq!(comment_above_id("# 一\n- id: REL-0002\n", "REL-0009"), "");
    }
}
