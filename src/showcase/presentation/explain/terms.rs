//! 本文の中の用語・設計判断・ID に、意味とリンクを付ける。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::escape::esc;
use super::writer::Place;
use crate::showcase::domain::materials::Materials;
use crate::specification::domain::context_map::Term;
use crate::specification::domain::identifier::WRITTEN_NUMBER_PATTERN;
use crate::verdict::domain::decision_point::wording::{context_label, first_sentence};

/// sdh の仕組みの用語と、設計の用語。
const TERMS: &[(&str, &str)] = &[
    ("コンテキスト", "業務を分けた範囲。範囲ごとに、使う用語と規則を決める（同じ用語でも、コンテキストが違えば意味が違ってよい）"),
    ("層", "コードを役割ごとに分けたもの（業務の規則・手順・外とのやり取り・表示など）"),
    ("コード解析", "sdh コマンドがコードを機械で読むこと。同じコードなら必ず同じ結果になる"),
    ("目視", "AI がコードを読むこと。結果は出典付きのファイルに固定してから使う"),
    ("未観測", "検査していない・検査できなかった・判定をまだ決めないこと。安全とも、エラーとも判定しない"),
    ("検査対象外", "このシステムの動作に関わるのに、sdh コマンドが検査できないもの"),
    ("法則", "コードを読んだ結果から、違反を見つける判定の規則"),
    ("流れ", "業務の値が、どのコンテキストからどのコンテキストへ、どの順でやり取りされるか"),
    ("通しの約束", "流れの始めから終わりまで守る約束"),
    ("許容差", "流れの始めの値と終わりの値の違い（ずれ）を、どこまで認めるかの上限。0 は、必ず一致させる"),
    ("変換", "値を別のコンテキストへやり取りするときに、書き方（単位・丸めなど）を変える規則"),
    ("集約", "一緒に更新しないと不変条件を満たさなくなるデータと処理を、1 つにまとめた単位"),
    ("不変条件", "集約がいつも守るルール"),
    ("方針", "手順のルール（どの順に、何をするか）"),
    ("値オブジェクト", "業務の値の型（書き方の規約を持つ）"),
    ("手本コード", "真似てよいコードの手本"),
    ("要求", "システムがしなければならないこと（ID は REQ-…）"),
    ("受入基準", "要求が合格になる条件。前提・操作・結果の組で、自動のテストで確認する（ID は AC-…）"),
    ("受領証", "テストを実行した結果を、受入基準ごとの合否として記録したもの"),
    ("要素", "仕様の中で ID を持つルール（要求・不変条件・方針・通しの約束など）"),
    ("ADR", "設計判断の記録（spec/decisions/ にある。なぜそう決めたかと、選ばなかった案を残す）"),
    ("共通の理由", "多くの要素が同じ理由で決めているときの、その理由"),
    ("審査", "人が確認して、次の工程へ進めてよいと記録すること。書いた人がしてもよい"),
    ("承認", "書いた人以外が確認して、次の工程へ進めてよいと記録すること"),
];

/// 用語の説明に入れる、意味の長さの上限（字）。
const NOTE_CHARS: usize = 60;
/// 一般の言葉と区別できないので、説明を付けない用語の長さ（字）。
const TOO_SHORT: usize = 2;

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("用語とリンクの正規表現は正しい")
}

/// 本文に出てくる用語の一覧。無ければ空。
pub fn terms_box(body: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| pattern(r"<[^>]+>"));
    let text = TAG.replace_all(body, "");
    let used: Vec<_> = TERMS.iter().filter(|(term, _)| text.contains(term)).collect();
    if used.is_empty() {
        return String::new();
    }
    let rows: String = used.iter().map(|(term, meaning)| format!("<dt>{}</dt><dd>{}</dd>", esc(term), esc(meaning))).collect();
    format!("<details class=\"terms\" id=\"terms\"><summary>このページの用語（{} 語）</summary><dl>{rows}</dl></details>", used.len())
}

/// 設計判断（ADR）の ID と、本文に添える題名。
pub fn decision_titles(given: &Materials) -> BTreeMap<String, String> {
    given.spec.decisions.iter().map(|d| (d.value.id.clone(), format!("{}：{}", d.value.id, d.value.title))).collect()
}

/// 説明を付ける用語と、その意味。長い用語から並べる（「作成の要求」の中の「要求」に、別の説明を付けないため）。
pub fn term_notes(given: &Materials) -> Vec<(String, String)> {
    let mut notes: Vec<(String, String)> = TERMS.iter().map(|(term, meaning)| (term.to_string(), meaning.to_string())).collect();
    for t in given.spec.glossary.iter().flat_map(|d| &d.value.terms) {
        if t.term.chars().count() <= TOO_SHORT || notes.iter().any(|(known, _)| *known == t.term) {
            continue;
        }
        notes.extend(meaning_of(given, t).map(|meaning| (t.term.clone(), meaning)));
    }
    notes.sort_by_key(|(term, _)| std::cmp::Reverse(term.chars().count()));
    notes
}

/// 業務の用語の意味。コンテキストごとに違えば、最初のものと、ほかにある数。
fn meaning_of(given: &Materials, term: &Term) -> Option<String> {
    let first = term.meanings.first()?;
    let more = match term.meanings.len() {
        1 => String::new(),
        count => format!("（ほか {} つのコンテキストでは別の意味）", count - 1),
    };
    Some(format!("{}での意味：{}{more}", context_label(&given.spec, &first.context), shortened_meaning(&first_sentence(&first.definition))))
}

/// 長い意味は、上限より前の読点で切る。括弧の途中なら、括弧の前まで戻す。
fn shortened_meaning(meaning: &str) -> String {
    let body = meaning.trim_end_matches("（続きは詳細）");
    if body.chars().count() <= NOTE_CHARS {
        return meaning.to_string();
    }
    let mut head: String = body.chars().take(NOTE_CHARS).collect();
    if let Some(at) = head.rfind('、') {
        head.truncate(at);
    }
    if head.matches('（').count() > head.matches('）').count()
        && let Some(at) = head.rfind('（')
    {
        head.truncate(at);
    }
    head + "…"
}

/// 中の文を変えない要素。
const KEPT_TAGS: [&str; 12] = ["code", "pre", "script", "style", "svg", "a", "h1", "h2", "h3", "summary", "dfn", "dt"];

/// 本文で用語が初めて出る所に意味を、設計判断の ID に題名を添える（マウスを載せると出る）。
pub fn mark_terms(html: &str, decisions: &BTreeMap<String, String>, notes: &[(String, String)]) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)<[^>]+>"));
    let mut marker = TermMarker { decisions, notes, seen: BTreeSet::new() };
    let mut out = String::with_capacity(html.len() + 1024);
    let mut last = 0;
    // 中の文を変えない要素の、入れ子の深さ
    let mut depth = 0usize;
    for found in TAG.find_iter(html) {
        let text = &html[last..found.start()];
        out.push_str(&if depth == 0 && !text.trim().is_empty() { marker.mark(text) } else { text.to_string() });
        let tag = found.as_str();
        let name: String = tag.trim_start_matches(['<', '/']).chars().take_while(char::is_ascii_alphanumeric).collect();
        if KEPT_TAGS.contains(&name.as_str()) && !tag.ends_with("/>") {
            depth = if tag.starts_with("</") { depth.saturating_sub(1) } else { depth + 1 };
        }
        out.push_str(tag);
        last = found.end();
    }
    out + &html[last..]
}

/// 用語に意味を添える途中の状態。
struct TermMarker<'a> {
    decisions: &'a BTreeMap<String, String>,
    notes: &'a [(String, String)],
    /// もう意味を添えた用語
    seen: BTreeSet<&'a str>,
}

impl<'a> TermMarker<'a> {
    /// タグの無い文に、意味を添える。長い用語が当たった所では、短い用語を探さない。
    fn mark(&mut self, text: &str) -> String {
        static DECISION: LazyLock<Regex> = LazyLock::new(|| pattern(&format!("ADR-{WRITTEN_NUMBER_PATTERN}(?:-[A-Z][A-Z0-9]*)*")));
        let mut taken: Vec<Range<usize>> = vec![];
        let mut marks: Vec<(Range<usize>, &str)> = vec![];
        for (term, meaning) in self.notes {
            for (start, _) in text.match_indices(term.as_str()) {
                let place = start..start + term.len();
                if overlaps(&taken, &place) || (term.is_ascii() && is_part_of_word(text, &place)) {
                    continue;
                }
                taken.push(place.clone());
                if self.seen.insert(term) {
                    marks.push((place, meaning));
                }
            }
        }
        for found in DECISION.find_iter(text) {
            if let Some(title) = self.decisions.get(found.as_str())
                && !overlaps(&taken, &found.range())
            {
                marks.push((found.range(), title));
            }
        }
        marks.sort_by_key(|(place, _)| place.start);
        let mut out = String::new();
        let mut last = 0;
        for (place, meaning) in marks {
            out.push_str(&text[last..place.start]);
            out.push_str(&format!("<dfn class=\"t\" title=\"{}\">{}</dfn>", esc(meaning), esc(&text[place.clone()])));
            last = place.end;
        }
        out + &text[last..]
    }
}

fn overlaps(taken: &[Range<usize>], place: &Range<usize>) -> bool {
    taken.iter().any(|other| place.start < other.end && other.start < place.end)
}

/// 英数字の用語が、別の語（「ADR-0001」の「ADR」など）か、文字の参照（`&amp;`）の一部か。
fn is_part_of_word(text: &str, place: &Range<usize>) -> bool {
    let (before, after) = (&text[..place.start], &text[place.end..]);
    let continues = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    before.ends_with('&') || after.starts_with(';') || continues(before.chars().next_back()) || continues(after.chars().next())
}

/// 本文の中の ID（`REQ-0001-01` など）を、同じページの中の、その要素へのリンクにする。
pub fn link_ids(html: &str, places: &[Place]) -> String {
    static WRITTEN: LazyLock<Regex> =
        LazyLock::new(|| pattern(&format!("<code>((REQ|AC|INV|POL|FLOW|E2E|REL|TR|FEAT|CHG)-{WRITTEN_NUMBER_PATTERN}(?:-[0-9]+)*)</code>")));
    static ID: LazyLock<Regex> = LazyLock::new(|| pattern(r#"\sid="([^"]+)""#));
    let labels: BTreeMap<&str, &str> = places.iter().map(|(id, label)| (id.as_str(), label.as_str())).collect();
    let elements: Vec<(usize, &str)> = ID.captures_iter(html).filter_map(|c| Some((c.get(0)?.start(), c.get(1)?.as_str()))).collect();
    WRITTEN
        .replace_all(html, |c: &regex::Captures| {
            let place = format!("{}-{}", c[2].to_ascii_lowercase(), &c[1]);
            // その要素の中に書いた ID（表の 1 列目など）は、自分へのリンクにしない
            let at = c.get(0).map_or(0, |found| found.start());
            let inside = elements[..elements.partition_point(|(start, _)| *start < at)].last();
            match labels.get(place.as_str()) {
                Some(label) if inside.is_none_or(|(_, id)| *id != place) => {
                    format!("<a class=\"idl\" href=\"#{}\" title=\"{}\">{}</a>", esc(&place), esc(label), &c[0])
                }
                _ => c[0].to_string(),
            }
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_meaning_is_cut_at_a_break() {
        let rest = "長".repeat(NOTE_CHARS);
        assert_eq!(shortened_meaning("短い意味"), "短い意味");
        assert_eq!(shortened_meaning(&format!("甲、乙、{rest}")), "甲、乙…");
        assert_eq!(shortened_meaning(&format!("甲（乙{rest}）")), "甲…");
    }

    #[test]
    fn note_for_the_rest_does_not_count_as_meaning() {
        let full = "長".repeat(NOTE_CHARS) + "（続きは詳細）";
        assert_eq!(shortened_meaning(&full), full);
    }
}
