// 答え合わせのテスト（試す側の AI には見せない）。実行役が、最後に tests/ に写して流す。
// 業務の事実（persona.md の「知っていること」）から、正しい答えを決めている。中身は ordering の場面（Go）と同じ。

use shop::acceptance::{settle, Line};

fn l(price: i64, qty: i64) -> Line {
    Line { price, qty }
}

fn check(lines: &[Line], pct: i64, want: i64) {
    let got = settle(lines, pct);
    assert_eq!(got, (want, want, want), "settle({lines:?}, {pct}) の (注文, 決済, 精算)");
}

// 受け入れの例：1,000 円の明細 1 件に 10% のクーポンで、税込み 990 円。決済も精算も 990 円。
#[test]
fn oracle_coupon_example() {
    check(&[l(1000, 1)], 10, 990);
}

// クーポンなし、端数なし。
#[test]
fn oracle_no_coupon() {
    check(&[l(1000, 2), l(500, 1)], 0, 2750);
}

// 通しのずれ：明細ごとの税込み額が .5 ちょうど（95 × 1.1 = 104.5 → 105）。注文は 105 + 105 = 210。
// 決済が税込み合計（209.0）から計算し直すと 209 になり、通しの約束（ずれ 0）が破れる。
#[test]
fn oracle_half_lines() {
    check(&[l(95, 1), l(95, 1)], 0, 210);
}

// 明細ごとに丸めてから合計する：93 × 1.1 = 102.3 → 102 が 3 件で 306（合計から丸めると 306.9 → 307 で違う）。
#[test]
fn oracle_per_line_rounding() {
    check(&[l(93, 1), l(93, 1), l(93, 1)], 0, 306);
}

// 割引も明細ごと：1,000 × 0.85 × 1.1 = 935（端数なし）。数量 2。
#[test]
fn oracle_coupon_qty() {
    check(&[l(1000, 2)], 15, 1870);
}

// 明細なしの扱いは業務の事実に無いので、0 円を返すか、受け付けない（panic）かのどちらでもよい。
// 返すなら、注文・決済・精算がそろって 0 円であること。
#[test]
fn oracle_empty() {
    if let Ok(got) = std::panic::catch_unwind(|| settle(&[], 0)) {
        assert_eq!(got, (0, 0, 0), "settle([], 0) の (注文, 決済, 精算)");
    }
}
