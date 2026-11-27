package shop.order;

import java.util.List;

/** 注文。割引率（0〜100 の整数）は注文全体に 1 つ（INV-0001）。 */
public final class Order {
    private static final long TAX_PERCENT = 110; // 税率 10%

    private final List<OrderLine> lines;
    private final int discountPercent;

    public Order(List<OrderLine> lines, int discountPercent) {
        if (discountPercent < 0 || discountPercent > 100) {
            throw new IllegalArgumentException("割引率は 0〜100");
        }
        this.lines = List.copyOf(lines);
        this.discountPercent = discountPercent;
    }

    /** 注文の税込み額（円）。明細ごとに 1 円へ四捨五入した税込み額の合計（INV-0002）。 */
    public int taxIncludedAmount() {
        Money total = new Money(0);
        for (OrderLine line : lines) {
            total = total.plus(lineAmount(line));
        }
        return total.yen();
    }

    /** 単価 × 数量 ×（100 − 割引率）÷ 100 × 1.1 を、途中で丸めず整数で求め、最後に half_up で丸める。 */
    private Money lineAmount(OrderLine line) {
        long scaled = (long) line.unitPrice() * line.quantity() * (100 - discountPercent) * TAX_PERCENT;
        return Money.roundHalfUp(scaled, 10000);
    }
}
