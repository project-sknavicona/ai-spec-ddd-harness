//! 受領証（attestation）のアプリケーション層：テストを実行して受領証を残し、後のコンテキストに渡す。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | テストのコマンドを実行し、受領証を保存する | [`attest::attest`] |
//! | 受領証のテストの一部を再実行し、結果を照合する | [`recheck::recheck`] |
//! | 今のコミットの受領証の状態を得る（判定の入力、承認の確認、資料） | [`receipts::current_receipt`] |
//! | 今のコミットの受領証があるかだけを調べる | [`receipts::find_receipt`] |
//! | 最も新しい受領証を得る（資料に示すためだけ） | [`receipts::latest_receipt`] |
//! | 古い受領証の結び付きを、受領証ごとに 1 回だけ求める | [`old_links::OldLinks`] |
//! | 仕様のすべての受入基準の ID | [`receipts::acceptance_ids`] |

pub mod attest;
pub mod old_links;
pub mod receipts;
pub mod recheck;
