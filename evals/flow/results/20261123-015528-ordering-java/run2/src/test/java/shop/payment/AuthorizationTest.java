package shop.payment;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class AuthorizationTest {
    @Test
    @DisplayName("AC-0001-08 承認額は注文の税込み額と同じ")
    void ac_0001_08() {
        assertEquals(232, Authorization.approve(232));
        assertEquals(805, Authorization.approve(805));
    }
}
