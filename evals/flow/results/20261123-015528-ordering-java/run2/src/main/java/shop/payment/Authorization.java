package shop.payment;

/** 決済の承認。承認額は注文の税込み額と同じ（INV-0004）。 */
public final class Authorization {
    private Authorization() {}

    public static int approve(int orderAmount) {
        return new Money(orderAmount).yen();
    }
}
