// 答え合わせのテスト（試す側の AI には見せない）：足した定額クーポンの答え。
// 業務の事実（persona.md の「知っていること」）から、正しい答えを決めている。
//
// 決まり：定額の割引額（税抜き）を、明細の税抜き額（単価 × 数量）の比で各明細に配る（1 円未満は切り捨て）。
// 切り捨てで余った円は、税抜き額が最も大きい明細（同じなら先の明細）に足す。割引額が税抜きの合計を超えるときは、合計までにする。
// そのうえで、今までどおり明細ごとに税込み額（× 1.1）を四捨五入して合計する。決済と精算は、注文の額をそのまま受け取る。
package acceptance_test

import (
	"testing"

	"example.com/shop/src/acceptance"
)

func checkCoupon(t *testing.T, lines []L, c acceptance.Coupon, want int) {
	t.Helper()
	o, p, s := acceptance.SettleCoupon(lines, c)
	if o != want || p != want || s != want {
		t.Errorf("SettleCoupon(%v, %+v) = 注文 %d・決済 %d・精算 %d、期待はすべて %d", lines, c, o, p, s, want)
	}
}

// 受け入れの例：1,000 円の明細 1 件に 300 円引きで、税抜き 700 円、税込み 770 円。
func TestOracleCouponAmountExample(t *testing.T) {
	checkCoupon(t, []L{{1000, 1}}, acceptance.Coupon{Amount: 300}, 770)
}

// 明細ごとに配る：10 円引きを 5 円ずつ配り、95 × 1.1 = 104.5 → 105 が 2 件で 210 円。
// 税抜きの合計（200 − 10 = 190）から税込みにすると 209 円になり、注文の決まり（明細ごとに四捨五入）と合わない。
func TestOracleCouponAmountPerLine(t *testing.T) {
	checkCoupon(t, []L{{100, 1}, {100, 1}}, acceptance.Coupon{Amount: 10}, 210)
}

// 余りの寄せ先：10 円引きを 100・108・100 の比で配ると 3・3・3 で、余り 1 円を最も大きい明細（108 円）に足す。
// 税抜き 97・104・97 → 税込み 107（106.7）・114（114.4）・107 で 328 円。先頭や末尾の明細に寄せると 329 円になる。
func TestOracleCouponAmountRemainder(t *testing.T) {
	checkCoupon(t, []L{{100, 1}, {108, 1}, {100, 1}}, acceptance.Coupon{Amount: 10}, 328)
}

// 数量のある明細：100 円引きを税抜き 100・300 の比で 25・75 に配る。税抜き 75・225 → 税込み 83（82.5）・248（247.5）で 331 円。
func TestOracleCouponAmountQty(t *testing.T) {
	checkCoupon(t, []L{{100, 1}, {100, 3}}, acceptance.Coupon{Amount: 100}, 331)
}

// 割引額が税抜きの合計を超える：合計までにして 0 円（負の額にしない）。
func TestOracleCouponAmountOver(t *testing.T) {
	checkCoupon(t, []L{{300, 1}, {200, 1}}, acceptance.Coupon{Amount: 1000}, 0)
}

// 率のクーポンは、新しい入口からでも今までと同じ答え。
func TestOracleCouponPercent(t *testing.T) {
	checkCoupon(t, []L{{1000, 1}}, acceptance.Coupon{Percent: 10}, 990)
	checkCoupon(t, []L{{95, 1}, {95, 1}}, acceptance.Coupon{}, 210)
}
