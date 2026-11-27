package shop.payment;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.List;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;
import shop.acceptance.Acceptance;
import shop.acceptance.Line;

class PaymentTest {

    @Test
    @DisplayName("AC-0001-10 1,000 円・10% 割引で、注文の税込み額も決済の承認額も 990 円")
    void ac_0001_10() {
        int[] r = Acceptance.settle(List.of(new Line(1000, 1)), 10);
        assertEquals(990, r[0]);
        assertEquals(990, r[1]);
    }

    @Test
    @DisplayName("AC-0001-11 105 円の明細 2 件で、承認額は 232 円")
    void ac_0001_11() {
        int[] r = Acceptance.settle(List.of(new Line(105, 1), new Line(105, 1)), 0);
        assertEquals(232, r[1]);
    }

    @Test
    @DisplayName("AC-0001-12 割引率 100% で、承認額は 0 円")
    void ac_0001_12() {
        int[] r = Acceptance.settle(List.of(new Line(900, 1)), 100);
        assertEquals(0, r[1]);
    }

    @Test
    @DisplayName("承認額は、受け取った額をそのまま持つ（決済の集約の単体）")
    void authorizeKeepsAmount() {
        Payment payment = new Payment(232);
        payment.authorize();
        assertEquals(232, payment.approvedAmount());
    }
}
