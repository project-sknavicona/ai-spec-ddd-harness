//! 受領証（attestation）のドメイン層：テストの結果の読み取りと、受領証の規則。
//! ファイル・git・時刻・プロセスには触れず、値か関数を受け取って計算する。
//!
//! | 知りたいこと | 使うもの |
//! |---|---|
//! | 受領証（集約 Receipt）の項目、受入基準に結び付いたテスト、確認した値の有無 | [`receipt::Receipt`]・[`receipt::Receipt::tests_of`]・[`receipt::Receipt::has_evidence`] |
//! | 実行の結果から受領証を作る | [`receipt::Receipt::of_run`]・[`receipt::TestRun`] |
//! | 結び付きの無い古い受領証に、結び付きを補う | [`receipt::Receipt::fill_links`] |
//! | 受領証の JSON を書く・読む | [`receipt_json::write`]・[`receipt_json::read`] |
//! | 判定と資料に渡す、今のコミットの受領証の状態（ADR-0003 の入力） | [`current_receipt::CurrentReceipt`]・[`current_receipt::ReceiptState`] |
//! | 今のコミットの受領証を探す規則（方針 ReceiptCarryOver） | [`carry_over::find_receipt`]・[`carry_over::FoundReceipt`]・[`carry_over::NoReceipt`] |
//! | テスト 1 件の結果、受入基準ごとの結果 | [`outcome::TestOutcome`]・[`outcome::AcceptanceResult`] |
//! | 仕様に書いた受入基準の ID | [`acceptance_id::AcceptanceId`] |
//! | 受入基準とテストの結び付き（観測事実 tested_by から） | [`test_link::links_from_facts`]・[`test_link::TestLink`] |
//! | テストの結果の形式と読み方 | [`test_output::TestReadings`]・[`test_output::go_test`]・[`test_output::cargo_test`]・[`test_output::junit`] |
//! | カバレッジ | [`coverage::Coverage`]・[`coverage::Covered`] |
//! | 静的解析の指摘 | [`lint::Lint`]・[`lint::LintFinding`] |
//! | 再実行するテストの選び方（方針 SamePick） | [`same_pick::pick`] |
//! | 再実行のコマンドと、結果の照合（方針 RerunFilter） | [`rerun_filter::rerunnable_tests`]・[`rerun_filter::rerun_command`]・[`rerun_filter::mismatches`] |
//! | 環境の記録（環境契約を確認した結果）と、崩れている環境契約 | [`environment_record::EnvironmentRecord`]・[`environment_record::EnvironmentRecord::broken`] |
//! | 環境の記録の JSON を書く・読む | [`environment_json::write`]・[`environment_json::read`] |
//! | 環境の記録に、受け入れる結果と、残す前の結果を決める | [`environment_update::update`] |
//! | ツールが書いたパスを、案件からの相対パスに直す | [`project_paths::ProjectPaths`] |
//!
//! 案件のフォルダーと git を使う入口は、[`crate::attestation::application`] にある。

pub mod acceptance_id;
pub mod carry_over;
pub mod coverage;
pub mod current_receipt;
pub mod environment_json;
pub mod environment_record;
pub mod environment_update;
pub mod json_field;
pub mod lint;
pub mod outcome;
pub mod project_paths;
pub mod receipt;
pub mod receipt_json;
pub mod rerun_filter;
pub mod same_pick;
pub mod test_link;
pub mod test_output;
pub mod test_place;
