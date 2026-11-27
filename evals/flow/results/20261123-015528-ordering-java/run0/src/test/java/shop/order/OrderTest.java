package shop.order;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.List;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class OrderTest {

    private static Order draft(OrderLine... lines) {
        return new Order(List.of(lines));
    }

    @Test
    @DisplayName("AC-0001-01 1,000 円の明細に 10% のクーポンで 990 円")
    void ac_0001_01() {
        Order order = draft(new OrderLine(1000, 1));
        order.applyCoupon(10);
        assertEquals(990, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-02 割引額を先に丸めない（105 円・10% で 104 円）")
    void ac_0001_02() {
        Order order = draft(new OrderLine(105, 1));
        order.applyCoupon(10);
        assertEquals(104, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-03 ちょうど 148.5 円は四捨五入して 149 円")
    void ac_0001_03() {
        Order order = draft(new OrderLine(150, 1));
        order.applyCoupon(10);
        assertEquals(149, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-04 割引率 100% で 0 円")
    void ac_0001_04() {
        Order order = draft(new OrderLine(900, 1));
        order.applyCoupon(100);
        assertEquals(0, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-05 明細ごとに四捨五入して合計（232 円。合計だけ丸めると 231 円）")
    void ac_0001_05() {
        Order order = draft(new OrderLine(105, 1), new OrderLine(105, 1));
        assertEquals(232, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-06 数量と複数明細の合計（20% 割引で 264 円 + 440 円 = 704 円）")
    void ac_0001_06() {
        Order order = draft(new OrderLine(100, 3), new OrderLine(250, 2));
        order.applyCoupon(20);
        assertEquals(704, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-07 割引率 101% は拒まれ、税込み額は 990 円のまま")
    void ac_0001_07() {
        Order order = draft(new OrderLine(900, 1));
        assertThrows(IllegalArgumentException.class, () -> order.applyCoupon(101));
        assertEquals(990, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-08 割引率 -1% は拒まれ、税込み額は 990 円のまま")
    void ac_0001_08() {
        Order order = draft(new OrderLine(900, 1));
        assertThrows(IllegalArgumentException.class, () -> order.applyCoupon(-1));
        assertEquals(990, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-09 確定した注文へのクーポンの適用は拒まれ、税込み額は 990 円のまま")
    void ac_0001_09() {
        Order order = draft(new OrderLine(900, 1));
        order.confirm();
        assertThrows(IllegalStateException.class, () -> order.applyCoupon(10));
        assertEquals(990, order.totalWithTax());
    }

    @Test
    @DisplayName("拒まれた適用は、適用済みの割引を変えない（891 円のまま）")
    void rejectedCouponKeepsAppliedDiscount() {
        Order order = draft(new OrderLine(900, 1));
        order.applyCoupon(10);
        assertThrows(IllegalArgumentException.class, () -> order.applyCoupon(101));
        assertThrows(IllegalArgumentException.class, () -> order.applyCoupon(-1));
        assertEquals(891, order.totalWithTax());
        order.confirm();
        assertThrows(IllegalStateException.class, () -> order.applyCoupon(50));
        assertEquals(891, order.totalWithTax());
    }

    @Test
    @DisplayName("割引率 0% は有効で、税込み額は変わらない（990 円）")
    void zeroPercentIsValid() {
        Order order = draft(new OrderLine(900, 1));
        order.applyCoupon(0);
        assertEquals(990, order.totalWithTax());
    }

    @Test
    @DisplayName("AC-0001-16 適用済みの注文への 2 つ目のクーポンは拒まれ、税込み額は 891 円のまま")
    void ac_0001_16() {
        Order order = draft(new OrderLine(900, 1));
        order.applyCoupon(10);
        assertThrows(IllegalStateException.class, () -> order.applyCoupon(50));
        assertEquals(891, order.totalWithTax());
    }
}
