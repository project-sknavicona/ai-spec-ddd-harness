//! 注文：クーポンによる割引（FEAT-0001）

use shop::order::{Line, Order};

fn total(lines: &[(i64, i64)], percent: i64) -> i64 {
    let lines: Vec<Line> = lines.iter().map(|&(price, qty)| Line { price, qty }).collect();
    Order::new(lines, percent).total()
}

// AC-0001-01
#[test]
fn ac_0001_01_ten_percent_off_1000() {
    assert_eq!(total(&[(1000, 1)], 10), 990);
}

// AC-0001-02
#[test]
fn ac_0001_02_discount_is_not_rounded_first() {
    assert_eq!(total(&[(5, 1)], 10), 5);
}

// AC-0001-03
#[test]
fn ac_0001_03_tie_rounds_up_with_coupon() {
    assert_eq!(total(&[(50, 1)], 10), 50);
}

// AC-0001-04
#[test]
fn ac_0001_04_quantity_multiplied_before_rounding() {
    assert_eq!(total(&[(5, 3)], 10), 15);
}

// AC-0001-05
#[test]
fn ac_0001_05_rounded_per_line_then_summed() {
    assert_eq!(total(&[(95, 1), (105, 1)], 10), 198);
}

// AC-0001-06
#[test]
fn ac_0001_06_full_discount_is_zero() {
    assert_eq!(total(&[(1000, 1)], 100), 0);
}

// AC-0001-07
#[test]
fn ac_0001_07_no_coupon_is_1100() {
    assert_eq!(total(&[(1000, 1)], 0), 1100);
}

// AC-0001-12
#[test]
#[should_panic(expected = "割引率は")]
fn ac_0001_12_percent_101_is_rejected() {
    total(&[(1000, 1)], 101);
}

// AC-0001-13
#[test]
#[should_panic(expected = "割引率は")]
fn ac_0001_13_percent_minus_1_is_rejected() {
    total(&[(1000, 1)], -1);
}

// AC-0001-14
#[test]
#[should_panic(expected = "明細は")]
fn ac_0001_14_empty_order_is_rejected() {
    total(&[], 0);
}

// AC-0001-15
#[test]
#[should_panic(expected = "数量は")]
fn ac_0001_15_zero_quantity_is_rejected() {
    total(&[(1000, 0)], 0);
}

// AC-0001-16
#[test]
#[should_panic(expected = "確定した注文")]
fn ac_0001_16_coupon_cannot_change_after_confirm() {
    let mut order = Order::new(vec![Line { price: 1000, qty: 1 }], 0);
    order.confirm();
    order.apply_coupon(10);
}

// 補足（AC-0001-04 の例では見分けられない「数量の掛け算は丸めの前」）
#[test]
fn quantity_is_multiplied_before_rounding() {
    // 1 × 3 × 0.5 × 1.1 = 1.65 → 2 円（1 個ごとに丸めると 0.55 → 1 円で 3 円になり、誤り）
    assert_eq!(total(&[(1, 3)], 50), 2);
}

// 補足（REQ-0001-05：単価が負・割引率が範囲外のクーポン変更も拒否する）
#[test]
#[should_panic(expected = "単価は")]
fn negative_price_is_rejected() {
    total(&[(-1, 1)], 0);
}

#[test]
#[should_panic(expected = "割引率は")]
fn apply_coupon_out_of_range_is_rejected() {
    let mut order = Order::new(vec![Line { price: 1000, qty: 1 }], 0);
    order.apply_coupon(101);
}
