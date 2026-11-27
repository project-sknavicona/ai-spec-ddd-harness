//! 決済：承認額は注文の税込み額と同じ（FEAT-0001）

use shop::payment::Authorization;

// AC-0001-08
#[test]
fn ac_0001_08_approved_amount_is_the_order_total() {
    // 税抜き 95 円 2 行（クーポン無し）：注文は 105 + 105 = 210 円。209 円に計算し直さない。
    assert_eq!(Authorization::approve(1, 210).amount(), 210);
}

// AC-0001-09
#[test]
fn ac_0001_09_approved_amount_with_coupon() {
    // 税抜き 95 円 2 行・割引率 10：注文は 94 + 94 = 188 円。
    assert_eq!(Authorization::approve(1, 188).amount(), 188);
}
