//! テストのコードから、テスト 1 つの関数を抜き出す。

/// 抜き出す行の数の上限。
const MAX_LINES: usize = 60;
/// 関数の始まりの行にある言葉。
const FUNCTION_WORDS: [&str; 7] = ["func ", "fn ", "def ", "void ", "it(", "test(", "@Test"];

/// 名前のテストの、始まりの行の番号とコード。見つからなければ None。
pub fn test_excerpt(text: &str, name: &str) -> Option<(usize, String)> {
    let short = name.rsplit(['#', '/']).next().unwrap_or(name);
    let short = short.rsplit("::").next().unwrap_or(short);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|line| starts_function(line, short))?;
    let body = &lines[start..];
    let is_python = body[0].trim_end().ends_with(':') && body[0].trim_start().starts_with("def ");
    let count = if is_python { indented_lines(body) } else { braced_lines(body) };
    let mut code = body[..count.min(MAX_LINES)].join("\n");
    if count > MAX_LINES {
        code.push_str(&format!("\n…（ほか {} 行）", count - MAX_LINES));
    }
    Some((start + 1, code))
}

fn starts_function(line: &str, name: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let is_whole = |(at, _): (usize, &str)| !line[..at].ends_with(is_word) && !line[at + name.len()..].starts_with(is_word);
    let declares = FUNCTION_WORDS.iter().any(|word| line.contains(word)) || line.trim_start().starts_with("public ");
    declares && line.match_indices(name).any(is_whole)
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// 字下げが戻るまでの行の数。
fn indented_lines(body: &[&str]) -> usize {
    let is_outside = |line: &&str| !line.trim().is_empty() && indent(line) <= indent(body[0]);
    body.iter().skip(1).position(is_outside).map_or(body.len(), |at| at + 1)
}

/// 波括弧が閉じるまでの行の数。
fn braced_lines(body: &[&str]) -> usize {
    let mut depth = 0i32;
    let mut opened = false;
    for (i, line) in body.iter().enumerate() {
        opened |= line.contains('{');
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
        if opened && depth <= 0 {
            return i + 1;
        }
    }
    body.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_whole_function() {
        let rust = "// ac_1\n#[test]\nfn ac_1() {\n    if x {\n    }\n}\nfn ac_12() {}\n";
        assert_eq!(test_excerpt(rust, "tests::ac_1"), Some((3, "fn ac_1() {\n    if x {\n    }\n}".to_string())));
        let python = "def test_a():\n    x = 1\n\n    y = 2\ndef test_b():\n    pass\n";
        assert_eq!(test_excerpt(python, "t.py::test_a"), Some((1, "def test_a():\n    x = 1\n\n    y = 2".to_string())));
        assert_eq!(test_excerpt(rust, "ac_2"), None);
    }
}
