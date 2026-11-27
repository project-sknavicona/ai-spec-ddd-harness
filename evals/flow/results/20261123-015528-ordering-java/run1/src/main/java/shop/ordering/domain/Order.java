package shop.ordering.domain;

import java.util.List;

/** 注文。明細と割引率から、税込み額を求めて確定する。 */
public final class Order {
    private static final long TAX_PERCENT_TOTAL = 110; // 税率 10%（1.1 倍）

    private final String id;
    private final List<OrderLine> lines;
    private int discountPercent;

    public Order(String id, List<OrderLine> lines) {
        this.id = id;
        this.lines = List.copyOf(lines);
    }

    /** クーポンの割引率（パーセント）を適用する。確定の前に呼ぶ。 */
    public void applyCoupon(int percent) {
        this.discountPercent = percent;
    }

    /** 確定して、注文の税込み額の合計を持つイベントを返す。 */
    public OrderConfirmed confirm() {
        int total = 0;
        for (OrderLine line : lines) {
            total += taxIncluded(line);
        }
        return new OrderConfirmed(id, new Money(total));
    }

    /** 明細 1 件の「単価 × 数量 ×（1 − 割引率）× 1.1」を、1 回だけ四捨五入（0.5 は切り上げ）した額。 */
    private long taxIncluded(OrderLine line) {
        // 十進の正確な値：分子 / 10000（割引は /100、税は 110/100）
        long numerator = (long) line.price() * line.qty() * (100 - discountPercent) * TAX_PERCENT_TOTAL;
        return Math.floorDiv(numerator * 2 + 10000, 20000);
    }
}
