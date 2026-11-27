package shop.settlement;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.List;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import shop.acceptance.Acceptance;
import shop.acceptance.Line;

class SettlementTest {

    @Test
    @DisplayName("AC-0001-13 1,000 円・10% 割引で、精算額は 990 円")
    void ac_0001_13() {
        int[] r = Acceptance.settle(List.of(new Line(1000, 1)), 10);
        assertEquals(990, r[2]);
    }

    @Test
    @DisplayName("AC-0001-14 105 円の明細 2 件で、精算額は 232 円")
    void ac_0001_14() {
        int[] r = Acceptance.settle(List.of(new Line(105, 1), new Line(105, 1)), 0);
        assertEquals(232, r[2]);
    }

    @Test
    @DisplayName("AC-0001-15 999 円・15% 割引で、注文・承認・精算がすべて 934 円")
    void ac_0001_15() {
        int[] r = Acceptance.settle(List.of(new Line(999, 1)), 15);
        assertEquals(934, r[0]);
        assertEquals(934, r[1]);
        assertEquals(934, r[2]);
    }

    @Test
    @DisplayName("整数の承認額は、そのまま計上される（切り捨ては何も変えない。受入基準では確かめない）")
    void recordKeepsWholeYen() {
        Settlement settlement = new Settlement(934);
        settlement.record();
        assertEquals(934, settlement.settledAmount());
    }
}
