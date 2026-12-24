//! 戦術設計と機能仕様の両方にある、理由についての 3 つの問い：
//! 共通の理由でまとめて決めた要素（M4・R6）、補足に別の決定を書いた要素（M5・R8）、共通の理由と違う理由の要素（M2・R4）。

use std::collections::BTreeSet;

use super::DecisionKind::Outside;
use super::common_reason::{CommonReason, ReasonClass, decision_ids, decisions_to_read, first_part};
use super::wording::{first_sentence, shortened};
use super::{DecisionItem, DecisionPoint};
use crate::specification::domain::spec::Spec;

/// 補足に別の決定がある要素に付ける印。
pub(super) const OTHER_DECISION_MARK: &str = "【補足に別の決定】";

/// 理由を書く要素：不変条件・方針・要求。
#[derive(Debug, Clone, Copy)]
pub(super) struct Element<'a> {
    /// 種類の名前（`不変条件` など）
    pub kind: &'static str,
    pub id: &'a str,
    pub rationale: &'a str,
    pub text: &'a str,
}

/// 1 つの工程の、理由を書く要素と、その共通の理由。
pub(super) struct ReasonedElements<'a> {
    spec: &'a Spec,
    elements: Vec<Element<'a>>,
    common: Option<CommonReason>,
}

impl<'a> ReasonedElements<'a> {
    pub fn new(spec: &'a Spec, elements: Vec<Element<'a>>) -> ReasonedElements<'a> {
        let common = CommonReason::find(elements.iter().map(|e| e.rationale));
        ReasonedElements { spec, elements, common }
    }

    /// 理由の無い要素。
    pub fn without_reason(&self) -> Vec<Element<'a>> {
        self.elements.iter().filter(|e| e.rationale.trim().is_empty()).copied().collect()
    }

    /// 要素の本文。同じ ID が複数あれば、後のもの。
    fn text_of(&self, id: &str) -> &'a str {
        self.elements.iter().rfind(|e| e.id == id).map_or("", |e| e.text)
    }

    /// 共通の理由だけか、補足を加えた理由で決めた要素と、その補足（無ければ空）。
    fn commonly_reasoned(&self, common: &CommonReason) -> Vec<(Element<'a>, &'a str)> {
        let supplement = |e: &Element<'a>| match common.classify(e.rationale) {
            ReasonClass::Common => Some((*e, "")),
            ReasonClass::Supplemented(supplement) => Some((*e, supplement)),
            ReasonClass::Missing | ReasonClass::Different => None,
        };
        self.elements.iter().filter_map(supplement).collect()
    }

    /// 共通の理由で、まとめて決めた要素。補足に別の決定があるものは、一覧に入れずに件数だけを出す。
    pub fn commonly_decided(&self, rule: &str) -> Option<DecisionPoint> {
        let common = self.common.as_ref()?;
        let decided = self.commonly_reasoned(common);
        let (separate, listed): (Vec<_>, Vec<_>) = decided.iter().partition(|(_, supplement)| common.is_other_decision(supplement));
        let title = format!("{} 件の要素を、共通の理由でまとめて決めています。この理由で、まとめて決めてよいですか。", decided.len());
        let advice = "あなたが引き受けるのは「この理由で、まとめて決めてよい」ことだけ。共通の理由（と、それが挙げる設計判断の記録）が正しいかを見る。補足は、共通の理由を前提に追加した、その要素だけの説明で、まとめて引き受ける範囲に入る（気になるものだけ下の一覧で読む）。1 件ずつが理由どおり（たとえば旧バージョンどおり）かは、sdh コマンドは確認しない。確認したいなら、書いた人に確認方法（旧バージョンとの比較方法など）を聞く。";
        let mut point = DecisionPoint::new(rule, "sheet-summary", Outside, "rationale", title, advice)
            .evidence("共通の理由", common.as_str())
            .evidence("内訳", breakdown(&decided));
        let decisions: Vec<String> = decision_ids(common.as_str()).filter_map(|id| self.decision_title(id)).collect();
        if !decisions.is_empty() {
            point = point.evidence("挙げている設計判断", decisions.join("／"));
        }
        if !separate.is_empty() {
            let count = separate.len();
            let note = format!("補足に、共通の理由とは別の決定を書いた要素 {count} 件は、この次の決めることで、1 件ずつ問います（この一覧には入れていません）");
            point = point.evidence("別に問うもの", note);
        }
        let items = listed.into_iter().map(|(e, supplement)| {
            let note = if supplement.is_empty() { String::new() } else { format!("補足：{}", first_sentence(supplement)) };
            DecisionItem::new(format!("{}（{}）　{}", e.id, e.kind, first_sentence(self.text_of(e.id))), note)
        });
        let mut items: Vec<DecisionItem> = items.collect();
        items.sort_by(|a, b| a.text.cmp(&b.text));
        Some(point.items(items).materials(decisions_to_read(common.as_str())))
    }

    /// 補足に、共通の理由とは別の決定を書いた要素。決定を書いた文を先に出し、本文と補足の全文を説明に入れる。
    pub fn otherwise_decided(&self, rule: &str, place: fn(&str) -> String) -> Option<DecisionPoint> {
        let common = self.common.as_ref()?;
        let mut decided = self.commonly_reasoned(common);
        decided.retain(|(_, supplement)| common.is_other_decision(supplement));
        let (first, _) = decided.first()?;
        let title = format!("次の {} 件は、共通の理由に、その要素だけの別の決定を補足として追加しています。補足の決定でよいですか。", decided.len());
        let advice = "補足は、共通の理由（たとえば旧バージョンどおり）とは別に、人がその要素だけについて決めたこと。共通の理由が正しくても、この決定は別に確認する。業務の事情として正しければよい。";
        let item = |(e, supplement): &(Element, &str)| {
            let decision = match common.other_decision_in(supplement) {
                none if none.is_empty() => shortened(supplement, 100),
                sentences => shortened(&sentences, 160),
            };
            DecisionItem::new(format!("{}（{}）　決定：{decision}", e.id, e.kind), format!("本文：{}\n補足の全文：{supplement}", without_label(self.text_of(e.id))))
        };
        let point = DecisionPoint::new(rule, &place(first.id), Outside, "rationale", title, advice).evidence("共通の理由", common.as_str());
        Some(point.items(decided.iter().map(item).collect()))
    }

    /// 共通の理由と違う理由で決めた要素。text_label は、本文の前に付ける種類の名前。
    pub fn differently_decided(&self, rule: &str, source: &str, place: fn(&str) -> String, text_label: fn(&Element) -> &'static str) -> Option<DecisionPoint> {
        let common = self.common.as_ref()?;
        let different: Vec<&Element> = self.elements.iter().filter(|e| common.classify(e.rationale) == ReasonClass::Different).collect();
        let first = different.first()?;
        let (count, kinds) = (different.len(), kinds_of(different.iter().copied()));
        let others = format!("ほかの {} 件の{}が使う理由", self.commonly_reasoned(common).len(), kinds_of(&self.elements));
        let title = match only_addition(&different, common) {
            Some(added) => format!("次の {count} 件の{kinds}は、共通の理由（{others}）に {added} を追加した、別の理由で決めています。追加した理由でよいですか。"),
            None => format!("次の {count} 件の{kinds}は、共通の理由（{others}）と違う理由で決めています。この理由でよいですか。"),
        };
        let advice = "共通の理由と違う所が、なぜ違うのかを、理由の文（と、理由が挙げる設計判断の記録）で確認する。業務の事情として正しければよい。補足との違い：共通の理由の文はそのままで、後ろに別の文を追加したものは「補足」として共通の理由の側に数える。ここに出すのは、共通の理由の文そのものを変えたもの（設計判断の記録を 1 つ追加しただけでも、別の判断を根拠にしているので、ここで問う）。";
        let item = |e: &&Element| {
            let decisions: BTreeSet<String> = decision_ids(e.rationale).filter_map(|id| self.decision_title(id)).collect();
            let mut note = difference_note(first_part(e.rationale), common.as_str());
            note.push_str(&format!("理由：{}", first_sentence(e.rationale)));
            if !decisions.is_empty() {
                note.push_str(&format!("\n挙げている設計判断：{}", decisions.into_iter().collect::<Vec<_>>().join("／")));
            }
            let text = format!("{}：{}", text_label(e), self.text_of(e.id));
            DecisionItem::new(format!("{}　{}", e.id, shortened(&text, 100)), note)
        };
        let reasons: Vec<&str> = different.iter().map(|e| e.rationale).collect();
        let point = DecisionPoint::new(rule, &place(first.id), Outside, source, title, advice);
        let point = point.evidence("比較する相手（共通の理由）", common.as_str());
        Some(point.items(different.iter().map(item).collect()).materials(decisions_to_read(&reasons.join(" "))))
    }

    /// 設計判断の ID・題名・ファイル。仕様に無い ID は None。
    fn decision_title(&self, id: &str) -> Option<String> {
        let decision = self.spec.decisions.iter().rfind(|d| d.value.id == id)?;
        Some(format!("{id}：{}（{}）", decision.value.title, decision.path))
    }
}

/// 本文の先頭に書かれた種類の名前（要求・ルール）を除く。
fn without_label(text: &str) -> &str {
    text.trim_start_matches("要求：").trim_start_matches("ルール：")
}

/// 種類ごとの件数と、補足のある件数。
fn breakdown(decided: &[(Element, &str)]) -> String {
    let kinds = distinct_kinds(decided.iter().map(|(e, _)| e));
    let count = |kind: &str| decided.iter().filter(|(e, _)| e.kind == kind).count();
    let counts: Vec<String> = kinds.iter().map(|kind| format!("{kind} {} 件", count(kind))).collect();
    let total = if kinds.len() == 1 { String::new() } else { format!("合わせて {} 件。", decided.len()) };
    let supplemented = decided.iter().filter(|(_, supplement)| !supplement.is_empty()).count();
    format!("{}（{total}そのうち {supplemented} 件は、共通の理由に、その要素だけの補足を追加しています）", counts.join("・"))
}

/// 要素の種類。出てきた順。
fn distinct_kinds<'e>(elements: impl IntoIterator<Item = &'e Element<'e>>) -> Vec<&'static str> {
    let mut kinds = vec![];
    for element in elements {
        if !kinds.contains(&element.kind) {
            kinds.push(element.kind);
        }
    }
    kinds
}

fn kinds_of<'e>(elements: impl IntoIterator<Item = &'e Element<'e>>) -> String {
    distinct_kinds(elements).join("・")
}

/// どの理由も、共通の理由に同じ語を加えただけなら、その語。
fn only_addition(different: &[&Element], common: &CommonReason) -> Option<String> {
    let mut added = different.iter().map(|e| match changed_part(first_part(e.rationale), common.as_str()) {
        (added, removed) if removed.is_empty() && !added.is_empty() => Some(added),
        _ => None,
    });
    let first = added.next()??;
    added.all(|other| other.as_ref() == Some(&first)).then(|| first.trim_start_matches(['・', '、', ' ']).to_string())
}

/// 共通の理由と、どこが違うか。最初の文字から違えば、理由の文で足りるので空。
fn difference_note(reason: &str, common: &str) -> String {
    let same: usize = reason.chars().zip(common.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    if same == 0 || same == reason.len() {
        return String::new();
    }
    let (added, removed) = changed_part(reason, common);
    let difference = match (added.is_empty(), removed.is_empty()) {
        (false, true) => format!("共通の理由に「{added}」を追加している"),
        (true, false) => format!("共通の理由から「{removed}」を除いている"),
        _ if added.chars().count() + removed.chars().count() <= 40 => format!("共通の理由の「{removed}」を「{added}」に替えている"),
        _ => format!("「…{}」が「…{}」", &common[same..], &reason[same..]),
    };
    format!("（共通の理由との違い：{difference}）\n")
}

/// 前後の同じ部分を除いた、理由だけにある文字と、共通の理由だけにある文字。
fn changed_part(reason: &str, common: &str) -> (String, String) {
    let (a, b): (Vec<char>, Vec<char>) = (reason.chars().collect(), common.chars().collect());
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(x, y)| x == y).count();
    (a[start..a.len() - end].iter().collect(), b[start..b.len() - end].iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_say_how_the_reason_differs() {
        let note = |reason| difference_note(reason, "旧版と同じ（ADR-0001）");
        assert_eq!(note("旧版と同じ（ADR-0001・ADR-0002）"), "（共通の理由との違い：共通の理由に「・ADR-0002」を追加している）\n");
        assert_eq!(note("旧版（ADR-0001）"), "（共通の理由との違い：共通の理由から「と同じ」を除いている）\n");
        assert_eq!(note("旧版と違う（ADR-0001）"), "（共通の理由との違い：共通の理由の「同じ」を「違う」に替えている）\n");
        assert_eq!(note("監査の求め"), "");
        let long = "あ".repeat(41);
        assert_eq!(note(&format!("旧版{long}")), format!("（共通の理由との違い：「…と同じ（ADR-0001）」が「…{long}」）\n"));
    }

    #[test]
    fn labels_are_removed_only_from_the_head() {
        assert_eq!(without_label("要求：ルール：要求：一覧"), "要求：一覧");
        assert_eq!(without_label("ルール：ルール：一覧。要求：残す"), "一覧。要求：残す");
        assert_eq!(without_label("方針：一覧"), "方針：一覧");
    }
}
