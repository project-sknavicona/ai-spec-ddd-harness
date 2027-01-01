//! 判定（verdict）のアプリケーション層。判定を実行する関数は [`judge::judge`] の 1 つだけである。
//! 基点と比べるときは、今と基点の入力を 1 回ずつ判定し、
//! [`Report::compared_with`](crate::verdict::domain::report::Report::compared_with) に基点の指摘と保留した指摘を渡す。
//! 影響範囲は [`impact::impact`]、要判断事項は [`decision_points::decision_points`]。どちらも、判定の結果を値で受け取る。
//! 値を集めて呼ぶのは confirmation の 1 か所だけである。

pub mod principles;
pub mod decision_points;
pub mod impact;
pub mod judge;
