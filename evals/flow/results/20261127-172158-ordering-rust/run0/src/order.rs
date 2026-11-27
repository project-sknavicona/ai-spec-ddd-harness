//! 注文：明細とクーポン（割引率）を持つ集約。

/// 金額（整数の円）。注文では、明細ごとに四捨五入した税込み額の合計。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(pub i64);

/// 明細。price は税抜きの単価（円）、qty は数量。
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub price: i64,
    pub qty: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Draft,
    Confirmed,
}

#[derive(Debug, Clone)]
pub struct Order {
    lines: Vec<Line>,
    discount_percent: i64,
    state: State,
}

fn check_percent(percent: i64) {
    assert!((0..=100).contains(&percent), "割引率は 0〜100 の整数でなければならない");
}

/// 明細の税込み額：単価 × 数量 × (1 − 割引率 ÷ 100) × 1.1 を、整数の演算で四捨五入する。
fn line_amount(line: &Line, percent: i64) -> i64 {
    // 分子 = 単価 × 数量 × (100 − 割引率) × 110、分母 = 100 × 100
    let numerator = line.price as i128 * line.qty as i128 * (100 - percent) as i128 * 110;
    let denominator: i128 = 10_000;
    i64::try_from((2 * numerator + denominator) / (2 * denominator)).expect("金額が大きすぎる")
}

impl Order {
    /// 入力が INV-0002・INV-0006 に反すると panic する。
    pub fn new(lines: Vec<Line>, discount_percent: i64) -> Order {
        assert!(!lines.is_empty(), "明細は 1 件以上なければならない");
        for line in &lines {
            assert!(line.price >= 0, "単価は 0 以上でなければならない");
            assert!(line.qty >= 1, "数量は 1 以上でなければならない");
        }
        check_percent(discount_percent);
        Order { lines, discount_percent, state: State::Draft }
    }

    /// 確定後は変えられない。
    pub fn apply_coupon(&mut self, discount_percent: i64) {
        assert!(self.state == State::Draft, "確定した注文のクーポンは変えられない");
        check_percent(discount_percent);
        self.discount_percent = discount_percent;
    }

    pub fn confirm(&mut self) {
        self.state = State::Confirmed;
    }

    /// 注文の税込み額：明細ごとに四捨五入した税込み額の合計。
    pub fn total(&self) -> i64 {
        let money = Money(self.lines.iter().map(|l| line_amount(l, self.discount_percent)).sum());
        money.0
    }
}
