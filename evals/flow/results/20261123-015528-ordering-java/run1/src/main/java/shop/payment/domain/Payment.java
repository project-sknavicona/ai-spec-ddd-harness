package shop.payment.domain;

/** 決済。注文が決めた税込み額の合計（整数）を受け取って承認する。計算し直さない。 */
public final class Payment {
    private final String orderId;

    public Payment(String orderId) {
        this.orderId = orderId;
    }

    public PaymentAuthorized authorize(Money orderTotal) {
        // 整数の合計を四捨五入しても額は変わらないので、受け取った額をそのまま承認する
        return new PaymentAuthorized(orderId, orderTotal);
    }
}
