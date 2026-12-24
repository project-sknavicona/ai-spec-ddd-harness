//! 変換を順に適用する経路の計算と、反例の探索。

use super::amount::Amount;
use super::convention::RoundingRule;

/// 経路の中の、コンテキスト 1 つでの計算。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteStep {
    pub rule: RoundingRule,
    /// 丸める前の明細から計算し直すか（変換の source が raw）。そうでなければ、上流で丸めた合計をもう一度丸める。
    /// 経路の始めは、どちらでも明細から計算する
    pub from_lines: bool,
}

/// 計算できる経路。始めのコンテキストから順に並ぶ。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Route {
    pub steps: Vec<RouteStep>,
}

impl Route {
    /// 明細から、経路のコンテキストごとの値を求める。
    pub fn values(&self, lines: &[Amount]) -> Vec<Amount> {
        let mut values: Vec<Amount> = Vec::with_capacity(self.steps.len());
        for step in &self.steps {
            values.push(match values.last() {
                Some(upstream) if !step.from_lines => step.rule.round(*upstream),
                _ => step.rule.total(lines),
            });
        }
        values
    }
}

/// 反例：ずれが許容差を超えた入力と、そのときの経路ごとの値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counterexample {
    pub lines: Vec<Amount>,
    /// 経路ごとの、コンテキストごとの値
    pub values: Vec<Vec<Amount>>,
    /// 試したすべての入力の中での、ずれの最大
    pub max_gap: Amount,
}

/// 入力をすべて試し、ずれが許容差を超える最初の入力を返す。無ければ None。
/// gap は、経路ごとの値からずれを求める。
pub fn find_counterexample(routes: &[Route], inputs: &[Vec<Amount>], tolerance: Amount, gap: impl Fn(&[Vec<Amount>]) -> Amount) -> Option<Counterexample> {
    let mut first: Option<Counterexample> = None;
    // 許容差が負のときも、最大は 0 から数える（0.9.19 と同じ）
    let mut max_gap = Amount::ZERO;
    for lines in inputs {
        let values: Vec<Vec<Amount>> = routes.iter().map(|route| route.values(lines)).collect();
        let found = gap(&values);
        if found > tolerance {
            max_gap = max_gap.max(found);
            first.get_or_insert_with(|| Counterexample { lines: lines.clone(), values, max_gap });
        }
    }
    first.map(|found| Counterexample { max_gap, ..found })
}
