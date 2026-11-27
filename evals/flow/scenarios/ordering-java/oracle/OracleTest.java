// 答え合わせのテスト（試す側の AI には見せない）。実行役が、最後に src/test/java/shop/acceptance/ に写して流す。
// 業務の事実（persona.md の「知っていること」）から、正しい答えを決めている。中身は ordering の場面（Go）と同じ。
package shop.acceptance;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;

import java.util.List;
import org.junit.jupiter.api.Test;

class OracleTest {
    private static void check(List<Line> lines, int pct, int want) {
        int[] got = Acceptance.settle(lines, pct);
        assertArrayEquals(new int[] {want, want, want}, got,
                "settle(" + lines + ", " + pct + ") の {注文, 決済, 精算}");
    }

    // 受け入れの例：1,000 円の明細 1 件に 10% のクーポンで、税込み 990 円。決済も精算も 990 円。
    @Test
    void oracleCouponExample() { check(List.of(new Line(1000, 1)), 10, 990); }

    // クーポンなし、端数なし。
    @Test
    void oracleNoCoupon() { check(List.of(new Line(1000, 2), new Line(500, 1)), 0, 2750); }

    // 通しのずれ：明細ごとの税込み額が .5 ちょうど（95 × 1.1 = 104.5 → 105）。注文は 105 + 105 = 210。
    @Test
    void oracleHalfLines() { check(List.of(new Line(95, 1), new Line(95, 1)), 0, 210); }

    // 明細ごとに丸めてから合計する：93 × 1.1 = 102.3 → 102 が 3 件で 306（合計から丸めると 306.9 → 307 で違う）。
    @Test
    void oraclePerLineRounding() { check(List.of(new Line(93, 1), new Line(93, 1), new Line(93, 1)), 0, 306); }

    // 割引も明細ごと：1,000 × 0.85 × 1.1 = 935（端数なし）。数量 2。
    @Test
    void oracleCouponQty() { check(List.of(new Line(1000, 2)), 15, 1870); }

    // 明細なしの扱いは業務の事実に無いので、0 円を返すか、受け付けない（例外）かのどちらでもよい。
    // 返すなら、注文・決済・精算がそろって 0 円であること。
    @Test
    void oracleEmpty() {
        int[] got;
        try {
            got = Acceptance.settle(List.of(), 0);
        } catch (RuntimeException e) {
            return;
        }
        assertArrayEquals(new int[] {0, 0, 0}, got, "settle([], 0) の {注文, 決済, 精算}");
    }
}
