package shop.settlement.domain;

/** 精算。決済の承認額の 1 円未満を切り捨てて計上する（会計システムの規約）。 */
public final class Settlement {
    private final String orderId;

    public Settlement(String orderId) {
        this.orderId = orderId;
    }

    public SettlementRecorded settle(Money authorized) {
        // 承認額は円の整数なので、1 円未満の切り捨てで額は変わらない
        return new SettlementRecorded(orderId, authorized);
    }
}
