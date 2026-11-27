//! 金額の固定小数点の表現と、端数処理。

use std::fmt;

/// 金額の固定小数点の表現。1 は 0.0001（小数第 4 位）を表す。
/// 浮動小数点を使わないのは、端数の境目（ちょうど .5 など）を誤差なく扱うため。
/// 演算は Go の int64 と同じく、桁あふれで折り返す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Amount(pub i64);

/// Amount が表せる小数の桁数。
pub const PRECISION: i32 = 4;

pub(crate) const ONE: i64 = 10000; // 1.0

/// Amount が表せる最小の差（0.0001）。
pub const EPSILON: Amount = Amount(1);

/// 1/100 単位の整数から金額を作る。
pub fn from_cents(c: i64) -> Amount {
    Amount(c.wrapping_mul(100))
}

/// Go の float64 から int64 への変換（amd64 の CVTTSD2SQ：範囲の外と NaN は最小値になる）。
fn go_f64_to_i64(f: f64) -> i64 {
    if f.is_nan() || f >= 9.223_372_036_854_776e18 || f < -9.223_372_036_854_776e18 {
        return i64::MIN;
    }
    f as i64
}

/// 小数第 4 位までの数から金額を作る（設定値の読み込み用）。
pub fn from_float(f: f64) -> Amount {
    if f >= 0.0 {
        return Amount(go_f64_to_i64(f * ONE as f64 + 0.5));
    }
    Amount(go_f64_to_i64(f * ONE as f64 - 0.5))
}

impl Amount {
    /// JSON に出すための値。小数第 4 位までなので、誤差なく表せる範囲で使う。
    pub fn float(self) -> f64 {
        self.to_string().parse::<f64>().unwrap_or(0.0)
    }

    /// 絶対値。
    pub fn abs(self) -> Amount {
        if self.0 < 0 {
            Amount(self.0.wrapping_neg())
        } else {
            self
        }
    }
}

impl std::ops::Add for Amount {
    type Output = Amount;
    fn add(self, o: Amount) -> Amount {
        Amount(self.0.wrapping_add(o.0))
    }
}
impl std::ops::Sub for Amount {
    type Output = Amount;
    fn sub(self, o: Amount) -> Amount {
        Amount(self.0.wrapping_sub(o.0))
    }
}
impl std::ops::AddAssign for Amount {
    fn add_assign(&mut self, o: Amount) {
        self.0 = self.0.wrapping_add(o.0);
    }
}

/// 末尾の 0 を除いた 10 進の表記。
impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut a = self.0;
        let neg = a < 0;
        if neg {
            a = a.wrapping_neg();
        }
        let s = format!("{}.{:04}", a / ONE, a % ONE);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if neg {
            write!(f, "-{s}")
        } else {
            f.write_str(s)
        }
    }
}

/// 絶対値。
pub fn abs(a: Amount) -> Amount {
    a.abs()
}

// 端数処理の種類（閉じた語彙）。
/// 四捨五入（.5 は 0 から遠い方へ）
pub const HALF_UP: &str = "half_up";
/// 偶数への丸め（.5 は偶数の方へ）
pub const HALF_EVEN: &str = "half_even";
/// 小さい方へ
pub const FLOOR: &str = "floor";
/// 大きい方へ
pub const CEIL: &str = "ceil";
/// 0 の方へ（切り捨て）
pub const TRUNCATE: &str = "truncate";

/// 計算できる端数処理の一覧。
pub const ROUNDING_MODES: &[&str] = &[HALF_UP, HALF_EVEN, FLOOR, CEIL, TRUNCATE];

/// 小数第 scale 位に丸める。scale は 0〜PRECISION。
pub fn round(a: Amount, scale: i32, mode: &str) -> Amount {
    let mut q: i64 = 1;
    for _ in 0..(PRECISION - scale) {
        q = q.wrapping_mul(10);
    }
    if q == 1 {
        return a;
    }
    let (mut quo, rem) = (a.0 / q, a.0 % q); // Go と同じく、除算は 0 の方へ切り捨てる
    if rem == 0 {
        return a;
    }
    let neg = a.0 < 0;
    let abs_rem = if neg { rem.wrapping_neg() } else { rem };
    // 絶対値を大きくする方へ動かすか
    let up = match mode {
        TRUNCATE => false,
        FLOOR => neg,
        CEIL => !neg,
        HALF_UP => abs_rem.wrapping_mul(2) >= q,
        HALF_EVEN => {
            let twice = abs_rem.wrapping_mul(2);
            if twice > q {
                true
            } else if twice < q {
                false
            } else {
                quo % 2 != 0
            }
        }
        _ => false,
    };
    if up {
        if neg {
            quo = quo.wrapping_sub(1);
        } else {
            quo = quo.wrapping_add(1);
        }
    }
    Amount(quo.wrapping_mul(q))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::{Calc, DEFAULT_RANGE, PER_LINE, PER_TOTAL, random_inputs};

    fn amt(s: &str) -> Amount {
        let (neg, s) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s),
        };
        let b = s.as_bytes();
        let (mut whole, mut frac) = (0i64, 0i64);
        let mut i = 0;
        while i < b.len() && b[i] != b'.' {
            whole = whole * 10 + (b[i] - b'0') as i64;
            i += 1;
        }
        let mut digits = 0;
        if i < b.len() {
            for &c in &b[i + 1..] {
                frac = frac * 10 + (c - b'0') as i64;
                digits += 1;
            }
        }
        while digits < PRECISION {
            frac *= 10;
            digits += 1;
        }
        let a = whole * ONE + frac;
        Amount(if neg { -a } else { a })
    }

    #[test]
    fn test_round() {
        let cases: &[(&str, i32, &str, &str)] = &[
            ("100.5", 0, HALF_UP, "101"),
            ("100.4999", 0, HALF_UP, "100"),
            ("-100.5", 0, HALF_UP, "-101"),
            ("100.5", 0, HALF_EVEN, "100"),
            ("101.5", 0, HALF_EVEN, "102"),
            ("100.5001", 0, HALF_EVEN, "101"),
            ("100.9", 0, FLOOR, "100"),
            ("-100.1", 0, FLOOR, "-101"),
            ("100.1", 0, CEIL, "101"),
            ("-100.9", 0, CEIL, "-100"),
            ("-100.9", 0, TRUNCATE, "-100"),
            ("1.005", 2, HALF_UP, "1.01"),
            ("1.0049", 2, HALF_UP, "1"),
            ("7", 0, FLOOR, "7"),
            ("1.2345", 4, FLOOR, "1.2345"),
        ];
        for &(inp, scale, mode, want) in cases {
            let got = round(amt(inp), scale, mode);
            assert_eq!(got.to_string(), want, "Round({inp}, {scale}, {mode})");
        }
    }

    #[test]
    fn test_apply() {
        let lines = vec![amt("100.5"), amt("100.5")];
        let c = Calc {
            rounding: HALF_UP.into(),
            applied_at: PER_LINE.into(),
            ..Default::default()
        };
        assert_eq!(c.apply(&lines).to_string(), "202");
        let c = Calc {
            rounding: HALF_UP.into(),
            applied_at: PER_TOTAL.into(),
            ..Default::default()
        };
        assert_eq!(c.apply(&lines).to_string(), "201");
    }

    #[test]
    fn test_random_inputs_are_fixed() {
        let mut r = DEFAULT_RANGE;
        r.trials = 3;
        let (a, b) = (random_inputs(&r), random_inputs(&r));
        assert_eq!(a, b, "同じ種から違う入力ができました");
        assert!(
            !a[0].is_empty() && a[0][0] >= r.min_value && a[0][0] <= r.max_value,
            "範囲の外の値です: {:?}",
            a[0]
        );
    }

    #[test]
    fn test_string_and_float() {
        assert_eq!(Amount(0).to_string(), "0");
        assert_eq!(Amount(-5).to_string(), "-0.0005");
        assert_eq!(Amount(1_000_000_000).to_string(), "100000");
        assert_eq!(amt("100.5").float(), 100.5);
        assert_eq!(from_float(0.005), Amount(50));
        assert_eq!(from_float(-0.005), Amount(-50));
        assert_eq!(from_float(1.0), Amount(10000));
    }
}
