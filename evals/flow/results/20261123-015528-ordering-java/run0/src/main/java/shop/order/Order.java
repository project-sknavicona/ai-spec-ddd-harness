package shop.order;

import java.util.List;

/** 注文。確定の前（draft の間）にだけ、クーポンを適用できる。 */
public final class Order {
    private enum State { DRAFT, CONFIRMED }

    private final List<OrderLine> lines;
    private int discountPercent = 0;
    private boolean couponApplied = false;
    private State state = State.DRAFT;

    public Order(List<OrderLine> lines) {
        this.lines = List.copyOf(lines);
    }

    /** 有効と判定済みのクーポンの割引率（0〜100）を適用する。範囲外、または確定後は拒む。 */
    public void applyCoupon(int percent) {
        if (state != State.DRAFT) {
            throw new IllegalStateException("確定した注文には、クーポンを適用できない");
        }
        if (percent < 0 || percent > 100) {
            throw new IllegalArgumentException("割引率は 0 以上 100 以下: " + percent);
        }
        if (couponApplied) {
            throw new IllegalStateException("クーポンは 1 つの注文に 1 つだけ（併用は範囲外）");
        }
        this.discountPercent = percent;
        this.couponApplied = true;
    }

    public void confirm() {
        this.state = State.CONFIRMED;
    }

    /** 明細ごとに「単価 × 数量 × (1 − 割引率 ÷ 100) × 1.1」を 1 回だけ四捨五入した税込み額の合計。 */
    public int totalWithTax() {
        return total().yen();
    }

    public Money total() {
        Money total = new Money(0);
        for (OrderLine line : lines) {
            total = total.plus(lineWithTax(line, discountPercent));
        }
        return total;
    }

    /** 整数だけで計算する（税率 10% は ×110/100、割引は ×(100−率)/100。分母は 10,000）。 */
    private static Money lineWithTax(OrderLine line, int percent) {
        long numerator = (long) line.price() * line.qty() * (100 - percent) * 110;
        return new Money(Math.toIntExact((numerator + 5_000) / 10_000));
    }
}
