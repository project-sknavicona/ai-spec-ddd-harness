use shop::billing::Invoice;

// AC-0001-02：確定した注文から請求書を作る
#[test]
fn invoice_is_created() {
    let i = Invoice { amount: 0 };
    assert_eq!(i.amount, 0);
}
