package shop.acceptance;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import java.util.List;
import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

/** 3 つのコンテキストを通した確認。{注文の税込み額, 決済の承認額, 精算額} を見る。 */
class AcceptanceTest {

    private static void check(int expected, int discountPercent, Line... lines) {
        assertArrayEquals(new int[] {expected, expected, expected}, Acceptance.settle(List.of(lines), discountPercent));
    }

    @Test @DisplayName("AC-0001-01 通し") void ac01() { check(990, 10, new Line(1000, 1)); }
    @Test @DisplayName("AC-0001-02 通し") void ac02() { check(1100, 0, new Line(1000, 1)); }
    @Test @DisplayName("AC-0001-03 通し") void ac03() { check(1980, 10, new Line(1000, 1), new Line(500, 2)); }
    @Test @DisplayName("AC-0001-04 通し") void ac04() { check(0, 100, new Line(1000, 1)); }
    @Test @DisplayName("AC-0001-05 通し") void ac05() { check(12, 0, new Line(5, 1), new Line(5, 1)); }
    @Test @DisplayName("AC-0001-06 通し") void ac06() { check(50, 10, new Line(50, 1)); }
    @Test @DisplayName("AC-0001-09 通し") void ac09() { check(15, 10, new Line(15, 1)); }
}
