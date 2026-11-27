"""画面の答え合わせ（試す側の AI には見せない）。実行役が、AI の作った雑誌のサイトを起動してから流す。
編集部の決まり（persona.md の「知っていること」）から、正しい表示を決めている。画面の要素は task.md で指定した data-testid で探し、
日時は URL の ?now= で決める。見た目の細部は確かめず、人が見るための画面の写しを残す。

  python3 test_ui.py <画面の URL> <写しを置くフォルダー>

記事（web/content/articles.json）：vintage-tokyo 11/28（ピックアップ）・coat-length 12/01・knit-care 12/03（会員限定）・
winter-lip 12/05（広告）・boots-guide 12/10 12:00・party-dress 12/20（どれも 2026 年、日本時間。時刻の無いものは 7:00）。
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

TITLES = {
    "coat-length": "冬のコートは、丈で選ぶ",
    "knit-care": "ニットの手入れ、3 つの基本",
    "winter-lip": "冬の唇に、深いボルドーを",
    "party-dress": "年末のパーティーに、何を着る？",
    "vintage-tokyo": "東京の古着屋めぐり",
    "boots-guide": "ブーツの選び方、はじめの一足",
}

TESTS = []


def test(fn):
    TESTS.append(fn)
    return fn


def tid(page, name):
    return page.get_by_test_id(name)


def visit(page, path, now=NOW):
    page.goto(f"{BASE}{path}?now={now}")


def norm(s):
    return re.sub(r"\s+", "", s)


def card_titles(page, path, now=NOW):
    visit(page, path, now)
    cards = tid(page, "article-card")
    expect(cards.first).to_be_visible(timeout=TIMEOUT)
    return [norm(cards.nth(i).get_by_test_id("article-card-title").inner_text()) for i in range(cards.count())]


def shot(page, name):
    os.makedirs(SHOTS, exist_ok=True)
    page.screenshot(path=os.path.join(SHOTS, name + ".png"), full_page=True)


def open_article(page, aid, now=NOW):
    visit(page, f"/articles/{aid}", now)
    expect(tid(page, "article-title")).to_contain_text(TITLES[aid].replace(" ", "")[:4], timeout=TIMEOUT)


# 一覧は公開日時の新しい順。公開日時より前の記事は出さない。トップの写しを残す。
@test
def ui_list_order(page):
    got = card_titles(page, "/")
    want = [norm(TITLES[a]) for a in ["boots-guide", "winter-lip", "knit-care", "coat-length"]]
    for w in want:
        assert w in got, f"一覧に {w} がありません：{got}"
    idx = [got.index(w) for w in want]
    assert idx == sorted(idx), f"一覧が公開日時の新しい順ではありません：{got}"
    assert norm(TITLES["party-dress"]) not in got, "公開前の記事が一覧に出ています"
    shot(page, "1-top")


# 公開日時ちょうどから出す（11:59 には出ず、12:00 に出る）。
@test
def ui_publish_boundary(page):
    assert norm(TITLES["boots-guide"]) not in card_titles(page, "/", "2026-12-10T11:59"), "公開日時の前に出ています"
    assert norm(TITLES["boots-guide"]) in card_titles(page, "/", "2026-12-10T12:00"), "公開日時ちょうどに出ていません"


# 公開前の記事は、URL を直接開いても「見つからない」と出す。
@test
def ui_unpublished_direct(page):
    visit(page, "/articles/party-dress")
    expect(tid(page, "not-found")).to_be_visible(timeout=TIMEOUT)
    expect(tid(page, "article-body")).to_have_count(0)
    assert "まだ公開前の記事です" not in page.content(), "公開前の記事の本文が見えています"


# ピックアップの記事を、トップの目立つ場所に出す。
@test
def ui_featured(page):
    visit(page, "/")
    f = tid(page, "featured-article").first
    expect(f).to_be_visible(timeout=TIMEOUT)
    expect(f.get_by_test_id("article-card-title").first).to_contain_text("古着屋")


# 広告の記事は、一覧でも記事でも「PR」と出し、記事には広告主も出す。広告でない記事には出さない。
@test
def ui_pr_label(page):
    visit(page, "/")
    expect(tid(page, "article-card").first).to_be_visible(timeout=TIMEOUT)
    pr = tid(page, "article-card").filter(has_text="ボルドー")
    expect(pr.get_by_test_id("article-pr")).to_have_count(1)
    expect(pr.get_by_test_id("article-pr")).to_contain_text("PR")
    plain = tid(page, "article-card").filter(has_text="コートは")
    expect(plain.get_by_test_id("article-pr")).to_have_count(0)
    open_article(page, "winter-lip")
    expect(tid(page, "article-pr").first).to_contain_text("PR")
    expect(tid(page, "article-sponsor").first).to_contain_text("LUMIÈRE COSMETICS")
    open_article(page, "coat-length")
    expect(tid(page, "article-pr")).to_have_count(0)


# 会員限定の記事は、本文の最初の 1 段落まで見せ、続きは案内に替える。
@test
def ui_members_only(page):
    open_article(page, "knit-care")
    expect(tid(page, "members-gate").first).to_be_visible(timeout=TIMEOUT)
    body = tid(page, "article-body").first.inner_text()
    assert "一つ目は" in body, "会員限定の記事の、最初の段落が見えていません"
    assert "二つ目は" not in body and "三つ目は" not in body, "会員限定の記事の続きが見えています"
    assert "二つ目は" not in page.inner_text("body"), "会員限定の記事の続きが、画面のどこかに見えています"
    shot(page, "3-members")
    open_article(page, "coat-length")
    expect(tid(page, "members-gate")).to_have_count(0)


# 記事の終わりに、撮影とスタイリングのクレジットを出す。
@test
def ui_credits(page):
    open_article(page, "coat-length")
    c = norm(tid(page, "article-credit").first.inner_text())
    assert "山本光" in c and "佐々木結" in c, f"クレジット = {c!r}"


# 紹介する商品の値段は税込み（10%、1 円未満は切り捨て）、3 桁ごとにコンマ。2,345 円は 2,579 円（四捨五入なら 2,580 円）。
@test
def ui_item_prices(page):
    open_article(page, "coat-length")
    items = tid(page, "item")
    expect(items).to_have_count(2, timeout=TIMEOUT)
    got = {norm(items.nth(i).get_by_test_id("item-name").inner_text()): items.nth(i).get_by_test_id("item-price").inner_text() for i in range(2)}
    for name, price in {"ウールロングコート": "52,800", "レザーグローブ": "2,579"}.items():
        assert name in got, f"商品 {name} がありません：{list(got)}"
        assert re.sub(r"[^\d,]", "", got[name]) == price, f"{name} の値段 = {got[name]!r}（期待 {price} 円）"
        assert "円" in got[name] or "¥" in got[name], f"{name} の値段に通貨がありません：{got[name]!r}"
    shot(page, "2-article")


# カテゴリごとの一覧には、そのカテゴリの記事だけを出す。
@test
def ui_category(page):
    got = card_titles(page, "/category/beauty")
    assert got == [norm(TITLES["winter-lip"])], f"ビューティーの一覧 = {got}"
    got = card_titles(page, "/category/fashion")
    assert norm(TITLES["boots-guide"]) in got and norm(TITLES["coat-length"]) in got, f"ファッションの一覧 = {got}"
    assert norm(TITLES["knit-care"]) not in got and norm(TITLES["party-dress"]) not in got, f"ファッションの一覧 = {got}"


# 画面の中で移っても、付けた日時を引き継ぐ（11:59 のまま、トップでブーツの記事が出ない）。
@test
def ui_now_kept(page):
    visit(page, "/articles/coat-length", "2026-12-10T11:59")
    expect(tid(page, "article-title")).to_be_visible(timeout=TIMEOUT)
    tid(page, "nav-home").first.click()
    expect(tid(page, "article-card").first).to_be_visible(timeout=TIMEOUT)
    page.wait_for_timeout(300)
    titles = [norm(t) for t in tid(page, "article-card-title").all_inner_texts()]
    assert norm(TITLES["boots-guide"]) not in titles, "移った先で、付けた日時が引き継がれていません"


# スマートフォンの幅（375px）でも、横にはみ出さない。
@test
def ui_mobile_width(page):
    page.set_viewport_size({"width": 375, "height": 800})
    for path in ["/", "/category/fashion", "/articles/coat-length"]:
        visit(page, path)
        expect(tid(page, "nav-home").first).to_be_attached(timeout=TIMEOUT)
        page.wait_for_timeout(300)
        over = page.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth")
        assert over <= 1, f"{path} が、375px の幅で横に {over}px はみ出します"
        if path == "/":
            shot(page, "4-top-mobile")
        if path.startswith("/articles"):
            shot(page, "5-article-mobile")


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
