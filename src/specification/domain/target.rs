//! spec/strategic/quality.yaml と spec/operations.yaml：品質の目標と運用の項目。

/// quality.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Quality {
    pub format: String,
    pub goals: Vec<Target>,
}

spec_form!(Quality "quality" { format: Required, goals: Optional });

/// operations.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Operations {
    pub format: String,
    pub items: Vec<Target>,
}

spec_form!(Operations "operations" { format: Required, items: Optional });

/// 目標。品質の目標（`QLT-`）と運用の項目（`OPS-`）で、形は同じ。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Target {
    pub id: String,
    pub statement: String,
    pub status: String,
    pub measured_by: String,
    pub unit: String,
    pub threshold: Option<Threshold>,
    pub relates_to: Vec<String>,
    pub rationale: String,
}

spec_form!(Target "target" {
    id: Required, statement: Required, status: Optional, measured_by: Optional, unit: Optional, threshold: Optional,
    relates_to: Optional, rationale: Optional,
});

/// しきい値：守る範囲。値が min より小さいか、max より大きいと、外れたとみなす。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Threshold {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

spec_form!(Threshold "threshold" { min: Optional, max: Optional });

impl Threshold {
    /// 値が範囲から外れた大きさ（外れていなければ 0）。
    /// 浮動小数点の誤差（2.8 − 2 が 0.7999… になる）が結果に出ないよう、小数第 9 位に丸める。
    pub fn excess(&self, value: f64) -> f64 {
        let over = self.max.filter(|max| value > *max).map(|max| value - max);
        let under = || self.min.filter(|min| value < *min).map(|min| min - value);
        over.or_else(under).map_or(0.0, |x| (x * 1e9).round() / 1e9)
    }

    /// 人が読む書き方（例：2 秒以下、99.9%以上、1〜5）。
    pub fn text(&self, unit: &str) -> String {
        match (self.min, self.max) {
            (Some(min), Some(max)) => format!("{min}〜{}", with_unit(max, unit)),
            (Some(min), None) => format!("{}以上", with_unit(min, unit)),
            (None, Some(max)) => format!("{}以下", with_unit(max, unit)),
            (None, None) => String::new(),
        }
    }
}

/// 値に単位を付ける（2.8 秒、99.5%）。英数字や記号の単位は、間を空けない。
pub fn with_unit(value: f64, unit: &str) -> String {
    if unit.is_ascii() { format!("{value}{unit}") } else { format!("{value} {unit}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_excess_and_text() {
        let max = Threshold { min: None, max: Some(2.0) };
        assert_eq!((max.excess(2.0), max.excess(2.5), max.excess(2.8)), (0.0, 0.5, 0.8));
        assert_eq!(max.text("秒"), "2 秒以下");
        let min = Threshold { min: Some(99.9), max: None };
        assert_eq!((min.excess(99.9), min.excess(99.5)), (0.0, 0.4));
        assert_eq!(min.text("%"), "99.9%以上");
        let range = Threshold { min: Some(1.0), max: Some(5.0) };
        assert_eq!((range.excess(0.0), range.excess(3.0), range.excess(7.0)), (1.0, 0.0, 2.0));
        assert_eq!(range.text(""), "1〜5");
    }
}
