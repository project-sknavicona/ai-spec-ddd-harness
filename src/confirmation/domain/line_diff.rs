//! 2 つの文章の、行ごとの差分。仕様のファイルは小さいので、最長共通部分列の表で求める。

/// 差分の結果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineDiff {
    /// 変わった行と、その前後 2 行。`+ `・`- `・2 文字の空白のどれかで始まる
    pub text: String,
    pub added: usize,
    pub removed: usize,
}

/// 変わった行の前後に出す行の数。
const CONTEXT_LINES: usize = 2;

/// 差分の 1 行。
struct Line<'a> {
    /// `+`・`-`・空白のどれか
    mark: char,
    text: &'a str,
    /// 新しい文章での行の番号
    number: usize,
}

impl LineDiff {
    pub fn between(old: &str, new: &str) -> LineDiff {
        let lines = compare(&old.split('\n').collect::<Vec<_>>(), &new.split('\n').collect::<Vec<_>>());
        let count = |mark: char| lines.iter().filter(|l| l.mark == mark).count();
        LineDiff { text: shown(&lines), added: count('+'), removed: count('-') }
    }
}

/// 2 つの文章の行を、共通の行・足した行・消した行に分けて並べる。
fn compare<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<Line<'a>> {
    let common = common_lengths(old, new);
    let (mut i, mut j) = (0, 0);
    let mut lines = vec![];
    while i < old.len() || j < new.len() {
        let number = j + 1;
        if i < old.len() && j < new.len() && old[i] == new[j] {
            lines.push(Line { mark: ' ', text: old[i], number });
            (i, j) = (i + 1, j + 1);
        } else if j < new.len() && (i == old.len() || common[i][j + 1] >= common[i + 1][j]) {
            lines.push(Line { mark: '+', text: new[j], number });
            j += 1;
        } else {
            lines.push(Line { mark: '-', text: old[i], number });
            i += 1;
        }
    }
    lines
}

/// `[i][j]` に、old の i 行目から後と、new の j 行目から後の、最長共通部分列の長さを入れた表。
fn common_lengths(old: &[&str], new: &[&str]) -> Vec<Vec<usize>> {
    let mut common = vec![vec![0; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i][j] = if old[i] == new[j] { common[i + 1][j + 1] + 1 } else { common[i + 1][j].max(common[i][j + 1]) };
        }
    }
    common
}

/// 変わった行と前後の行を文字にする。前の行と続かない所には、行の番号を出す。
fn shown(lines: &[Line]) -> String {
    let changed: Vec<bool> = lines.iter().map(|l| l.mark != ' ').collect();
    let is_near_change = |at: usize| changed[at.saturating_sub(CONTEXT_LINES)..lines.len().min(at + CONTEXT_LINES + 1)].contains(&true);
    let mut text = String::new();
    let mut previous = None;
    for (at, line) in lines.iter().enumerate().filter(|(at, _)| is_near_change(*at)) {
        if previous.is_none_or(|p: usize| p + 1 != at) {
            text.push_str(&format!("@@ {} 行目あたり @@\n", line.number));
        }
        text.push_str(&format!("{} {}\n", line.mark, line.text));
        previous = Some(at);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_changes_have_their_own_place() {
        let diff = LineDiff::between("a\nb\nc\nd\ne\nf\ng\nh", "A\nb\nc\nd\ne\nf\ng\nH");
        assert_eq!((diff.added, diff.removed), (2, 2));
        assert_eq!(diff.text, "@@ 1 行目あたり @@\n+ A\n- a\n  b\n  c\n@@ 6 行目あたり @@\n  f\n  g\n+ H\n- h\n");
        assert_eq!(LineDiff::between("a", "a"), LineDiff::default());
    }
}
