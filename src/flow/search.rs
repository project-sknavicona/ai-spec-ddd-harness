//! 反例の探索で試す入力。

use std::collections::BTreeSet;

use super::money::{Amount, EPSILON, ONE, PRECISION, from_cents};

/// 反例の探索で試す入力の範囲（03 の FLOW-THROUGH の手順 3）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub seed: u64,
    pub min_lines: i64,
    pub max_lines: i64,
    pub min_value: Amount,
    pub max_value: Amount,
    pub trials: i64,
}

/// 既定の範囲（06 の Q6）。
pub const DEFAULT_RANGE: Range = Range {
    seed: 42,
    min_lines: 1,
    max_lines: 20,
    min_value: Amount(100),             // 0.01
    max_value: Amount(100000000 * 100), // 1,000,000
    trials: 10000,
};

impl Range {
    /// 仮定として出すための範囲の説明。
    pub fn describe(&self) -> String {
        format!(
            "種 {}・明細 {}〜{} 件・{}〜{}・{} 通り",
            self.seed,
            self.min_lines,
            self.max_lines,
            group(self.min_value),
            group(self.max_value),
            self.trials
        )
    }
}

/// 整数部を 3 桁ごとにカンマで区切る。
fn group(a: Amount) -> String {
    let s = a.to_string();
    let (int_part, frac) = match s.find('.') {
        Some(i) => (&s[..i], &s[i..]),
        None => (s.as_str(), ""),
    };
    let b = int_part.as_bytes();
    let mut out = Vec::with_capacity(b.len() + b.len() / 3);
    for (i, &c) in b.iter().enumerate() {
        if i > 0 && (b.len() - i) % 3 == 0 {
            out.push(b',');
        }
        out.push(c);
    }
    String::from_utf8(out).unwrap() + frac
}

/// 端数の境目を含む入力の組を返す。scales は、計算に出てくる桁の一覧。
/// 端数のずれは境目で起きるので、乱数より先に必ず試す。明細の件数が少ない順に並べる（小さい反例を先に見つけるため）。
pub fn boundary_inputs(scales: &[i32]) -> Vec<Vec<Amount>> {
    let base = 100 * ONE;
    let mut set = BTreeSet::new();
    for &s in scales {
        let mut u: i64 = 1;
        for _ in 0..(PRECISION - s) {
            u *= 10;
        }
        if u == 1 {
            continue; // 小数第 4 位で丸める規約には、表せる境目が無い
        }
        let half = u / 2;
        let e = EPSILON.0;
        for v in [
            base + half,
            base + half - e,
            base + half + e,
            base + e,
            base + u - e,
        ] {
            set.insert(v);
        }
    }
    let vals: Vec<Amount> = set.into_iter().map(Amount).collect();

    fn rec(
        vals: &[Amount],
        prefix: &mut Vec<Amount>,
        start: usize,
        n: usize,
        out: &mut Vec<Vec<Amount>>,
    ) {
        if prefix.len() == n {
            out.push(prefix.clone());
            return;
        }
        for i in start..vals.len() {
            // 重複を許す組み合わせ（順番違いは同じ合計になるので省く）
            prefix.push(vals[i]);
            rec(vals, prefix, i, n, out);
            prefix.pop();
        }
    }
    let mut out = vec![];
    for n in 1..=3 {
        rec(&vals, &mut vec![], 0, n, &mut out);
    }
    out
}

/// 決まった種から入力の組を作る。値は 0.01 単位。
pub fn random_inputs(r: &Range) -> Vec<Vec<Amount>> {
    let mut g = SplitMix64 { state: r.seed };
    let (min_c, mut max_c) = (r.min_value.0 / 100, r.max_value.0 / 100);
    if max_c < min_c {
        max_c = min_c;
    }
    let mut out = Vec::with_capacity(r.trials.max(0) as usize);
    for _ in 0..r.trials {
        let n = r.min_lines.wrapping_add(
            (g.next() % (r.max_lines.wrapping_sub(r.min_lines).wrapping_add(1) as u64)) as i64,
        );
        let mut lines = Vec::with_capacity(n.max(0) as usize);
        for _ in 0..n {
            let span = max_c.wrapping_sub(min_c).wrapping_add(1) as u64;
            lines.push(from_cents(min_c.wrapping_add((g.next() % span) as i64)));
        }
        out.push(lines);
    }
    out
}

/// 決まった種から決まった列を作る乱数。
/// 標準ライブラリの乱数は版によって列が変わり得るので、30 年同じ結果を保つために、手順を固定したものを持つ。
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Go の flow.RandomInputs と flow.BoundaryInputs の出力（go run で出した値）と比べる。
    #[test]
    fn matches_go() {
        let mut r = DEFAULT_RANGE;
        r.trials = 3;
        let got: Vec<Vec<String>> = random_inputs(&r)
            .iter()
            .map(|l| l.iter().map(|a| a.to_string()).collect())
            .collect();
        let want: Vec<Vec<&str>> = GO_RANDOM.iter().map(|l| l.to_vec()).collect();
        assert_eq!(got, want);
        assert_eq!(r.describe(), GO_DESCRIBE);
        let b = boundary_inputs(&[0, 2, 0]);
        assert_eq!(b.len(), GO_BOUNDARY_LEN);
        assert_eq!(
            b[GO_BOUNDARY_LEN - 1]
                .iter()
                .map(|a| a.to_string())
                .collect::<Vec<_>>(),
            GO_BOUNDARY_LAST
        );
    }

    const GO_RANDOM: &[&[&str]] = &[
        &[
            "268922.92",
            "627638.59",
            "582557.65",
            "419632.51",
            "629890.63",
            "776249.26",
            "877759.09",
            "124820.06",
            "506689.75",
            "262942.08",
            "611396.47",
            "311113.99",
            "62214.96",
            "415249.57",
        ],
        &[
            "55839.9",
            "455928.62",
            "66470.48",
            "994630.09",
            "464168.73",
            "714876.42",
            "44039.26",
            "973029.3",
            "887967.53",
            "57863.86",
            "876029.98",
        ],
        &[
            "965122.64",
            "91070.12",
            "462885.02",
            "32891.83",
            "14480.94",
            "790481.59",
            "173607.26",
            "931292.84",
            "908815.54",
            "274977.94",
            "802637.45",
            "259680.05",
        ],
    ];
    const GO_DESCRIBE: &str = "種 42・明細 1〜20 件・0.01〜1,000,000・3 通り";
    const GO_BOUNDARY_LEN: usize = 219;
    const GO_BOUNDARY_LAST: [&str; 3] = ["100.9999", "100.9999", "100.9999"];

    #[test]
    fn matches_go_negative_range() {
        let r = Range {
            seed: 7,
            min_lines: 2,
            max_lines: 3,
            min_value: from_cents(-5),
            max_value: from_cents(5),
            trials: 4,
        };
        let got: Vec<Vec<String>> = random_inputs(&r)
            .iter()
            .map(|l| l.iter().map(|a| a.to_string()).collect())
            .collect();
        assert_eq!(
            got,
            vec![
                vec!["-0.05", "-0.05", "-0.05"],
                vec!["0.02", "-0.04"],
                vec!["-0.03", "0.03"],
                vec!["0.04", "0.04", "-0.04"]
            ]
        );
        assert_eq!(r.describe(), "種 7・明細 2〜3 件・-0.05〜0.05・4 通り");
    }
}
