//! 値の規約を、計算できる形にする。

use std::collections::BTreeMap;

use super::money::{Amount, PRECISION, ROUNDING_MODES, round};
use crate::util::q;

// 丸める時点（閉じた語彙）。
/// 明細ごとに丸めてから合計する
pub const PER_LINE: &str = "per_line";
/// 合計してから丸める
pub const PER_TOTAL: &str = "per_total";

// 計算の段が読む規約のキー。これ以外のキー（暦・時刻の帯など）は照合の段だけが読む。
pub const KEY_UNIT: &str = "unit";
pub const KEY_SCALE: &str = "scale";
pub const KEY_ROUNDING: &str = "rounding";
pub const KEY_APPLIED_AT: &str = "applied_at";

/// 規約（キー → 値）。Go の map[string]string に当たる。
pub type Conv = BTreeMap<String, String>;

/// 計算できる形にした規約。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Calc {
    pub unit: String,
    pub scale: i32,
    pub rounding: String,
    pub applied_at: String,
}

fn get<'a>(m: &'a Conv, k: &str) -> &'a str {
    m.get(k).map(String::as_str).unwrap_or("")
}

/// Go の strconv.Atoi（10 進、先頭の符号を許す）。
fn atoi(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i64>().ok()
}

/// 規約を計算できる形にする。計算できなければ、その理由を返す（空なら計算できる）。
/// 初版で計算できるのは金額の端数処理（端数処理の種類・丸める時点・桁）だけ（06 の Q4）。
pub fn to_calc(conv: &Conv) -> (Calc, String) {
    let mut c = Calc {
        unit: get(conv, KEY_UNIT).into(),
        rounding: get(conv, KEY_ROUNDING).into(),
        applied_at: get(conv, KEY_APPLIED_AT).into(),
        scale: 0,
    };
    if c.rounding.is_empty() {
        return (c, "端数処理（rounding）が書かれていない".into());
    }
    if !ROUNDING_MODES.contains(&c.rounding.as_str()) {
        let why = format!("端数処理 {} は計算できない", q(&c.rounding));
        return (c, why);
    }
    if c.applied_at.is_empty() {
        c.applied_at = PER_TOTAL.into();
    } else if c.applied_at != PER_LINE && c.applied_at != PER_TOTAL {
        let why = format!("丸める時点 {} は計算できない", q(&c.applied_at));
        return (c, why);
    }
    if let Some(s) = conv.get(KEY_SCALE)
        && !s.is_empty()
    {
        match atoi(s) {
            Some(n) if (0..=PRECISION as i64).contains(&n) => c.scale = n as i32,
            _ => {
                let why = format!("桁 {} は計算できない（0〜{}）", q(s), PRECISION);
                return (c, why);
            }
        }
    }
    (c, String::new())
}

impl Calc {
    /// 明細の金額に規約を当てて、合計を求める。
    pub fn apply(&self, lines: &[Amount]) -> Amount {
        let mut sum = Amount(0);
        if self.applied_at == PER_LINE {
            for &l in lines {
                sum += round(l, self.scale, &self.rounding);
            }
            return sum;
        }
        for &l in lines {
            sum += l;
        }
        round(sum, self.scale, &self.rounding)
    }
}

/// base に over を重ねた規約を返す（変換の to に無いキーは、下流のモデルの規約から補う）。
pub fn merge(base: &Conv, over: &Conv) -> Conv {
    let mut out = base.clone();
    for (k, v) in over {
        out.insert(k.clone(), v.clone());
    }
    out
}

/// 2 つの規約で値が違うキーを、並べて返す。片方にしか無いキーは比べない。
pub fn diff(a: &Conv, b: &Conv) -> Vec<String> {
    let mut keys: Vec<String> = a
        .iter()
        .filter(|(k, av)| b.get(*k).is_some_and(|bv| norm(av) != norm(bv)))
        .map(|(k, _)| k.clone())
        .collect();
    keys.sort();
    keys
}

/// Go の strings.TrimSpace（Unicode の空白を除く）。
fn norm(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace())
}
