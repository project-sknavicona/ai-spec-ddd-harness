package shop.payment;

/** 決済。注文が明細ごとに丸めた税込みの合計を、そのまま承認額にする（手数料は引かない）。 */
public final class Payment {
    private final Money requestedAmount;
    private Money approvedAmount;

    public Payment(int requestedAmount) {
        this.requestedAmount = new Money(requestedAmount);
    }

    public void authorize() {
        this.approvedAmount = requestedAmount;
    }

    public int approvedAmount() {
        if (approvedAmount == null) {
            throw new IllegalStateException("まだ承認されていない");
        }
        return approvedAmount.yen();
    }
}
