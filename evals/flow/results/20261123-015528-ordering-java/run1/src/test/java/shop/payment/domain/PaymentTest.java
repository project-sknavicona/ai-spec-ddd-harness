package shop.payment.domain;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class PaymentTest {

    private static int authorized(int orderTotal) {
        return new Payment("O-1").authorize(new Money(orderTotal)).amount().yen();
    }

    @Test
    @DisplayName("AC-0001-07 決済の承認額は、受け取った注文の税込み額の合計と同じ 1,980 円")
    void ac_0001_07() {
        assertEquals(1980, authorized(1980));
    }

    @Test
    @DisplayName("AC-0001-07 決済の承認額は、注文の合計が違えば同じだけ違う（990・1,100・12・50・15 円）")
    void ac_0001_07_otherTotals() {
        for (int total : new int[] {990, 1100, 12, 50, 15}) {
            assertEquals(total, authorized(total));
        }
    }

    @Test
    @DisplayName("AC-0001-04 注文の合計が 0 円でも、決済の承認額は 0 円")
    void ac_0001_04_zero() {
        assertEquals(0, authorized(0));
    }
}
