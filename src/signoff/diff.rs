//! 2 つの文章の行の差分。

use std::fmt::Write as _;

/// 2 つの文章の行の差分を、unified diff に近い形で返す（変わった行と、前後 2 行）。足した行の数・消した行の数も返す。
/// 仕様のファイルは小さいので、単純な最長共通部分列で求める。
pub fn diff(old_text: &str, new_text: &str) -> (String, usize, usize) {
    let a: Vec<&str> = old_text.split('\n').collect();
    let b: Vec<&str> = new_text.split('\n').collect();
    let (n, m) = (a.len(), b.len());
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else if lcs[i + 1][j] >= lcs[i][j + 1] {
                lcs[i + 1][j]
            } else {
                lcs[i][j + 1]
            };
        }
    }
    let mut ops: Vec<(char, &str, usize)> = vec![];
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            ops.push((' ', a[i], j + 1));
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            ops.push(('+', b[j], j + 1));
            j += 1;
        } else {
            ops.push(('-', a[i], j + 1));
            i += 1;
        }
    }
    let (mut added, mut removed) = (0, 0);
    let mut show = vec![false; ops.len()];
    for (k, o) in ops.iter().enumerate() {
        if o.0 != ' ' {
            for d in -2i64..=2 {
                let x = k as i64 + d;
                if x >= 0 && (x as usize) < ops.len() {
                    show[x as usize] = true;
                }
            }
            if o.0 == '+' {
                added += 1;
            } else {
                removed += 1;
            }
        }
    }
    let mut sb = String::new();
    let mut prev: i64 = -2;
    for (k, o) in ops.iter().enumerate() {
        if !show[k] {
            continue;
        }
        if k as i64 != prev + 1 {
            let _ = writeln!(sb, "@@ {} 行目あたり @@", o.2);
        }
        let _ = writeln!(sb, "{} {}", o.0, o.1);
        prev = k as i64;
    }
    (sb, added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_lines() {
        let (d, add, del) = diff("a\nb\nc\nd\ne\nf\ng", "a\nb\nc\nX\ne\nf\ng");
        assert_eq!((add, del), (1, 1));
        assert_eq!(d, "@@ 2 行目あたり @@\n  b\n  c\n+ X\n- d\n  e\n  f\n");
        let (d, add, del) = diff("x", "x");
        assert_eq!((d.as_str(), add, del), ("", 0, 0));
    }
}
