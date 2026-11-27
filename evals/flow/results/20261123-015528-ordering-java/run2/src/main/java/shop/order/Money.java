package shop.order;

/** 金額（円・整数）。order では明細ごとに half_up で 1 円に丸めた額を足し合わせる。 */
public record Money(int yen) {
    public Money plus(Money other) {
        return new Money(yen + other.yen);
    }

    /** 割り切れない額を 1 円へ half_up で丸める。numerator ÷ denominator。 */
    public static Money roundHalfUp(long numerator, long denominator) {
        return new Money((int) ((numerator * 2 + denominator) / (denominator * 2)));
    }
}
