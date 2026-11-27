//! 精算：精算額は決済の承認額と同じ（FEAT-0001）

use shop::settlement::Settlement;

// AC-0001-10
#[test]
fn ac_0001_10_settles_the_approved_amount() {
    assert_eq!(Settlement::settle(1, 210).amount(), 210);
}

// AC-0001-11
#[test]
fn ac_0001_11_settles_the_approved_amount_with_coupon() {
    assert_eq!(Settlement::settle(1, 990).amount(), 990);
}
