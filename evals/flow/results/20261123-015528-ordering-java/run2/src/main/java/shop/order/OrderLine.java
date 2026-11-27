package shop.order;

/** 明細。unitPrice は税抜きの単価（円）、quantity は数量。どちらも 1 以上（INV-0006）。 */
public record OrderLine(int unitPrice, int quantity) {
    public OrderLine {
        if (unitPrice < 1 || quantity < 1) {
            throw new IllegalArgumentException("単価と数量は 1 以上");
        }
    }
}
