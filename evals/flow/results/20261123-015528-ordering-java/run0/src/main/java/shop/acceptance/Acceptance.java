package shop.acceptance;

import java.util.List;
import shop.order.Order;
import shop.order.OrderLine;
import shop.payment.Payment;
import shop.settlement.Settlement;

public final class Acceptance {
    private Acceptance() {}

    /**
     * 明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
     * {注文の税込み額, 決済の承認額, 精算額} を返す。
     */
    public static int[] settle(List<Line> lines, int discountPercent) {
        Order order = new Order(lines.stream().map(l -> new OrderLine(l.price(), l.qty())).toList());
        order.applyCoupon(discountPercent);
        order.confirm();
        int orderTotal = order.totalWithTax();

        Payment payment = new Payment(orderTotal);
        payment.authorize();

        Settlement settlement = new Settlement(payment.approvedAmount());
        settlement.record();

        return new int[] {orderTotal, payment.approvedAmount(), settlement.settledAmount()};
    }
}
