package shop.settlement;

/** 金額（円・整数）。settlement では合計の 1 円未満を切り捨てる（floor・per_total）。 */
public record Money(int yen) {
    public static Money floorOf(long numerator, long denominator) {
        return new Money((int) Math.floorDiv(numerator, denominator));
    }
}
