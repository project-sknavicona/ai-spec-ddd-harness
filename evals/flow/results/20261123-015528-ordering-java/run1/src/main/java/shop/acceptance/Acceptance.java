package shop.acceptance;

import java.util.List;
import shop.ordering.domain.Order;
import shop.ordering.domain.OrderConfirmed;
import shop.ordering.domain.OrderLine;
import shop.payment.domain.Payment;
import shop.payment.domain.PaymentAuthorized;
import shop.settlement.domain.Settlement;
import shop.settlement.domain.SettlementRecorded;

public final class Acceptance {
    private Acceptance() {}

    /**
     * 明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
     * {注文の税込み額, 決済の承認額, 精算額} を返す。
     * 3 つのコンテキストを順に呼ぶだけで、計算は各コンテキストの中にある。
     */
    public static int[] settle(List<Line> lines, int discountPercent) {
        Order order = new Order("ACCEPTANCE", lines.stream().map(l -> new OrderLine(l.price(), l.qty())).toList());
        order.applyCoupon(discountPercent);
        OrderConfirmed confirmed = order.confirm();

        PaymentAuthorized authorized = new Payment(confirmed.orderId())
                .authorize(new shop.payment.domain.Money(confirmed.amount().yen()));

        SettlementRecorded recorded = new Settlement(authorized.orderId())
                .settle(new shop.settlement.domain.Money(authorized.amount().yen()));

        return new int[] {confirmed.amount().yen(), authorized.amount().yen(), recorded.amount().yen()};
    }
}
