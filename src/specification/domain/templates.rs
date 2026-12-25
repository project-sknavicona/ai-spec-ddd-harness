//! ひな型の文面。作った直後に sdh check のエラーが出ない形にし、書く途中の項目には「（…を書く）」と書いておく。

use super::identifier::number_part;
use super::vocabulary::CHANGE_CAUSES;

/// 新しい案件の仕様（sdh init）。パスと中身。
pub const INIT_FILES: [(&str, &str); 3] = [
    (
        "spec/field.yaml",
        r#"format: sdh/field@1
contexts: [main]          # 検査するコンテキスト
laws: [builtin/*, project/*]
flows: [FLOW-*]
# code:
#   include: [src/**]
#   readers:
#     - { lang: go, by: telescope }
#   contexts:
#     - { match: "src/main/domain/**", context: main, layer: domain }
"#,
    ),
    ("spec/harness.yaml", "format: sdh/harness@1\nmin_tool_version: 0.1.0\n"),
    (
        "spec/strategic/context-map.yaml",
        "format: sdh/context-map@1
contexts:
  - name: main
    title: （コンテキストの名前を書く）
    # status: live            # 本番で起動したら書く（書く途中・承認済みは、sdh コマンドが審査・承認の記録から決める）
",
    ),
];

/// ストーリーの 3 つの言葉。空のものは、書くことを示す文にする。
#[derive(Debug, Clone, Default)]
pub struct StoryWords {
    pub who: String,
    pub want: String,
    pub so_that: String,
}

pub fn story(id: &str, words: &StoryWords) -> String {
    let value = |written: &str, hint: &str| match written.trim() {
        "" => hint.to_string(),
        text => double_quoted(&text.replace(['\n', '\r'], " ")),
    };
    format!(
        "format: sdh/story@1\nid: {id}\ntitle: （ストーリーを短く言い表す名前）\nas: {}\nwant: {}\nso_that: {}\n# questions:               # 進める中で人に聞いた問いと答え（人が求めているものをはっきりさせる問いだけ）\n#   - {{ stage: feature, q: …, a: … }}\n",
        value(&words.who, "（誰として。人の言葉のまま）"),
        value(&words.want, "（何をしたい。人の言葉のまま）"),
        value(&words.so_that, "（なぜなら。人の言葉のまま）"),
    )
}

pub fn feature(id: &str) -> String {
    let num = number_part(id).trim_start_matches("FEAT-");
    format!(
        "format: sdh/feature@1
id: {id}
title: （機能の名前を書く）
purpose: （何のための機能か。誰の、どんな困りごとを解くか）
# stories: [STORY-…]         # この機能が応えるストーリー（sdh story tree で関連を見られる）
requirements:
  - id: REQ-{num}-01          # 後ろに、この要求を表すキーワードを付ける（例：REQ-{num}-01-SOCKET）
    ears: （〜とき、システムは〜しなければならない）
    rationale: （なぜ要るかを書く）
    # basis:                   # 理由が法令・契約・規格・内部の規則によるときだけ、出典を書く（任意）
    #   - {{ kind: law, ref: … }}   # kind は law / contract / standard / internal-rule
    # touches:                 # 触れる要素を書くと、曖昧な仕様（SPEC-BLUR）の警告が消える
    #   context: …
    #   elements: […]
    #   flows: […]
    #   contracts: […]         # 依存する公開契約の名前（field.yaml の external_contracts など）
acceptance:
  - id: AC-{num}-01           # 要求と同じキーワードを付ける（例：AC-{num}-01-SOCKET）。テストは、キーワードを除いた番号（AC-{num}-01）で指してよい
    requirement: REQ-{num}-01
    given: （前提を書く）
    when: （操作を書く）
    then: （結果を書く）
"
    )
}

/// context は最初のステップのコンテキスト、value_object は流れが運ぶ値。
pub fn flow(id: &str, context: &str, value_object: &str) -> String {
    format!(
        "format: sdh/flow@1
id: {id}
title: （流れの名前を書く）
carries: {value_object}               # 流れが運ぶ値オブジェクト
steps:
  - context: {context}
  # - context: …
  #   via: REL-…            # 前のステップから来る関係
# end_to_end:               # 通しの約束（必ず聞く）
#   - id: E2E-…
#     statement: …
#     tolerance: 0
#     rationale: …
"
    )
}

/// 変更要求のひな型に入れる値。
#[derive(Debug, Clone, Default)]
pub struct ChangeWords {
    /// 影響する要素（コンマ区切り）
    pub affects: String,
    /// 出典（コンマ区切り）
    pub sources: String,
    /// 原因の種類。空なら、書くことを示すコメントを残す
    pub cause: String,
    /// もとになったストーリーの ID。空なら書かない
    pub story: String,
}

pub fn change(id: &str, words: &ChangeWords) -> String {
    let causes = CHANGE_CAUSES.join(" / ");
    let cause = match words.cause.as_str() {
        "" => format!("# cause:                  # 原因の種類。出典から決めて、行頭の # を取って書く：{causes}"),
        cause => format!("cause: {cause:<17} # 原因の種類：{causes}"),
    };
    let story = if words.story.is_empty() { String::new() } else { format!("story: {}\n", words.story) };
    let list = |written: &str, item: fn(&str) -> String| written.split(',').map(|x| item(x.trim())).collect::<Vec<_>>().join(", ");
    format!(
        "format: sdh/change@1\nid: {id}\ntitle: （変更の名前を書く）\n{story}sources: [{}]\nkind: modify              # add / modify / shrink / remove\n{cause}\naffects: [{}]\n# rollback:               # ロールバックの方法。変えた後に問題が出たとき、どうロールバックするか（一人で通す＝書いた本人の審査で確認するときは必須）\nrationale: （なぜ変えるかを書く）\n",
        list(&words.sources, flow_item),
        list(&words.affects, str::to_string),
    )
}

pub fn observation(id: &str) -> String {
    format!(
        "format: sdh/observation@1\nid: {id}\ntitle: （分かったことを書く）\nsource: （出典：障害・問い合わせ・計測と日付）\nrelates_to: []\n# measurements:            # 目標（品質の目標・運用の項目）の値を測ったとき\n#   - {{ target: QLT-…, value: … }}\n"
    )
}

/// 設計判断（ADR）。先頭の YAML は sdh が読む部分。today は `YYYY-MM-DD`。
pub fn decision(id: &str, today: &str) -> String {
    format!(
        "---\nformat: sdh/decision@1\nid: {id}\ntitle: （判断の名前）\nrelates_to: []          # 関わる法則の ID・要素の ID や名前・コンテキストの名前\nrejected: []            # 選ばなかった案：- {{ option: …, reason: … }}\n---\n# {id} （判断の名前）\n\n- 日付：{today}\n\n## 背景\n\n## 選んだもの\n\n## 選ばなかったもの\n\n## 結果\n"
    )
}

/// 一覧（`[a, b]`）の中の 1 つの値。記号を含む語（`#123`・`GH: 12`・`@me` など）と数は、引用符で囲む。
fn flow_item(word: &str) -> String {
    let is_plain = word.starts_with(char::is_alphanumeric)
        && !word.contains([':', '#', '[', ']', '{', '}', '"', '\'', '\\'])
        && word.parse::<f64>().is_err();
    if is_plain { word.to_string() } else { double_quoted(word) }
}

fn double_quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}
