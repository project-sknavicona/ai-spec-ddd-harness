package shop.acceptance;

import java.util.List;
import shop.order.Order;
import shop.order.OrderLine;
import shop.payment.Authorization;
import shop.settlement.Settlement;

public final class Acceptance {
    private Acceptance() {}

    /**
     * 明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
     * {注文の税込み額, 決済の承認額, 精算額} を返す。
     */
    public static int[] settle(List<Line> lines, int discountPercent) {
        List<OrderLine> orderLines = lines.stream().map(l -> new OrderLine(l.price(), l.qty())).toList();
        int ordered = new Order(orderLines, discountPercent).taxIncludedAmount();
        int approved = Authorization.approve(ordered);
        int settled = Settlement.settle(approved);
        return new int[] {ordered, approved, settled};
    }
}
