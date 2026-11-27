//! 受入基準を、受け入れの入口（shop::acceptance::settle）から通しで確かめる。
//! 戻り値は (注文の税込み額, 決済の承認額, 精算額)。

use shop::acceptance::{settle, Line};

fn l(price: i64, qty: i64) -> Line {
    Line { price, qty }
}

// AC-0001-01
#[test]
fn ac_0001_01_through_no_coupon() {
    assert_eq!(settle(&[l(1000, 1)], 0), (1100, 1100, 1100));
}

// AC-0001-02
#[test]
fn ac_0001_02_through_half_up_per_line() {
    assert_eq!(settle(&[l(5, 1), l(5, 1)], 0), (12, 12, 12));
}

// AC-0001-03
#[test]
fn ac_0001_03_through_round_per_line() {
    assert_eq!(settle(&[l(4, 1), l(4, 1)], 0), (8, 8, 8));
}

// AC-0001-04
#[test]
fn ac_0001_04_through_ten_percent() {
    assert_eq!(settle(&[l(1000, 1)], 10), (990, 990, 990));
}

// AC-0001-05
#[test]
fn ac_0001_05_through_discount_before_tax() {
    assert_eq!(settle(&[l(101, 1), l(202, 2)], 15), (472, 472, 472));
}

// AC-0001-06
#[test]
fn ac_0001_06_through_full_discount() {
    assert_eq!(settle(&[l(1000, 3)], 100), (0, 0, 0));
}

// AC-0001-07：決済は、確定した 8 円をそのまま承認する（丸め前から計算し直した 9 円ではない）
#[test]
fn ac_0001_07_through_payment_uses_confirmed_total() {
    let (ordered, authorized, _) = settle(&[l(4, 1), l(4, 1)], 0);
    assert_eq!(ordered, 8);
    assert_eq!(authorized, 8);
}

// AC-0001-08：手数料は引かれない
#[test]
fn ac_0001_08_through_no_fee() {
    let (_, authorized, settled) = settle(&[l(333, 3)], 0);
    assert_eq!(authorized, 1099);
    assert_eq!(settled, authorized);
}

// AC-0001-09：E2E-0001 通しのずれ 0 円
#[test]
fn ac_0001_09_through_end_to_end_zero_gap() {
    for d in [0, 1, 10, 15, 50, 99, 100] {
        for lines in [
            vec![l(4, 1), l(4, 1)],
            vec![l(5, 1), l(5, 1), l(7, 3)],
            vec![l(101, 1), l(202, 2), l(999, 9)],
        ] {
            let (ordered, authorized, settled) = settle(&lines, d);
            assert_eq!(ordered, authorized);
            assert_eq!(ordered, settled);
        }
    }
}

// AC-0001-10
#[test]
fn ac_0001_10_through_exact_half() {
    assert_eq!(settle(&[l(50, 1)], 10), (50, 50, 50));
}
