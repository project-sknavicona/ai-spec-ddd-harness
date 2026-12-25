//! 安全に関わる設定が重なったときに何が起きるかを、段の図で見せる。

use crate::showcase::presentation::explain::escape::esc;
use crate::verdict::domain::decision_point::{DecisionItem, DecisionPoint};

/// 隔離が弱まるまでの条件と、それに当たる設定の言葉。
const CONDITIONS: [(&str, &[&str]); 3] = [
    ("AI が、権限の確認なしで動ける", &["dangerously", "IS_SANDBOX"]),
    ("コンテナの中で、root（管理者）になれる", &["NOPASSWD"]),
    ("ホストのエンジンや資源を使える", &["docker.sock", "--privileged", "label=disable"]),
];
/// 条件の文の、終わりから見せる字数。
const SHOWN_CONDITION: usize = 40;

/// 安全に関わる設定の要判断事項の、段の図。重なる条件が 2 つ以上無ければ空。
pub fn security_chain(point: &DecisionPoint) -> String {
    if point.key.rule() != "R7" {
        return String::new();
    }
    let found = CONDITIONS.map(|(title, words)| (title, requirements_with(&point.items, words)));
    if found.iter().filter(|(_, requirements)| !requirements.is_empty()).count() < 2 {
        return String::new();
    }
    let boxes: Vec<String> = found
        .iter()
        .enumerate()
        .map(|(i, (title, requirements))| {
            let (class, list) = if requirements.is_empty() {
                ("off", "<div class=\"sci\">この仕様には無い</div>".to_string())
            } else {
                ("on", format!("<ul class=\"sci\">{}</ul>", requirements.iter().map(|text| format!("<li>{}</li>", esc(text))).collect::<String>()))
            };
            format!("<div class=\"sc {class}\"><b>{}</b>{}{list}</div>", i + 1, esc(title))
        })
        .collect();
    format!(
        "<div class=\"secchain\" role=\"img\" aria-label=\"安全に関わる設定が重なったときの条件\"><div class=\"sch\">重なると何が起きるか（1 件ずつの影響は小さくても、番号の付いた条件がそろうと隔離が弱まる）</div><div class=\"scr\">{}<span class=\"scar\">→</span><div class=\"sc res\">コンテナの中の AI が、<strong>ホストを操作できる</strong>おそれ</div></div><div class=\"scn\">それぞれの番号の条件に当たる要求と、有効になる条件（要求の文の「〜とき」）を出しています。すべての条件がそろって同時に有効になるなら、組み合わせても受け入れてよい理由（使う場面を絞る、など）が仕様にあるかを確認します。</div></div>",
        boxes.join("<span class=\"scar\">→</span>")
    )
}

/// 言葉のある要求の ID と、効く条件。文字の順。
fn requirements_with(items: &[DecisionItem], words: &[&str]) -> Vec<String> {
    let hits = items.iter().filter(|item| words.iter().any(|word| item.text.contains(word)));
    let mut found: Vec<String> = hits.map(|item| format!("{}：{}", item.text.split('（').next().unwrap_or(&item.text), condition_in(&item.note))).collect();
    found.sort();
    found.dedup();
    found
}

/// 要求の文の「〜とき」まで。
fn condition_in(note: &str) -> String {
    let line_of = |heading: &str| note.lines().find(|line| line.starts_with(heading));
    let line = line_of("何の要求か：").or_else(|| line_of("該当の箇所：")).unwrap_or("");
    let text = line.split_once('：').map_or("", |(_, text)| text).trim_start_matches('…');
    let Some(at) = text.find("とき") else { return "いつも（要求の文に「〜とき」の条件が無い）".into() };
    let condition = &text[..at + "とき".len()];
    let skipped = condition.chars().count().saturating_sub(SHOWN_CONDITION);
    condition.chars().skip(skipped).collect::<String>().trim_start_matches(['、', '，']).to_string()
}
