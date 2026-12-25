//! 判定が受け取る、確認（confirmation）の値：確認の状態と方法・受容・残した指摘。
//! 値を入れるのは confirmation で、ここには値の型だけを置く（ADR-0003-JUDGE-INPUT）。

use super::finding::WaiverKey;

/// 工程成果物の名前（`model`・`change:CHG-0001` など）。
type BundleName = crate::specification::domain::bundle::BundleName;

/// 確認の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignoffKind {
    /// 審査（examine）
    Examination,
    /// 承認（approve）
    Approval,
}

impl SignoffKind {
    /// メッセージで使う名前。
    pub fn text(self) -> &'static str {
        match self {
            SignoffKind::Examination => "審査",
            SignoffKind::Approval => "承認",
        }
    }

    /// 確認するコマンドの名前（`sdh examine` など）。
    pub fn command(self) -> &'static str {
        match self {
            SignoffKind::Examination => "examine",
            SignoffKind::Approval => "approve",
        }
    }
}

/// 確認が、今の内容に対して有効か。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignoffStatus {
    /// 有効
    Valid,
    /// 失効
    Stale,
    /// まだ確認していない
    Missing,
}

/// 工程成果物 1 つの、確認の状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignoffState {
    pub bundle: BundleName,
    /// 状態を調べた確認の種類
    pub kind: SignoffKind,
    pub status: SignoffStatus,
    /// 失効した理由。失効でなければ空
    pub reason: String,
    /// `kind` の記録を置くファイルのパス。記録が無ければ None。記録の種類が `kind` と違うときは、そのファイルが無いことがある
    pub record: Option<String>,
    /// 記録の後に変わったファイル
    pub changed: Vec<String>,
}

/// 工程成果物 1 つの、確認の方法（審査で済むか、承認が要るか）。影響範囲で、確認し直す方法を示すのに使う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignoffMethod {
    pub bundle: BundleName,
    pub kind: SignoffKind,
}

/// 受容の記録 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaiverEntry {
    pub key: WaiverKey,
    pub reason: String,
    /// 見直しの期限（YYYY-MM-DD。この日までは受容済み）。無ければ空
    pub until: String,
}

/// 受容の記録のすべて。記録を読めなければ、その理由。
pub type WaiverEntries = Result<Vec<WaiverEntry>, String>;

/// 残した指摘への対応の区分。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftFindingAnswer {
    /// まだ対応していない
    Open,
    /// 意図どおりなので直さない
    Declined,
    /// 指摘の誤り
    FalsePositive,
    /// 記録に書かれた、上の 3 つに当たらない文字
    Other(String),
}

/// AI レビューで、直さずに残した指摘。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftFinding {
    /// レビューした工程成果物
    pub bundle: BundleName,
    pub reviewer: String,
    pub summary: String,
    /// 指摘の位置。無ければ空
    pub at: String,
    pub answer: LeftFindingAnswer,
    /// 直さない理由。未対応なら空
    pub reason: String,
}
