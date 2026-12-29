//! 同じ要素が、件数の少ない複数の要判断事項に出ることを、それぞれの根拠に加える。

use std::sync::LazyLock;

use regex::Regex;

use super::DecisionPoint;
use crate::specification::domain::identifier::WRITTEN_NUMBER_PATTERN;

/// これより多い一覧は、ほとんどの要素を含むので、比較しない。
const LONGEST_LIST: usize = 30;

static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("[A-Z][A-Z0-9]*-{WRITTEN_NUMBER_PATTERN}(?:-[0-9]+)*(?:-[A-Z][A-Z0-9]*)*")).expect("ID の正規表現は正しい"));

/// 1 つの工程成果物の要判断事項を、出す順に受け取る。順が、画面に出る番号になる。
pub fn add_cross_mentions(points: &mut [DecisionPoint]) {
    let ids: Vec<Vec<String>> = points.iter().map(listed_ids).collect();
    for (i, point) in points.iter_mut().enumerate() {
        let mentions = ids[i].iter().filter_map(|id| {
            let others = (0..ids.len()).filter(|&j| j != i && ids[j].contains(id));
            let others: Vec<String> = others.map(|j| format!("決めること {}", j + 1)).collect();
            (!others.is_empty()).then(|| format!("{id}（{} にも出ています）", others.join("・")))
        });
        let mentions: Vec<String> = mentions.collect();
        if !mentions.is_empty() {
            point.evidence.push(("ほかの決定にも出る要素（合わせて判断する）".into(), mentions.join("・")));
        }
    }
}

/// 一覧の項目ごとの、最初に書いてある ID。
fn listed_ids(point: &DecisionPoint) -> Vec<String> {
    if point.items.len() > LONGEST_LIST {
        return vec![];
    }
    point.items.iter().filter_map(|item| ID.find(&item.text)).map(|id| id.as_str().to_string()).collect()
}
