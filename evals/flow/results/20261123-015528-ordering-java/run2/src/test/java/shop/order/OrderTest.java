package shop.order;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.List;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class OrderTest {
    private static int total(int discountPercent, OrderLine... lines) {
        return new Order(List.of(lines), discountPercent).taxIncludedAmount();
    }

    @Test
    @DisplayName("AC-0001-01 1,000 円・10% 割引の税込み額は 990 円")
    void ac_0001_01() {
        assertEquals(990, total(10, new OrderLine(1000, 1)));
    }

    @Test
    @DisplayName("AC-0001-02 割引率 0% なら 1,100 円")
    void ac_0001_02() {
        assertEquals(1100, total(0, new OrderLine(1000, 1)));
    }

    @Test
    @DisplayName("AC-0001-03 割引後の額を途中で丸めず 104 円")
    void ac_0001_03() {
        assertEquals(104, total(10, new OrderLine(105, 1)));
    }

    @Test
    @DisplayName("AC-0001-04 割引率 100% なら 0 円")
    void ac_0001_04() {
        assertEquals(0, total(100, new OrderLine(1000, 1)));
    }

    @Test
    @DisplayName("AC-0001-05 明細ごとに四捨五入して合計する（232 円、231 円ではない）")
    void ac_0001_05() {
        assertEquals(232, total(0, new OrderLine(105, 1), new OrderLine(105, 1)));
    }

    @Test
    @DisplayName("AC-0001-06 0.5 円は切り上げる")
    void ac_0001_06() {
        assertEquals(6, total(0, new OrderLine(5, 1)));
    }

    @Test
    @DisplayName("AC-0001-07 範囲外の割引率は拒否する")
    void ac_0001_07() {
        List<OrderLine> lines = List.of(new OrderLine(1000, 1));
        assertThrows(IllegalArgumentException.class, () -> new Order(lines, -1));
        assertThrows(IllegalArgumentException.class, () -> new Order(lines, 101));
    }

    @Test
    @DisplayName("AC-0001-08 複数の明細で、明細ごとの四捨五入の合計になる")
    void ac_0001_08() {
        assertEquals(232, total(0, new OrderLine(105, 1), new OrderLine(105, 1)));
    }

    @Test
    @DisplayName("割引ありの複数明細（528 円 + 277.2→277 円）で 805 円（AC-0001-09 の前提の額）")
    void discountedMultipleLines() {
        assertEquals(805, total(20, new OrderLine(300, 2), new OrderLine(105, 3)));
    }

    @Test
    @DisplayName("0.5 円に満たない端数は切り捨てる（4 円の税込み額 4.4 円は 4 円）")
    void belowHalfRoundsDown() {
        assertEquals(4, total(0, new OrderLine(4, 1)));
    }

    @Test
    @DisplayName("単価・数量は 1 以上（INV-0006）")
    void lineBounds() {
        assertThrows(IllegalArgumentException.class, () -> new OrderLine(0, 1));
        assertThrows(IllegalArgumentException.class, () -> new OrderLine(100, 0));
    }
}
