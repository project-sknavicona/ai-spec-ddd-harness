package shop.settlement;

/** 精算。承認額は 1 円単位の整数なので、1 円未満の切り捨ては値を変えない（INV-0005）。 */
public final class Settlement {
    private Settlement() {}

    public static int settle(int approvedAmount) {
        return Money.floorOf(approvedAmount, 1).yen();
    }
}
