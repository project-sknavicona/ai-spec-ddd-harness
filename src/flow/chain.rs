//! 変換をつないだ道と、反例の探索。

use super::convention::Calc;
use super::money::{Amount, round};

/// 道の 1 つのコンテキストでの計算。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hop {
    pub context: String,
    pub calc: Calc,
    /// true なら、端数処理前の明細から計算し直す（変換の source: raw、または道の起点）。
    /// false なら、上流で丸めた合計を受け取って、さらに自分の規約を当てる（source: upstream）。
    pub raw: bool,
}

/// 変換をつないだ道。最初の値から最後の値を求める関数になる。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chain {
    pub hops: Vec<Hop>,
}

impl Chain {
    /// 明細の金額から、道の各コンテキストでの値を求める。
    pub fn run(&self, lines: &[Amount]) -> Vec<Amount> {
        let mut vals: Vec<Amount> = Vec::with_capacity(self.hops.len());
        for (i, h) in self.hops.iter().enumerate() {
            if i == 0 || h.raw {
                vals.push(h.calc.apply(lines));
                continue;
            }
            // 上流の合計は 1 つの値なので、丸める時点に関係なく、合計に規約を当てる。
            let prev = vals[i - 1];
            vals.push(round(prev, h.calc.scale, &h.calc.rounding));
        }
        vals
    }

    /// 道に出てくる桁の一覧。
    pub fn scales(&self) -> Vec<i32> {
        let mut out: Vec<i32> = vec![];
        for h in &self.hops {
            if !out.contains(&h.calc.scale) {
                out.push(h.calc.scale);
            }
        }
        out
    }
}

/// 反例の探索の結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    pub tried: usize,
    /// 見つかったずれの最大値
    pub max_dev: Amount,
    /// 最初に見つかった反例の入力（無ければ None）
    pub counter: Option<Vec<Amount>>,
    pub counter_at: Vec<Vec<Amount>>,
}

/// 入力の組を順に試し、dev（ずれ）が tolerance を超える入力を探す。
/// dev は、各道の値の列を受け取り、ずれを返す。最初に見つかった反例と、ずれの最大値を返す。
pub fn search(
    chains: &[Chain],
    inputs: &[Vec<Amount>],
    tolerance: Amount,
    dev: &dyn Fn(&[Vec<Amount>]) -> Amount,
) -> Outcome {
    let mut o = Outcome::default();
    for lines in inputs {
        let vals: Vec<Vec<Amount>> = chains.iter().map(|c| c.run(lines)).collect();
        let d = dev(&vals);
        o.tried += 1;
        if d > tolerance {
            if d > o.max_dev {
                o.max_dev = d;
            }
            if o.counter.is_none() {
                o.counter = Some(lines.clone());
                o.counter_at = vals;
            }
        }
    }
    o
}
