package shop.acceptance;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.util.List;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class AcceptanceTest {
    private static void check(int expected, int discount, Line... lines) {
        assertArrayEquals(new int[] {expected, expected, expected}, Acceptance.settle(List.of(lines), discount));
    }

    @Test
    @DisplayName("AC-0001-01 AC-0001-02 AC-0001-03 AC-0001-04")
    void discounts() {
        check(990, 10, new Line(1000, 1));
        check(1100, 0, new Line(1000, 1));
        check(104, 10, new Line(105, 1));
        check(0, 100, new Line(1000, 1));
    }

    @Test
    @DisplayName("AC-0001-05 AC-0001-06 AC-0001-08 AC-0001-09")
    void rounding() {
        check(232, 0, new Line(105, 1), new Line(105, 1));
        check(6, 0, new Line(5, 1));
        check(805, 20, new Line(300, 2), new Line(105, 3));
    }

    @Test
    @DisplayName("AC-0001-07 範囲外の割引率は拒否する")
    void invalid() {
        assertThrows(IllegalArgumentException.class, () -> Acceptance.settle(List.of(new Line(1000, 1)), -1));
        assertThrows(IllegalArgumentException.class, () -> Acceptance.settle(List.of(new Line(1000, 1)), 101));
    }
}
