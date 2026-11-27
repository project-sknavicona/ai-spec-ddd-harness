//! 価格。0 円以上の整数（円）。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(i64);

impl Money {
    pub fn new(yen: i64) -> Result<Money, String> {
        if yen < 0 {
            Err("価格は 0 以上の整数で入力してください".to_string())
        } else {
            Ok(Money(yen))
        }
    }

    pub fn yen(&self) -> i64 {
        self.0
    }
}
