//! 金額と端数処理。

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, Sub};

/// 金額。0.0001 を 1 とする整数で持つ。浮動小数点を使わないのは、端数の境目（ちょうど 0.5 など）を誤差なく扱うため。
/// 範囲を超えた計算は、0.9.19 と同じく反対の端に折り返す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Amount(i64);

/// 金額が表せる小数の桁数。
pub const MAX_SCALE: u32 = 4;
/// 金額の 1。
const ONE: i64 = 10_i64.pow(MAX_SCALE);

impl Amount {
    pub const ZERO: Amount = Amount(0);
    pub const HUNDRED: Amount = Amount(100 * ONE);

    /// 0.0001 の何倍かで作る。
    pub const fn from_smallest(units: i64) -> Amount {
        Amount(units)
    }

    /// 0.01 の何倍かで作る。
    pub const fn from_cents(cents: i64) -> Amount {
        Amount(cents.wrapping_mul(ONE / 100))
    }

    /// 0.01 の何倍か。端数は 0 の方へ切り捨てる。
    pub fn cents(self) -> i64 {
        self.0 / (ONE / 100)
    }

    /// 仕様に書いた数から作る。小数第 5 位は四捨五入する。
    /// 表せない大きさの数と NaN は、0.9.19 と同じく、いちばん小さい金額にする。
    pub fn from_f64(value: f64) -> Amount {
        let units = value * ONE as f64 + if value >= 0.0 { 0.5 } else { -0.5 };
        let limit = -(i64::MIN as f64);
        Amount(if units >= -limit && units < limit { units as i64 } else { i64::MIN })
    }

    /// 結果の JSON に書く数。
    pub fn to_f64(self) -> f64 {
        self.to_string().parse().unwrap_or(0.0)
    }

    pub fn abs(self) -> Amount {
        Amount(self.0.wrapping_abs())
    }

    /// 小数第 scale 位（0〜[`MAX_SCALE`]）に丸める。
    pub fn round(self, scale: u32, rounding: Rounding) -> Amount {
        let unit = 10_i64.pow(MAX_SCALE - scale);
        let (quotient, rest) = (self.0 / unit, self.0 % unit);
        let away = match rounding {
            _ if rest == 0 => false,
            Rounding::Truncate => false,
            Rounding::Floor => self.0 < 0,
            Rounding::Ceil => self.0 > 0,
            Rounding::HalfUp => rest.abs() * 2 >= unit,
            Rounding::HalfEven => rest.abs() * 2 > unit || (rest.abs() * 2 == unit && quotient % 2 != 0),
        };
        let step = if away { self.0.signum() } else { 0 };
        Amount((quotient + step).wrapping_mul(unit))
    }
}

impl Add for Amount {
    type Output = Amount;
    fn add(self, other: Amount) -> Amount {
        Amount(self.0.wrapping_add(other.0))
    }
}

impl Sub for Amount {
    type Output = Amount;
    fn sub(self, other: Amount) -> Amount {
        Amount(self.0.wrapping_sub(other.0))
    }
}

impl Sum for Amount {
    fn sum<I: Iterator<Item = Amount>>(amounts: I) -> Amount {
        amounts.fold(Amount::ZERO, Add::add)
    }
}

/// 10 進の表記。小数の末尾の 0 は書かない。
impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 0.9.19 と同じ動き：表せない大きさの数（1e300 など）は絶対値にできず、「--922337203685477.-5808」になる
        let units = self.0.wrapping_abs();
        let sign = if self.0 < 0 { "-" } else { "" };
        let digits = format!("{}.{:04}", units / ONE, units % ONE);
        write!(f, "{sign}{}", digits.trim_end_matches('0').trim_end_matches('.'))
    }
}

/// 端数処理の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    /// 四捨五入。ちょうど半分は 0 から遠い方へ
    HalfUp,
    /// 四捨五入。ちょうど半分は偶数の方へ
    HalfEven,
    /// 小さい方へ
    Floor,
    /// 大きい方へ
    Ceil,
    /// 0 の方へ
    Truncate,
}

impl Rounding {
    /// 規約に書く名前から求める。計算できない名前なら None。
    pub fn from_name(name: &str) -> Option<Rounding> {
        Some(match name {
            "half_up" => Rounding::HalfUp,
            "half_even" => Rounding::HalfEven,
            "floor" => Rounding::Floor,
            "ceil" => Rounding::Ceil,
            "truncate" => Rounding::Truncate,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_from_the_specification() {
        for (value, want) in [(0.00005, "0.0001"), (-0.00005, "-0.0001"), (0.00004, "0"), (1e6, "1000000"), (-0.01, "-0.01")] {
            assert_eq!(Amount::from_f64(value).to_string(), want, "{value}");
        }
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300] {
            assert_eq!(Amount::from_f64(value).to_string(), "--922337203685477.-5808", "{value}");
        }
    }
}
