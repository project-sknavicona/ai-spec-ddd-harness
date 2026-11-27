//! 入口（acceptance::settle）から、注文・決済・精算を通して確かめる。

use shop::acceptance::{settle, Line};

// AC-0001-08（通しの約束 E2E-0001）
#[test]
fn ac_0001_08_order_approval_and_settlement_agree() {
    let lines = [Line { price: 5, qty: 1 }, Line { price: 5, qty: 1 }];
    assert_eq!(settle(&lines, 0), (12, 12, 12));
}

// AC-0001-06（入口から通す）：承認額は注文の合計 12 円のままで、11 円にならない
#[test]
fn ac_0001_06_flow_approved_amount_is_the_order_total() {
    let lines = [Line { price: 5, qty: 1 }, Line { price: 5, qty: 1 }];
    let (order, approved, _) = settle(&lines, 0);
    assert_eq!(order, 12);
    assert_eq!(approved, 12);
}

// AC-0001-07（入口から通す）：精算額は承認額・注文の税込み額と一致する
#[test]
fn ac_0001_07_flow_settled_equals_approved_and_order_total() {
    let lines = [Line { price: 1000, qty: 1 }];
    assert_eq!(settle(&lines, 10), (990, 990, 990));
}

// AC-0001-12（入口から通す）：割引率が範囲外の注文は拒否され、額は求められない
#[test]
#[should_panic(expected = "注文は拒否されました")]
fn ac_0001_12_flow_rejects_percent_above_100() {
    settle(&[Line { price: 1000, qty: 1 }], 101);
}

// AC-0001-12（入口から通す）：割引率がマイナスのときも拒否される
#[test]
#[should_panic(expected = "注文は拒否されました")]
fn ac_0001_12_flow_rejects_negative_percent() {
    settle(&[Line { price: 1000, qty: 1 }], -1);
}

// AC-0001-13（入口から通す）
#[test]
#[should_panic(expected = "注文は拒否されました")]
fn ac_0001_13_flow_rejects_negative_price() {
    settle(&[Line { price: -1, qty: 1 }], 0);
}

// AC-0001-14（入口から通す）
#[test]
#[should_panic(expected = "注文は拒否されました")]
fn ac_0001_14_flow_rejects_zero_quantity() {
    settle(&[Line { price: 1000, qty: 0 }], 0);
}
