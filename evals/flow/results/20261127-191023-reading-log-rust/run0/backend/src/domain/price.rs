//! 価格（値オブジェクト）：日本円の整数で、0 以上 1 億以下（INV-0004）。

pub const MAX_YEN: i64 = 100_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price(i64);

impl Price {
    pub fn new(yen: i64) -> Result<Price, &'static str> {
        if yen < 0 {
            return Err("価格は 0 円以上の整数で入力してください");
        }
        if yen > MAX_YEN {
            return Err("価格は 1 億円以下で入力してください");
        }
        Ok(Price(yen))
    }

    pub fn yen(&self) -> i64 {
        self.0
    }
}
