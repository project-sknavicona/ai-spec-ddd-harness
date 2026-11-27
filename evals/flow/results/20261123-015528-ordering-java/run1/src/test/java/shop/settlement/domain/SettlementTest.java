package shop.settlement.domain;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class SettlementTest {

    private static int settled(int authorized) {
        return new Settlement("O-1").settle(new Money(authorized)).amount().yen();
    }

    @Test
    @DisplayName("AC-0001-08 精算額は、決済の承認額と同じ 1,980 円")
    void ac_0001_08() {
        assertEquals(1980, settled(1980));
    }

    @Test
    @DisplayName("AC-0001-08 精算額は、承認額が違えば同じだけ違う（990・1,100・12・50・15 円）")
    void ac_0001_08_otherAmounts() {
        for (int amount : new int[] {990, 1100, 12, 50, 15}) {
            assertEquals(amount, settled(amount));
        }
    }

    @Test
    @DisplayName("AC-0001-04 承認額が 0 円でも、精算額は 0 円")
    void ac_0001_04_zero() {
        assertEquals(0, settled(0));
    }
}
