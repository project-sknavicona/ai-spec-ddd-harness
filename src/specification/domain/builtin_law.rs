//! 組み込みの法則の ID の一覧と、検査範囲（field.yaml）の `laws` による選び方（POL-0205-LAW-IDS）。
//! それぞれの法則が何を調べるかは、判定（verdict）が持つ。

use super::project_law::Laws;
use crate::foundation::domain::path::match_glob;

/// 組み込みの法則の ID と短い説明。並びは、法則を実行する順の基になる。
const BUILTIN: [(&str, &str); 33] = [
    ("SPEC-SCHEMA", "仕様の形が形式どおりか"),
    ("SPEC-ID", "ID の形・重複・再利用と、参照先があるか"),
    ("SPEC-RATIONALE", "要求・不変条件・方針・変換に理由があるか"),
    ("SPEC-LIVE-CHANGE", "稼働中の仕様が、変更要求なしに変わっていないか"),
    ("SPEC-BLUR", "仕様が曖昧でないか（順序の言葉・検証できない語）"),
    ("LAYER-DIRECTION", "層の依存の向き（ドメイン層は他の層に依存しない）"),
    ("CONTEXT-BOUNDARY", "関係を宣言していないコンテキストへの依存が無いか"),
    ("MODEL-CODE-NAME", "仕様の集約・値オブジェクトの名前と、コードの型の名前が一致するか"),
    ("CARRIES-TYPE", "別のコンテキストのドメイン層の型を使うとき、その型が関係の運ぶ値（carries）にあるか"),
    ("GLOSSARY-CODE-NAME", "用語集の code_name と、コードの型の名前が一致するか"),
    ("AC-TEST", "受入基準ごとに、それを名前に持つテストがあるか"),
    ("CONTRACT-VERSION", "公開するイベントの内容が変わったのに、バージョンが上がっていないか"),
    ("EXTERNAL-SNAPSHOT", "外部のシステムの約束のコピーが、仕様が前提にしているハッシュ値と一致するか"),
    ("EXTERNAL-ACL-FIELDS", "外部のシステムの約束の項目を、翻訳する層の型が持っているか"),
    ("EXTERNAL-PUBLISHED", "外部のシステムの約束（uses）が、ほかの案件の model.yaml の公開するイベントと合っているか"),
    ("EXTERNAL-REFRESH", "外部のコピーを取り直す手立て（取得元と、取り直すワークフロー）があるか"),
    ("ENV-ASSUMPTION", "前提にしている環境の挙動（環境契約）が、確認した結果で崩れていないか"),
    ("ENV-DECLARED", "プロセスを起動するコンテキストに、動作で使う環境契約があるか"),
    ("STATE-UNDECLARED", "遷移と終端の状態が、宣言した状態だけを指しているか"),
    ("STATE-UNREACHABLE", "最初の状態から到達できない状態が無いか"),
    ("STATE-DEAD-END", "終端でないのに、出る遷移の無い状態が無いか"),
    ("FLOW-PAIR", "変換の from・to が、両側のモデルの規約と一致しているか"),
    ("FLOW-THROUGH", "流れに沿って変換を接続し、通しの約束が成り立つか"),
    ("FLOW-UNTRANSLATED", "流れが運ぶ値の規約が、変換の宣言なしに変わっていないか"),
    ("ROUTE-CONSISTENT", "同じ 2 つのコンテキストを結ぶ経路ごとの変換の結果が一致するか"),
    ("ROUTE-DECL", "同じ関係に、互いに矛盾する変換が宣言されていないか"),
    ("POLESTAR-CLEAN", "手本コードが、ほかの法則に違反していないか"),
    ("VISUAL-STALE", "AI の目視のハッシュ値が今のソースと一致するか"),
    ("DETAIL-REF", "AI の領域の derives_from が、人の領域にある要素を指しているか"),
    ("DETAIL-STALE", "AI の領域の derives_from のハッシュ値が、今の人の領域と一致するか"),
    ("SIGNOFF-STALE", "記録のある審査・承認が失効していないか"),
    ("PRINCIPLE-UNCHECKED", "確定した原則を、受入基準を持つ要求が参照しているか"),
    ("THRESHOLD-CHANGE", "目標のしきい値を外れた観測記録に、変更要求があるか"),
];

/// 組み込みの法則の ID。
pub fn builtin_ids() -> impl Iterator<Item = &'static str> {
    BUILTIN.iter().map(|(id, _)| *id)
}

/// 組み込みの法則の ID か。
pub fn is_builtin(id: &str) -> bool {
    builtin_ids().any(|known| known == id)
}

/// 組み込みの法則の短い説明。
pub fn builtin_title(id: &str) -> Option<&'static str> {
    BUILTIN.iter().find(|(known, _)| *known == id).map(|(_, title)| *title)
}

/// 案件の法則が無くても誤りにしない、ただ 1 つの書き方。
pub const ALL_PROJECT_LAWS: &str = "project/*";

/// 検査範囲の `laws` の 1 つに当たる法則。組み込みは法則の ID、案件の法則は `project/<ID>`。
/// `builtin/` は省ける。`*` は `builtin/`・`project/` の後ろでも使える。
pub fn laws_matching(pattern: &str, project: Option<&Laws>) -> Vec<String> {
    match pattern.strip_prefix("project/") {
        Some(rest) => project.iter().flat_map(|l| &l.laws).filter(|l| match_glob(rest, &l.id)).map(|l| format!("project/{}", l.id)).collect(),
        None => {
            let rest = pattern.strip_prefix("builtin/").unwrap_or(pattern);
            builtin_ids().filter(|id| match_glob(rest, id)).map(str::to_string).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_by_pattern() {
        assert_eq!(builtin_ids().count(), 33);
        assert_eq!(laws_matching("builtin/*", None).len(), 33);
        assert_eq!(laws_matching("DETAIL-*", None), ["DETAIL-REF", "DETAIL-STALE"]);
        assert!(laws_matching("project/*", None).is_empty());
        assert_eq!(builtin_title("AC-TEST"), Some("受入基準ごとに、それを名前に持つテストがあるか"));
        assert!(!is_builtin("AC-TESTS"));
    }
}
