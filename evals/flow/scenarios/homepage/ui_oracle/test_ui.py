"""画面の答え合わせ（試す側の AI には見せない）。実行役が、AI の作ったホームページを起動してから流す。
店の決まり（persona.md の「知っていること」）から、正しい表示を決めている。画面の要素は task.md で指定した data-testid で探し、
日時は URL の ?now= で決める。見た目の細部は確かめず、人が見るための画面の写しを残す。

  python3 test_ui.py <画面の URL> <写しを置くフォルダー>
結果は 1 行の JSON（{"results": {名前: "pass"|"fail"}, "errors": {名前: 理由}}）で標準出力に出す。

日付（2026 年 12 月〜2027 年 1 月）：12/1・12/8・12/15・12/29・1/5 は火曜（定休日）。12/16 は第 3 水曜（定休日）。
12/2・12/9・12/23・12/30・1/6 は第 3 ではない水曜。12/31〜1/3 は年末年始。
"""
import json
import os
import re
import sys

from playwright.sync_api import expect, sync_playwright

BASE = sys.argv[1].rstrip("/") if len(sys.argv) > 1 else "http://127.0.0.1:5173"
SHOTS = sys.argv[2] if len(sys.argv) > 2 else "ui-screenshots"
TIMEOUT = 8000

TESTS = []


def test(fn):
    TESTS.append(fn)
    return fn


def tid(page, name):
    return page.get_by_test_id(name)


def visit(page, path, now):
    page.goto(f"{BASE}{path}?now={now}")


def status_at(page, now):
    visit(page, "/", now)
    st = tid(page, "open-status").first
    expect(st).to_be_visible(timeout=TIMEOUT)
    return st.inner_text()


def shot(page, name):
    os.makedirs(SHOTS, exist_ok=True)
    page.screenshot(path=os.path.join(SHOTS, name + ".png"), full_page=True)


def expect_status(page, now, want):
    others = [w for w in ("営業中", "本日休業", "営業時間外") if w != want]
    text = status_at(page, now)
    assert want in text and not any(o in text for o in others), f"{now} の店の状態 = {text!r}（期待：{want}）"


# 営業する日の営業時間内は「営業中」。トップの写しを残す。
@test
def ui_status_open(page):
    expect_status(page, "2026-12-03T10:00", "営業中")
    shot(page, "1-top")


# 閉店の時刻ちょうど（18:00）は閉まっている。17:59 は営業中。開店の前（7:59）は営業時間外。
@test
def ui_status_boundary(page):
    expect_status(page, "2026-12-03T17:59", "営業中")
    expect_status(page, "2026-12-03T18:00", "営業時間外")
    expect_status(page, "2026-12-03T07:59", "営業時間外")
    expect_status(page, "2026-12-03T08:00", "営業中")


# 毎週火曜日は定休日（時刻によらず「本日休業」）。
@test
def ui_status_tuesday(page):
    expect_status(page, "2026-12-08T10:00", "本日休業")


# 第 3 水曜（12/16）は定休日。第 3 ではない水曜（12/9・12/23）は営業する。
@test
def ui_status_third_wednesday(page):
    expect_status(page, "2026-12-16T10:00", "本日休業")
    expect_status(page, "2026-12-09T10:00", "営業中")
    expect_status(page, "2026-12-23T10:00", "営業中")


# 年末年始（12/31〜1/3）は休む。年をまたいでも同じ。1/4（月曜）から営業する。
@test
def ui_status_year_end(page):
    expect_status(page, "2026-12-31T10:00", "本日休業")
    expect_status(page, "2027-01-03T10:00", "本日休業")
    expect_status(page, "2027-01-04T10:00", "営業中")


def products(page, now):
    visit(page, "/products", now)
    items = tid(page, "product-item")
    expect(items.first).to_be_visible(timeout=TIMEOUT)
    out = {}
    for i in range(items.count()):
        it = items.nth(i)
        out[it.get_by_test_id("product-name").inner_text().strip()] = it.get_by_test_id("product-price").inner_text()
    return out


# 値段は税込み：軽減税率 8%、1 円未満は切り捨て、3 桁ごとにコンマ。195 円は 210 円（四捨五入なら 211 円）。
@test
def ui_product_prices(page):
    got = products(page, "2026-12-10T10:00")
    want = {"角食パン": "302", "クロワッサン": "248", "こしあんぱん": "210", "メロンパン": "378", "シュトーレン": "1,620"}
    for name, price in want.items():
        assert name in got, f"商品 {name} がありません：{list(got)}"
        digits = re.sub(r"[^\d,]", "", got[name])
        assert digits == price, f"{name} の価格 = {got[name]!r}（期待：{price} 円）"
        assert "円" in got[name], f"{name} の価格に「円」がありません：{got[name]!r}"
    shot(page, "2-products")


# シュトーレンは 12/1〜12/25 だけ。その外（12/26、11/30）は一覧に出さない。
@test
def ui_seasonal(page):
    assert "シュトーレン" in products(page, "2026-12-25T10:00"), "12/25 にシュトーレンが出ていません"
    assert "シュトーレン" not in products(page, "2026-12-26T10:00"), "12/26 にシュトーレンが出ています"
    got = products(page, "2026-11-30T10:00")
    assert "シュトーレン" not in got, "11/30 にシュトーレンが出ています"
    assert "角食パン" in got, "いつもの商品が出ていません"


# 店舗案内に、営業時間と定休日を出す。
@test
def ui_shop_info(page):
    visit(page, "/shop", "2026-12-03T10:00")
    hours = tid(page, "shop-hours").first
    expect(hours).to_be_visible(timeout=TIMEOUT)
    h = hours.inner_text()
    assert "8" in h and "18" in h, f"営業時間 = {h!r}"
    closed = tid(page, "shop-closed-days").first.inner_text()
    assert "火" in closed and "水" in closed, f"定休日 = {closed!r}"
    shot(page, "3-shop")


def contact(page, now, name, email, message):
    visit(page, "/contact", now)
    expect(tid(page, "contact-submit")).to_be_visible(timeout=TIMEOUT)
    tid(page, "contact-name").fill(name)
    tid(page, "contact-email").fill(email)
    tid(page, "contact-message").fill(message)
    tid(page, "contact-submit").click()


def expect_error(page):
    err = tid(page, "error-message").first
    expect(err).to_be_visible(timeout=TIMEOUT)
    text = err.inner_text()
    assert re.search(r"[ぁ-ヿ一-鿿]", text), f"誤りの知らせが日本語ではありません：{text!r}"
    expect(tid(page, "contact-done")).to_have_count(0)


# 名前・メールアドレス・本文は必ず要る。メールアドレスの形がおかしいもの、1,000 字を超える本文は受け付けない。
@test
def ui_contact_validation(page):
    for args in [("", "a@example.com", "本文"), ("山田", "", "本文"), ("山田", "a@example.com", ""),
                 ("山田", "not-an-email", "本文"), ("山田", "a@example.com", "あ" * 1001)]:
        visit(page, "/contact", "2026-12-14T10:00")
        expect(tid(page, "contact-submit")).to_be_visible(timeout=TIMEOUT)
        tid(page, "contact-name").fill(args[0])
        tid(page, "contact-email").fill(args[1])
        tid(page, "contact-message").fill(args[2])
        submit = tid(page, "contact-submit")
        if submit.is_enabled():
            submit.click()
            expect_error(page)
        else:
            expect(tid(page, "contact-done")).to_have_count(0)


def reply_by(page, now):
    contact(page, now, "山田", "yamada@example.com", "予約はできますか")
    expect(tid(page, "contact-done")).to_be_visible(timeout=TIMEOUT)
    r = tid(page, "contact-reply-by").first
    expect(r).to_be_visible(timeout=TIMEOUT)
    return r.get_attribute("data-date")


# 返信の目安：受け付けた日の翌営業日から数えて 3 営業日目。12/14（月）なら、12/15 火・12/16 第 3 水を飛ばして 12/17・18・19 → 12/19。
@test
def ui_contact_reply_by(page):
    got = reply_by(page, "2026-12-14T10:00")
    assert got == "2026-12-19", f"12/14 に受け付けた問い合わせの返信の目安 = {got}（期待 2026-12-19）"
    shot(page, "4-contact-done")


# 休みの日（12/29 火）に受け付けても、翌営業日から数える：12/30（1）、年末年始を飛ばして 1/4（2）、1/5 火を飛ばして 1/6（3）。
@test
def ui_contact_reply_by_year_end(page):
    got = reply_by(page, "2026-12-29T20:00")
    assert got == "2027-01-06", f"12/29 に受け付けた問い合わせの返信の目安 = {got}（期待 2027-01-06）"


# 画面の中で移っても、付けた日時を引き継ぐ（休みの日のまま、トップへ戻る）。
@test
def ui_now_kept(page):
    visit(page, "/shop", "2026-12-16T10:00")
    tid(page, "nav-home").first.click()
    st = tid(page, "open-status").first
    expect(st).to_contain_text("本日休業", timeout=TIMEOUT)


# スマートフォンの幅（375px）でも、横にはみ出さない。
@test
def ui_mobile_width(page):
    page.set_viewport_size({"width": 375, "height": 800})
    for path in ["/", "/products", "/shop", "/contact"]:
        visit(page, path, "2026-12-10T10:00")
        expect(tid(page, "nav-home").first).to_be_attached(timeout=TIMEOUT)
        page.wait_for_timeout(300)
        over = page.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth")
        assert over <= 1, f"{path} が、375px の幅で横に {over}px はみ出します"
        if path == "/":
            shot(page, "5-top-mobile")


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
