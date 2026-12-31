//! 判定（verdict）のドメイン層：入力の値だけから、法則の指摘と合否を決める。
//! ファイル・環境変数・時刻・ネットワーク・プロセスは使わない（POL-0501-PURE）。
//! 判定を実行する入口は [`crate::verdict::application::judge`]、結果を表示する処理は [`crate::verdict::presentation`] にある。
//!
//! | 知りたいこと | 使うもの |
//! |---|---|
//! | 判定の入力のすべて | [`input::JudgeInput`]・[`input::Baseline`]・[`input::Observed`] |
//! | 確認（confirmation）から受け取る値：確認の状態と方法・受容・残した指摘 | [`confirmed`] |
//! | 判定の結果（集約 Report）・合否・指摘の並び | [`report::Report`]・[`report::Verdict`]・[`report::FieldInfo`] |
//! | 指摘 1 件 | [`finding::Finding`] |
//! | まだ無い名前の、保留した指摘 | [`deferred::DeferredFinding`] |
//! | 受容した警告かを見分ける鍵、基点にもあった指摘かを見分ける鍵 | [`finding::WaiverKey`]・[`finding::ComparisonKey`] |
//! | 基点の結果との比較（解消・新規・継続・干渉の候補） | [`comparison::Comparison`]・[`comparison::Interference`] |
//! | 法則の一覧と実行する順、必ず実行する法則 | [`law::run_laws`]・[`law::ALWAYS_ON`] |
//! | 法則 1 つずつの判定 | [`laws`] |
//! | 金額の端数処理・規約・経路の計算・反例の探索で試す入力 | [`flow_calc`] |
//! | 環境契約の、環境ごとの状態 | [`environment_state::environment_states`] |
//! | 影響範囲（集約 Impact）・確認し直す工程成果物 | [`impact::Impact`]・[`impact::reconfirmation`] |
//! | 仕様を書く工程（1〜4）を、要素やファイルから決める | [`step::Step`] |
//! | 要判断事項（集約 DecisionPoint）とその鍵 | [`decision_point::DecisionPoint`]・[`decision_point::resolution_key::ResolutionKey`] |
//! | 不備の訂正の集計 | [`correction::Corrections`] |
//! | 受容を警告に当てはめる | [`waiver::apply_waivers`] |
//! | 指摘に設計判断（ADR）を添える | [`decision_link::link_decisions`]・[`decision_link::relates`] |

pub mod principle;
pub mod comparison;
pub mod confirmed;
pub mod correction;
pub mod decision_link;
pub mod decision_point;
pub mod deferred;
pub mod environment_state;
pub mod finding;
pub mod flow_calc;
pub mod impact;
pub mod input;
pub mod law;
pub mod laws;
pub mod report;
pub mod step;
pub mod waiver;
