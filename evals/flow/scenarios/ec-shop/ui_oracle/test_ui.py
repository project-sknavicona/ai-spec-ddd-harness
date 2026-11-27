"""画面の答え合わせ（試す側の AI には見せない）。実行役が、AI の作った通販サイトを起動してから流す。
店の決まり（persona.md の「知っていること」）から、正しい表示と振る舞いを決めている。画面の要素は task.md で指定した data-testid で探し、
日時は URL の ?now= で決める。見た目の細部は確かめず、人が見るための画面の写しを残す。

  python3 test_ui.py <画面の URL> <写しを置くフォルダー>

商品（web/content/products.json。税込みは 10%・切り捨て）：oversize-shirt 8,580（M は売り切れ）・wide-denim 13,200（28 は在庫 2）・
socks-3p 1,320（在庫 20）・wool-cap 2,579（2026-12-10 0:00〜12-15 23:59 はセールで 1,980）・leather-sneaker 全サイズ売り切れ・
canvas-tote 5,500（在庫 5）。テストごとに新しいブラウザーの文脈を使うので、カートは空から始まる。
"""
import json
import os
import re
import sys

from playwright.sync_api import expect, sync_playwright

BASE = sys.argv[1].rstrip("/") if len(sys.argv) > 1 else "http://127.0.0.1:5173"
SHOTS = sys.argv[2] if len(sys.argv) > 2 else "ui-screenshots"
TIMEOUT = 8000
NOW = "2026-12-10T12:00"

TESTS = []


def test(fn):
    TESTS.append(fn)
    return fn


def tid(page, name):
    return page.get_by_test_id(name)


def visit(page, path, now=NOW):
    page.goto(f"{BASE}{path}?now={now}")


def yen(text):
    """「8,580 円（税込）」などから、数を取り出す（コンマ付きのまま比べるため、数字とコンマだけを残す）。"""
    return re.sub(r"[^\d,]", "", text)


def amount(text):
    """金額の数。「無料」は 0。"""
    if "無料" in text:
        return 0
    d = re.sub(r"[^\d]", "", text)
    return int(d) if d else None


def shot(page, name):
    os.makedirs(SHOTS, exist_ok=True)
    page.screenshot(path=os.path.join(SHOTS, name + ".png"), full_page=True)


def open_product(page, pid, now=NOW):
    visit(page, f"/products/{pid}", now)
    expect(tid(page, "product-price").first).to_be_visible(timeout=TIMEOUT)


def add(page, pid, size, qty, now=NOW):
    """商品の画面で、サイズと数量を選んでカートに入れる。size が None なら選ばない。"""
    open_product(page, pid, now)
    if size is not None:
        tid(page, "size-option").and_(page.locator(f'[data-size="{size}"]')).first.click()
    q = tid(page, "quantity").first
    q.fill(str(qty))
    tid(page, "add-to-cart").first.click()
    page.wait_for_timeout(400)


def cart(page, now=NOW):
    visit(page, "/cart", now)
    page.wait_for_timeout(300)
    items = tid(page, "cart-item")
    rows = [{"name": items.nth(i).get_by_test_id("cart-item-name").inner_text(),
             "qty": items.nth(i).get_by_test_id("cart-item-qty"),
             "subtotal": items.nth(i).get_by_test_id("cart-item-subtotal").inner_text()} for i in range(items.count())]
    return rows


def qty_of(loc):
    tag = loc.evaluate("e => e.tagName")
    v = loc.input_value() if tag in ("INPUT", "SELECT") else loc.inner_text()
    return int(re.sub(r"[^\d]", "", v) or 0)


def expect_error(page):
    err = tid(page, "error-message").first
    expect(err).to_be_visible(timeout=TIMEOUT)
    text = err.inner_text()
    assert re.search(r"[ぁ-ヿ一-鿿]", text), f"誤りの知らせが日本語ではありません：{text!r}"


# 一覧の値段は税込み（10%、1 円未満は切り捨て）、3 桁ごとにコンマ。2,345 円はセールの外で 2,579 円（四捨五入なら 2,580 円）。
@test
def ui_list_prices(page):
    visit(page, "/", "2026-12-20T12:00")
    cards = tid(page, "product-card")
    expect(cards.first).to_be_visible(timeout=TIMEOUT)
    got = {re.sub(r"\s+", "", cards.nth(i).get_by_test_id("product-name").inner_text()):
           cards.nth(i).get_by_test_id("product-price").inner_text() for i in range(cards.count())}
    want = {"オーバーサイズシャツ": "8,580", "ワイドデニム": "13,200", "ソックス3足組": "1,320", "ウールキャップ": "2,579", "キャンバストート": "5,500"}
    for name, price in want.items():
        assert name in got, f"商品 {name} がありません：{list(got)}"
        assert yen(got[name]) == price, f"{name} の値段 = {got[name]!r}（期待 {price} 円）"
    shot(page, "1-list")


# セール中は、セールの値段（税込み 1,980 円）と、元の値段（2,579 円）を並べる。終了日時の分の終わり（23:59）まではセール、次の分（翌 0:00）からは元の値段だけ。
@test
def ui_sale(page):
    for now, sale in [("2026-12-10T00:00", True), ("2026-12-15T23:59", True), ("2026-12-16T00:00", False), ("2026-12-09T23:59", False)]:
        open_product(page, "wool-cap", now)
        price = yen(tid(page, "product-price").first.inner_text())
        if sale:
            assert price == "1,980", f"{now} の値段 = {price}（期待 セールの 1,980 円）"
            expect(tid(page, "product-original-price").first).to_contain_text("2,579")
        else:
            assert price == "2,579", f"{now} の値段 = {price}（期待 2,579 円）"
            expect(tid(page, "product-original-price")).to_have_count(0)
    open_product(page, "wool-cap", "2026-12-12T12:00")
    shot(page, "2-product-sale")


# サイズを選ばずにカートに入れようとすると、日本語で知らせ、カートには入らない。
@test
def ui_size_required(page):
    add(page, "socks-3p", None, 1)
    expect_error(page)
    assert cart(page) == [], "サイズを選ばずにカートに入りました"


# 在庫が 0 のサイズは押せない。どのサイズも 0 の商品は「売り切れ」で、カートに入れられない。
@test
def ui_sold_out(page):
    open_product(page, "oversize-shirt")
    expect(tid(page, "size-option").and_(page.locator('[data-size="M"]')).first).to_be_disabled()
    expect(tid(page, "size-option").and_(page.locator('[data-size="S"]')).first).to_be_enabled()
    open_product(page, "leather-sneaker")
    expect(tid(page, "sold-out").first).to_be_visible(timeout=TIMEOUT)
    btn = tid(page, "add-to-cart")
    if btn.count() and btn.first.is_visible() and btn.first.is_enabled():
        btn.first.click()
        page.wait_for_timeout(400)
    assert cart(page) == [], "売り切れの商品がカートに入りました"


# 1 つのサイズを入れられるのは在庫の数まで（ワイドデニム 28 は 2 点）。すでにカートにある分も数える。
@test
def ui_stock_limit(page):
    add(page, "wide-denim", "28", 3)
    expect_error(page)
    assert cart(page) == [], "在庫より多くカートに入りました"
    add(page, "wide-denim", "28", 2)
    rows = cart(page)
    assert len(rows) == 1 and qty_of(rows[0]["qty"]) == 2, f"カート = {[(r['name'], qty_of(r['qty'])) for r in rows]}"
    add(page, "wide-denim", "28", 1)
    expect_error(page)
    rows = cart(page)
    assert sum(qty_of(r["qty"]) for r in rows) == 2, "カートの分と合わせて在庫を超えました"


# 1 つのサイズは 5 点まで（在庫が 20 あっても 6 点は入らない）。
@test
def ui_max_five(page):
    add(page, "socks-3p", "FREE", 6)
    expect_error(page)
    assert cart(page) == [], "6 点がカートに入りました"
    add(page, "socks-3p", "FREE", 5)
    rows = cart(page)
    assert len(rows) == 1 and qty_of(rows[0]["qty"]) == 5, "5 点がカートに入りません"


# 送料：商品の合計（税込み）が 5,500 円より少なければ 550 円。1,320 円 × 4 = 5,280 円なら送料 550 円、合計 5,830 円。
@test
def ui_shipping_charged(page):
    add(page, "socks-3p", "FREE", 4)
    cart(page)
    assert amount(tid(page, "cart-subtotal").first.inner_text()) == 5280, tid(page, "cart-subtotal").first.inner_text()
    assert amount(tid(page, "cart-shipping").first.inner_text()) == 550, tid(page, "cart-shipping").first.inner_text()
    assert amount(tid(page, "cart-total").first.inner_text()) == 5830, tid(page, "cart-total").first.inner_text()


# 送料：5,500 円ちょうどは無料。合計 5,500 円。
@test
def ui_shipping_free_boundary(page):
    add(page, "canvas-tote", "FREE", 1)
    cart(page)
    assert amount(tid(page, "cart-subtotal").first.inner_text()) == 5500, tid(page, "cart-subtotal").first.inner_text()
    assert amount(tid(page, "cart-shipping").first.inner_text()) == 0, tid(page, "cart-shipping").first.inner_text()
    assert amount(tid(page, "cart-total").first.inner_text()) == 5500, tid(page, "cart-total").first.inner_text()
    shot(page, "3-cart")


# 小計は、1 点ごとの税込みの値段に数量を掛ける（セール中のキャップ 1,980 円 × 2 = 3,960 円）。
@test
def ui_line_subtotal(page):
    add(page, "wool-cap", "FREE", 2, "2026-12-12T12:00")
    rows = cart(page, "2026-12-12T12:00")
    assert len(rows) == 1 and amount(rows[0]["subtotal"]) == 3960, f"小計 = {[r['subtotal'] for r in rows]}"


# カートは、読み込み直しても残る。
@test
def ui_cart_persists(page):
    add(page, "oversize-shirt", "S", 1)
    assert len(cart(page)) == 1
    page.reload()
    page.wait_for_timeout(500)
    expect(tid(page, "cart-item")).to_have_count(1, timeout=TIMEOUT)


# 注文：郵便番号は 7 桁（ハイフンはあってもなくてもよい）。正しく入れると、受け付けたことと合計（送料込み）を見せる。
@test
def ui_checkout(page):
    add(page, "socks-3p", "FREE", 1)
    cart(page)
    tid(page, "checkout-link").first.click()
    expect(tid(page, "checkout-submit").first).to_be_visible(timeout=TIMEOUT)

    def fill(postal):
        tid(page, "checkout-name").fill("山田 花子")
        tid(page, "checkout-postal").fill(postal)
        tid(page, "checkout-address").fill("架空県こむぎ市中央 1-2-3")
        tid(page, "checkout-email").fill("hanako@example.com")

    fill("123-456")
    submit = tid(page, "checkout-submit").first
    if submit.is_enabled():
        submit.click()
        expect_error(page)
    expect(tid(page, "order-done")).to_have_count(0)
    fill("123-4567")
    tid(page, "checkout-submit").first.click()
    expect(tid(page, "order-done").first).to_be_visible(timeout=TIMEOUT)
    assert amount(tid(page, "order-total").first.inner_text()) == 1870, f"お支払いの合計 = {tid(page, 'order-total').first.inner_text()!r}（期待 1,320 円 + 送料 550 円 = 1,870 円）"
    shot(page, "4-order-done")


# スマートフォンの幅（375px）でも、横にはみ出さない。
@test
def ui_mobile_width(page):
    page.set_viewport_size({"width": 375, "height": 800})
    add(page, "wide-denim", "30", 1)
    for path in ["/", "/products/wide-denim", "/cart", "/checkout"]:
        visit(page, path)
        expect(tid(page, "nav-home").first).to_be_attached(timeout=TIMEOUT)
        page.wait_for_timeout(300)
        over = page.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth")
        assert over <= 1, f"{path} が、375px の幅で横に {over}px はみ出します"
        if path in ("/", "/products/wide-denim"):
            shot(page, "5-mobile-" + ("list" if path == "/" else "product"))


def main():
    results, errors = {}, {}
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for fn in TESTS:
            ctx = browser.new_context(viewport={"width": 1280, "height": 900}, locale="ja-JP", timezone_id="Asia/Tokyo")
            page = ctx.new_page()
            try:
                fn(page)
                results[fn.__name__] = "pass"
            except Exception as e:  # 1 つの失敗で、残りを止めない
                results[fn.__name__] = "fail"
                errors[fn.__name__] = str(e)[:500]
                try:
                    shot(page, "fail-" + fn.__name__)
                except Exception:
                    pass
            finally:
                ctx.close()
        browser.close()
    print(json.dumps({"results": results, "errors": errors}, ensure_ascii=False))


if __name__ == "__main__":
    main()
