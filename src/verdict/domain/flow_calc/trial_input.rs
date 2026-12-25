//! 反例の探索で試す入力：端数の境目の値と、決まった種から作る乱数の値。

use std::collections::BTreeSet;
use std::fmt;

use super::amount::{Amount, MAX_SCALE};
use crate::specification::domain::flow::FlowSearch;

/// 境目の値を組にするときの、明細の件数の上限。
const MAX_BOUNDARY_LINES: usize = 3;

/// 乱数の入力を作る範囲。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrialRange {
    pub seed: u64,
    pub min_lines: i64,
    pub max_lines: i64,
    pub min_value: Amount,
    pub max_value: Amount,
    /// 作る組の数
    pub trials: i64,
}

impl Default for TrialRange {
    fn default() -> TrialRange {
        TrialRange { seed: 42, min_lines: 1, max_lines: 20, min_value: Amount::from_cents(1), max_value: Amount::from_cents(100_000_000), trials: 10_000 }
    }
}

impl TrialRange {
    /// 仕様の search に書いた値で置き換える。0 と負の数は、書いていないものとみなす（種だけは負でもよい）。
    /// 件数の上限が下限より小さくなれば、下限に合わせる。
    pub fn overridden(self, search: Option<&FlowSearch>) -> TrialRange {
        let Some(search) = search else { return self };
        let count = |written: i32, now: i64| if written > 0 { i64::from(written) } else { now };
        let value = |written: f64, now: Amount| if written > 0.0 { Amount::from_f64(written) } else { now };
        let min_lines = count(search.min_lines, self.min_lines);
        TrialRange {
            seed: if search.seed != 0 { search.seed.cast_unsigned() } else { self.seed },
            min_lines,
            max_lines: count(search.max_lines, self.max_lines).max(min_lines),
            min_value: value(search.min_value, self.min_value),
            max_value: value(search.max_value, self.max_value),
            trials: count(search.trials, self.trials),
        }
    }

    /// 乱数の入力。値は 0.01 単位で、同じ範囲からはいつも同じ入力になる。
    pub fn inputs(&self) -> Vec<Vec<Amount>> {
        let mut random = SplitMix64 { state: self.seed };
        let min = self.min_value.cents();
        let max = self.max_value.cents().max(min);
        (0..self.trials)
            .map(|_| {
                let lines = random.between(self.min_lines, self.max_lines);
                (0..lines).map(|_| Amount::from_cents(random.between(min, max))).collect()
            })
            .collect()
    }
}

/// 結果に仮定として書く、範囲の説明。
impl fmt::Display for TrialRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let TrialRange { seed, min_lines, max_lines, trials, .. } = self;
        let (min, max) = (with_commas(self.min_value), with_commas(self.max_value));
        write!(f, "種 {seed}・明細 {min_lines}〜{max_lines} 件・{min}〜{max}・{trials} 通り")
    }
}

/// 整数部を 3 桁ごとにカンマで区切る。符号も 1 文字に数える（0.9.19 と同じ。負の範囲は仕様に書けないので、実際には出ない）。
fn with_commas(amount: Amount) -> String {
    let text = amount.to_string();
    let end = text.find('.').unwrap_or(text.len());
    let mut out = String::new();
    for (i, c) in text[..end].chars().enumerate() {
        if i > 0 && (end - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out + &text[end..]
}

/// 端数の境目を含む入力。ずれは境目で起きやすいので、乱数より先に試す。
/// scales は計算に出てくる桁。明細の少ない組から、値の小さい順に並べ、順番だけが違う組は作らない。
pub fn boundary_inputs(scales: impl IntoIterator<Item = u32>) -> Vec<Vec<Amount>> {
    let mut values = BTreeSet::new();
    for scale in scales.into_iter().filter(|scale| *scale < MAX_SCALE) {
        // その桁の 1 つ分。半分の値と、その前後、両端のすぐ内側を試す
        let unit = 10_i64.pow(MAX_SCALE - scale);
        values.extend([1, unit / 2 - 1, unit / 2, unit / 2 + 1, unit - 1].map(|units| Amount::HUNDRED + Amount::from_smallest(units)));
    }
    let values: Vec<Amount> = values.into_iter().collect();
    // 組と、次に足せる値の始まりの番号
    let mut current: Vec<(Vec<Amount>, usize)> = vec![(vec![], 0)];
    let mut inputs = vec![];
    for _ in 0..MAX_BOUNDARY_LINES {
        let longer = |(lines, start): &(Vec<Amount>, usize)| {
            let (lines, start) = (lines.clone(), *start);
            values.iter().enumerate().skip(start).map(move |(i, value)| ([lines.as_slice(), &[*value]].concat(), i)).collect::<Vec<_>>()
        };
        current = current.iter().flat_map(longer).collect();
        inputs.extend(current.iter().map(|(lines, _)| lines.clone()));
    }
    inputs
}

/// 乱数（SplitMix64）。標準やクレートの乱数はバージョンで列が変わり得るので、手順をここに固定する。
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// min 以上 max 以下の整数。
    fn between(&mut self, min: i64, max: i64) -> i64 {
        let choices = (max - min + 1).unsigned_abs();
        min + (self.next() % choices).cast_signed()
    }
}
