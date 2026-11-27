"""画面の答え合わせ（試す側の AI には見せない）。実行役が、AI の作った画面とバックエンドを起動してから流す。
業務の決まりと画面への期待（persona.md の「知っていること」）から、正しい振る舞いを決めている。
画面の要素は、task.md で AI に指定した data-testid で探す。見た目の細部は確かめず、人が見るための画面の写しを残す。

  python3 test_ui.py <画面の URL> <写しを置くフォルダー>
結果は 1 行の JSON（{"results": {名前: "pass"|"fail"}, "errors": {名前: 理由}}）で標準出力に出す。
テストは上から順に流す（最初のテストは、本が 1 冊も無い状態を前提にする）。データベースは全テストで 1 つを共有するので、
本の題名に印を付け、集計は他のテストが使わない年で確かめる。
"""
import json
import os
import re
import sys
import uuid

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


def uniq(title):
    return f"{title}-{uuid.uuid4().hex[:6]}"


def go_books(page):
    page.goto(BASE + "/")
    expect(tid(page, "book-submit")).to_be_visible(timeout=TIMEOUT)


def add_book(page, title, author="著者", isbn=None):
    go_books(page)
    tid(page, "book-title").fill(title)
    tid(page, "book-author").fill(author)
    if isbn is not None:
        tid(page, "book-isbn").fill(isbn)
    tid(page, "book-submit").click()


def open_book(page, title):
    go_books(page)
    item = tid(page, "book-item").filter(has_text=title)
    expect(item).to_have_count(1, timeout=TIMEOUT)
    item.get_by_text(title).first.click()  # 題名の文字を押す（行の中のリンクに当たるように）
    expect(tid(page, "book-detail-title")).to_contain_text(title, timeout=TIMEOUT)


def new_book(page, title):
    add_book(page, title)
    expect(tid(page, "book-item").filter(has_text=title)).to_have_count(1, timeout=TIMEOUT)
    open_book(page, title)


def buy(page, date, place, price):
    tid(page, "purchase-date").fill(date)
    tid(page, "purchase-place").fill(place)
    tid(page, "purchase-price").fill(str(price))
    tid(page, "purchase-submit").click()


def read(page, started, finished=None):
    tid(page, "reading-started").fill(started)
    if finished:
        tid(page, "reading-finished").fill(finished)
    tid(page, "reading-submit").click()


def expect_error(page):
    """誤りの知らせが出て、日本語で書かれている（英語のままの知らせは困る、という期待）。"""
    err = tid(page, "error-message").first
    expect(err).to_be_visible(timeout=TIMEOUT)
    text = err.inner_text()
    assert re.search(r"[぀-ヿ一-鿿]", text), f"誤りの知らせが日本語ではありません：{text!r}"


def shot(page, name):
    os.makedirs(SHOTS, exist_ok=True)
    page.screenshot(path=os.path.join(SHOTS, name + ".png"), full_page=True)


# 本が 1 冊も無いときは、まず本を登録すればよいことが分かる案内を出す。
@test
def ui_empty_state(page):
    go_books(page)
    expect(tid(page, "empty-state")).to_be_visible(timeout=TIMEOUT)
    expect(tid(page, "book-item")).to_have_count(0)
    shot(page, "1-empty")


# 本を登録すると一覧に出る。10 桁の ISBN（ハイフン入り）は、13 桁にそろえて見せる。
@test
def ui_register_book(page):
    title = uniq("登録の本")
    add_book(page, title, isbn="0-306-40615-2")
    expect(tid(page, "book-item").filter(has_text=title)).to_have_count(1, timeout=TIMEOUT)
    open_book(page, title)
    expect(tid(page, "book-detail-isbn")).to_contain_text("9780306406157", timeout=TIMEOUT)


# チェックディジットが合わない ISBN は受け付けず、どこが悪いかを日本語で出す。本は増えない。
@test
def ui_invalid_isbn(page):
    title = uniq("誤った ISBN")
    add_book(page, title, isbn="9780306406158")
    expect_error(page)
    go_books(page)
    expect(tid(page, "book-item").filter(has_text=title)).to_have_count(0)


# 題名は必ず要る。空のままでは登録できない（押せないか、誤りを出す）。
@test
def ui_title_required(page):
    go_books(page)
    before = tid(page, "book-item").count()
    tid(page, "book-title").fill("")
    tid(page, "book-author").fill(uniq("題名なしの著者"))
    submit = tid(page, "book-submit")
    if submit.is_enabled():
        submit.click()
        expect_error(page)
    go_books(page)
    expect(tid(page, "book-item")).to_have_count(before)


# 本の画面で、買った記録を日付の古い順に、価格は「1,500 円」の形で見せる。
@test
def ui_purchases(page):
    title = uniq("買った本")
    new_book(page, title)
    buy(page, "2026-02-01", "電子書籍ストア", 1500)
    expect(tid(page, "purchase-item")).to_have_count(1, timeout=TIMEOUT)
    buy(page, "2025-12-01", "古書店", 0)
    items = tid(page, "purchase-item")
    expect(items).to_have_count(2, timeout=TIMEOUT)
    expect(items.nth(0)).to_contain_text("古書店")
    expect(items.nth(1)).to_contain_text("1,500")
    expect(items.nth(1)).to_contain_text("円")


# 読んだ記録は日付の古い順。学んだことは、読んだ記録（1 回の読み）ごとに分けて残る。読んでいる途中も記録できる。
@test
def ui_readings_and_notes(page):
    title = uniq("読んだ本")
    new_book(page, title)
    read(page, "2026-06-01", "2026-06-05")
    expect(tid(page, "reading-item")).to_have_count(1, timeout=TIMEOUT)
    read(page, "2026-01-01", "2026-01-09")
    expect(tid(page, "reading-item")).to_have_count(2, timeout=TIMEOUT)
    read(page, "2026-07-01")  # 読んでいる途中
    items = tid(page, "reading-item")
    expect(items).to_have_count(3, timeout=TIMEOUT)
    first = items.nth(0)
    expect(first).to_contain_text("2026")
    first.get_by_test_id("note-text").fill("1 回目の学び")
    first.get_by_test_id("note-submit").click()
    expect(tid(page, "reading-item").nth(0).get_by_test_id("note-item")).to_have_count(1, timeout=TIMEOUT)
    expect(tid(page, "reading-item").nth(1).get_by_test_id("note-item")).to_have_count(0)
    expect(tid(page, "reading-item").nth(0)).to_contain_text("1 回目の学び")
    shot(page, "3-detail")


# 読み終えた日が、読み始めた日より前なら受け付けず、日本語で知らせる。
@test
def ui_reading_dates(page):
    title = uniq("日付の本")
    new_book(page, title)
    read(page, "2026-03-10", "2026-03-09")
    expect_error(page)
    expect(tid(page, "reading-item")).to_have_count(0)


# 記録のある本は消せず、知らせを出す（本は残る）。記録の無い本は、確かめてから消せる。
@test
def ui_delete(page):
    confirms = []
    page.on("dialog", lambda d: (confirms.append(d.message), d.accept()))
    kept = uniq("履歴のある本")
    new_book(page, kept)
    buy(page, "2026-01-10", "書店", 800)
    expect(tid(page, "purchase-item")).to_have_count(1, timeout=TIMEOUT)
    tid(page, "book-delete").click()
    expect_error(page)
    go_books(page)
    expect(tid(page, "book-item").filter(has_text=kept)).to_have_count(1)

    gone = uniq("間違えた本")
    new_book(page, gone)
    n = len(confirms)
    tid(page, "book-delete").click()
    go_books(page)
    expect(tid(page, "book-item").filter(has_text=gone)).to_have_count(0, timeout=TIMEOUT)
    assert len(confirms) > n, "本を消す前に、確かめていません（window.confirm が出ない）"


# 年ごとの集計：本の数は種類で数え、回数は別。年は読み終えた日・買った日で決める。読んでいる途中は数えない。金額は「1,200 円」。
# 未来の日付を受け付けるかは業務の事実に無いので、他のテストが使わない過去の年（2018〜2019 年）で確かめる。
@test
def ui_yearly_stats(page):
    a, b = uniq("集計A"), uniq("集計B")
    new_book(page, a)
    read(page, "2018-12-20", "2019-01-01")
    expect(tid(page, "reading-item")).to_have_count(1, timeout=TIMEOUT)
    read(page, "2019-05-01", "2019-05-03")
    expect(tid(page, "reading-item")).to_have_count(2, timeout=TIMEOUT)
    buy(page, "2019-01-01", "書店", 1200)
    expect(tid(page, "purchase-item")).to_have_count(1, timeout=TIMEOUT)
    new_book(page, b)
    read(page, "2019-09-01")  # 読んでいる途中
    expect(tid(page, "reading-item")).to_have_count(1, timeout=TIMEOUT)
    buy(page, "2018-12-31", "書店", 500)  # 前の年
    expect(tid(page, "purchase-item")).to_have_count(1, timeout=TIMEOUT)

    tid(page, "nav-stats").first.click()
    tid(page, "stats-year").fill("2019")
    tid(page, "stats-submit").click()
    expect(tid(page, "stats-books-finished")).to_contain_text("1", timeout=TIMEOUT)
    expect(tid(page, "stats-readings-finished")).to_contain_text("2")
    expect(tid(page, "stats-spent")).to_contain_text("1,200")
    books = re.sub(r"\D", "", tid(page, "stats-books-finished").inner_text())
    assert books == "1", f"読み終えた本の数 = {books!r}（期待 1）"
    shot(page, "4-stats")


# 記録は残る（画面を読み込み直しても見える）。一覧の写しも残す。
@test
def ui_reload(page):
    title = uniq("残る本")
    add_book(page, title)
    expect(tid(page, "book-item").filter(has_text=title)).to_have_count(1, timeout=TIMEOUT)
    page.reload()
    expect(tid(page, "book-item").filter(has_text=title)).to_have_count(1, timeout=TIMEOUT)
    shot(page, "2-books")


# スマートフォンの幅（375px）でも、横にはみ出さない。
@test
def ui_mobile_width(page):
    page.set_viewport_size({"width": 375, "height": 800})
    title = uniq("スマホの本")
    new_book(page, title)
    for where in ["本の画面", "本の一覧"]:
        if where == "本の一覧":
            go_books(page)
        over = page.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth")
        assert over <= 1, f"{where}が、375px の幅で横に {over}px はみ出します"
    shot(page, "5-books-mobile")


def main():
    results, errors = {}, {}
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for fn in TESTS:
            ctx = browser.new_context(viewport={"width": 1280, "height": 900}, locale="ja-JP")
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
