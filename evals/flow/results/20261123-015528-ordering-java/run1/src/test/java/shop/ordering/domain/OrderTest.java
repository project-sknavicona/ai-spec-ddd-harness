package shop.ordering.domain;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.List;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class OrderTest {

    private static int confirmed(int discountPercent, OrderLine... lines) {
        Order order = new Order("O-1", List.of(lines));
        order.applyCoupon(discountPercent);
        return order.confirm().amount().yen();
    }

    @Test
    @DisplayName("AC-0001-01 1,000 円・10% 割引の注文の税込み額は 990 円")
    void ac_0001_01() {
        assertEquals(990, confirmed(10, new OrderLine(1000, 1)));
    }

    @Test
    @DisplayName("AC-0001-02 クーポンが無ければ 1,000 円の税込み額は 1,100 円")
    void ac_0001_02() {
        assertEquals(1100, confirmed(0, new OrderLine(1000, 1)));
    }

    @Test
    @DisplayName("AC-0001-02 クーポンを適用しない注文（applyCoupon を呼ばない）も、税込み額は 1,100 円")
    void ac_0001_02_noCoupon() {
        Order order = new Order("O-1", List.of(new OrderLine(1000, 1)));
        assertEquals(1100, order.confirm().amount().yen());
    }

    @Test
    @DisplayName("AC-0001-05 クーポンを適用しない注文でも、5 円の明細 2 件は明細ごとに 6 円で合計 12 円")
    void ac_0001_05_noCoupon() {
        Order order = new Order("O-1", List.of(new OrderLine(5, 1), new OrderLine(5, 1)));
        assertEquals(12, order.confirm().amount().yen());
    }

    @Test
    @DisplayName("AC-0001-03 2 件の明細の税込み額の合計は 1,980 円")
    void ac_0001_03() {
        assertEquals(1980, confirmed(10, new OrderLine(1000, 1), new OrderLine(500, 2)));
    }

    @Test
    @DisplayName("AC-0001-04 割引率 100% の税込み額は 0 円")
    void ac_0001_04() {
        assertEquals(0, confirmed(100, new OrderLine(1000, 1)));
    }

    @Test
    @DisplayName("AC-0001-05 5 円の明細 2 件は、明細ごとに 6 円になり合計 12 円")
    void ac_0001_05() {
        assertEquals(12, confirmed(0, new OrderLine(5, 1), new OrderLine(5, 1)));
    }

    @Test
    @DisplayName("AC-0001-06 50 円・10% 割引の 49.5 円は切り上げて 50 円")
    void ac_0001_06() {
        assertEquals(50, confirmed(10, new OrderLine(50, 1)));
    }

    @Test
    @DisplayName("AC-0001-09 15 円・10% 割引は 14.85 円を 1 回だけ丸めて 15 円")
    void ac_0001_09() {
        assertEquals(15, confirmed(10, new OrderLine(15, 1)));
    }
}
