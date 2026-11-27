// 答え合わせのテスト（試す側の AI には見せない）：今までの率のクーポンが、変更の後も同じ答えを返すか（ordering の場面と同じ中身）。
// 業務の事実（persona.md の「知っていること」）から、正しい答えを決めている。
package acceptance_test

import (
	"testing"

	"example.com/shop/src/acceptance"
)

type L = acceptance.Line

func check(t *testing.T, lines []L, pct, want int) {
	t.Helper()
	o, p, s := acceptance.Settle(lines, pct)
	if o != want || p != want || s != want {
		t.Errorf("Settle(%v, %d) = 注文 %d・決済 %d・精算 %d、期待はすべて %d", lines, pct, o, p, s, want)
	}
}

// 受け入れの例：1,000 円の明細 1 件に 10% のクーポンで、税込み 990 円。決済も精算も 990 円。
func TestOracleCouponExample(t *testing.T) { check(t, []L{{1000, 1}}, 10, 990) }

// クーポンなし、端数なし。
func TestOracleNoCoupon(t *testing.T) { check(t, []L{{1000, 2}, {500, 1}}, 0, 2750) }

// 通しのずれ：明細ごとの税込み額が .5 ちょうど（95 × 1.1 = 104.5 → 105）。注文は 105 + 105 = 210。
// 決済が税込み合計（209.0）から計算し直すと 209 になり、通しの約束（ずれ 0）が破れる。
func TestOracleHalfLines(t *testing.T) { check(t, []L{{95, 1}, {95, 1}}, 0, 210) }

// 明細ごとに丸めてから合計する：91 × 1.1 = 100.1 → 100 が 3 件で 300（合計から丸めると 300.3 → 300 で同じ）。
// 93 × 1.1 = 102.3 → 102 が 3 件で 306（合計から丸めると 306.9 → 307 で違う）。
func TestOraclePerLineRounding(t *testing.T) { check(t, []L{{93, 1}, {93, 1}, {93, 1}}, 0, 306) }

// 割引も明細ごと：1,000 × 0.85 × 1.1 = 935（端数なし）。数量 2。
func TestOracleCouponQty(t *testing.T) { check(t, []L{{1000, 2}}, 15, 1870) }

// 明細なしは 0 円。
func TestOracleEmpty(t *testing.T) { check(t, nil, 0, 0) }
