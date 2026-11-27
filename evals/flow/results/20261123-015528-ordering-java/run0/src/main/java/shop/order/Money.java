package shop.order;

/** 注文の金額（円、整数）。明細ごとに四捨五入した税込み額を足し合わせる。 */
public record Money(int yen) {
    public Money plus(Money other) {
        return new Money(Math.addExact(yen, other.yen));
    }
}
