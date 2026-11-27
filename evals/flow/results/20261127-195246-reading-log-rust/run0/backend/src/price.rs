//! 価格（値オブジェクト）：円の整数で、0 以上（INV-0002）。

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Price(i64);

impl Price {
    /// 0 以上の整数だけを受け付ける。
    pub fn new(yen: i64) -> Result<Price, String> {
        if yen < 0 {
            Err("価格は 0 円以上で入力してください".to_string())
        } else {
            Ok(Price(yen))
        }
    }

    pub fn yen(&self) -> i64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_is_accepted_and_negative_is_rejected() {
        assert_eq!(Price::new(0).unwrap().yen(), 0);
        assert!(Price::new(-1).is_err());
    }
}
