package shop.settlement;

/** 精算。決済の承認額を計上する。承認額は円の整数なので、1 円未満の切り捨ては何も変えず、実装していない（ADR-0001）。 */
public final class Settlement {
    private final Money approvedAmount;
    private Money settledAmount;

    public Settlement(int approvedAmount) {
        this.approvedAmount = new Money(approvedAmount);
    }

    public void record() {
        this.settledAmount = approvedAmount;
    }

    public int settledAmount() {
        if (settledAmount == null) {
            throw new IllegalStateException("まだ計上されていない");
        }
        return settledAmount.yen();
    }
}
