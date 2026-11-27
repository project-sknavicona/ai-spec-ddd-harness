package shop.settlement;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class SettlementTest {
    @Test
    @DisplayName("AC-0001-09 精算額は承認額と一致する（1 円未満は切り捨て）")
    void ac_0001_09() {
        assertEquals(805, Settlement.settle(805));
        assertEquals(0, Settlement.settle(0));
    }
}
