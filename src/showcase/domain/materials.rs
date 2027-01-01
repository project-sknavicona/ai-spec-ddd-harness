//! 資料が受け取る値。集めるのは呼び出し側で、資料はここにある値だけを表示する（方針 ShowOnly）。
//! 審査・承認・レビュー・対処の記録は confirmation が読み、ここの型に入れて渡す。

use std::collections::BTreeMap;

use super::figure_speech::Reading;
use crate::attestation::domain::receipt::Receipt;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::confirmed::{SignoffKind, SignoffState, SignoffStatus};
use crate::verdict::domain::decision_point::DecisionPoint;
use crate::verdict::domain::environment_state::EnvironmentState;

/// 工程成果物の名前（`model`・`change:CHG-0001` など）。
type BundleName = crate::specification::domain::bundle::BundleName;
/// 要判断事項の鍵。前の対処を、同じ項目に添えるのに使う。
type ResolutionKey = crate::verdict::domain::decision_point::resolution_key::ResolutionKey;
/// 記録したファイルのハッシュ値。前回の内容を git から取り出すのに使う。
type ContentDigest = crate::specification::domain::content_digest::ContentDigest;
/// 受入基準の ID。テストの結果を引くのに使う。
type AcceptanceId = crate::attestation::domain::acceptance_id::AcceptanceId;

/// 資料 1 式の材料。
#[derive(Debug, Clone, Default)]
pub struct Materials {
    pub spec: Spec,
    /// 資料を作れる工程成果物。工程の順
    pub stages: Vec<StageMaterial>,
    /// すべての工程成果物の、確認の状態。工程の順
    pub signoffs: Vec<Signoff>,
    /// 環境契約の、環境ごとの状態
    pub environments: Vec<EnvironmentState>,
    /// 審査・承認を、AI の合議に任せているか
    pub delegated: bool,
    /// AI に任せた作業の、人の承諾
    pub completion: CompletionGuide,
    /// 案件で決めた、読み上げの読み
    pub readings: Vec<Reading>,
    /// テストのコード。合格の根拠として抜き出す。キーはパス
    pub test_sources: BTreeMap<String, String>,
    /// AI の目視の記録のファイル（`.sdh/visual/`）
    pub visual_files: Vec<SourceText>,
}

/// 資料を見る人（sdh explain を実行した人）から見た、AI に任せた作業の承諾。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompletionGuide {
    /// 今、見る人が承諾できる作業
    pub own: Option<CompletableWork>,
    /// ほかの人の承諾を待っている作業の、ストーリーと任せた人
    pub others: Vec<(String, String)>,
    /// 人が審査する原則（原則の候補か、削除した原則）があるか
    pub has_principles_to_examine: bool,
}

/// 承諾できる作業。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompletableWork {
    pub story: String,
    /// AI の合議に使える期限の日時。まだ始まっていなければ空
    pub deadline: String,
    /// 期限が過ぎているか
    pub is_expired: bool,
}

/// 工程成果物 1 つの材料。
#[derive(Debug, Clone)]
pub struct StageMaterial {
    pub name: BundleName,
    /// 要判断事項。画面の番号は、この順に 1 から付ける
    pub points: Vec<DecisionPoint>,
    /// 工程成果物のファイル。パスの順
    pub files: Vec<SourceText>,
    /// 検証の結果。実装と検証だけが持つ
    pub verified: Option<Verified>,
    /// 要判断事項への、前の対処。古い順
    pub resolutions: Vec<PastResolution>,
}

/// ファイル 1 つのパスと中身。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceText {
    pub path: String,
    pub text: String,
}

/// 工程成果物の確認の状態と、その記録。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signoff {
    pub state: SignoffState,
    /// 状態のもとになった記録。無いか、読めなければ None
    pub record: Option<SignoffRecord>,
}

/// 審査・承認の記録。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignoffRecord {
    pub kind: SignoffKind,
    pub by: String,
    pub at: String,
    pub files: Vec<RecordedFile>,
}

/// 記録したファイルと、そのときのハッシュ値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedFile {
    pub path: String,
    pub digest: ContentDigest,
}

/// 要判断事項への対処の記録。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastResolution {
    /// 記録に書いてある鍵。場所に空白を含むこともあり、利用者が書ける形より広いので、文字列のまま持つ
    pub key: String,
    /// 直したか。偽なら、そのままでよいとした
    pub fixed: bool,
    /// 直した内容か、そのままでよい理由。書いていなければ空
    pub note: String,
    pub by: String,
    pub at: String,
}

/// 見比べる基点の材料。前回の審査・承認の内容か、変更要求を書く前のコミットの内容から作る。
#[derive(Debug, Clone)]
pub struct Baseline {
    pub materials: Materials,
    pub stage: StageMaterial,
    /// コミットの ID か、「前回の承認（日時）の記録」のような文
    pub label: String,
}

/// 検証の結果。受領証が今のコミットのものでないことも、そのまま示す。
#[derive(Debug, Clone, Default)]
pub struct Verified {
    /// 今のコミットの受領証（記録だけを変えたコミットをさかのぼったものを含む）
    pub receipt: Option<Receipt>,
    /// receipt が無いときの、いちばん新しい受領証。確認の根拠にはならない
    pub latest: Option<Receipt>,
    /// receipt があったコミット
    pub commit: String,
    /// receipt が無い理由
    pub missing: String,
    /// 今のコミット
    pub head: String,
    pub review: Option<ReviewRecord>,
    /// receipt のコミットより後のコミット。新しい順
    pub later: Vec<LaterCommit>,
}

/// 受領証より後のコミット。記録だけを足したものかを、人が確かめるために出す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaterCommit {
    pub id: String,
    pub subject: String,
    pub files: Vec<String>,
}

/// AI レビューの記録。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewRecord {
    pub round: i64,
    pub at: String,
    pub reviewers: Vec<ReviewerFindings>,
}

/// レビュアー 1 つが残した指摘。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewerFindings {
    pub reviewer: String,
    pub findings: Vec<RemainingFinding>,
}

/// 直さずに残した指摘。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemainingFinding {
    pub summary: String,
    /// 指摘の位置。無ければ空
    pub at: String,
    /// 記録に書いてある対応（`open`・`declined`・`false_positive`）
    pub answer: String,
    pub reason: String,
}

/// 確認が要るのに、まだ対応を決めていない指摘の印。
pub const ANSWER_OPEN: &str = "open";

impl Materials {
    /// 工程成果物の材料。資料を作れなければ None。
    pub fn stage(&self, name: &BundleName) -> Option<&StageMaterial> {
        self.stages.iter().find(|stage| stage.name == *name)
    }

    pub fn signoff(&self, name: &BundleName) -> Option<&Signoff> {
        self.signoffs.iter().find(|signoff| signoff.state.bundle == *name)
    }

    /// 確認の状態。受け取っていなければ、まだ確認していないものとする。
    pub fn status(&self, name: &BundleName) -> SignoffStatus {
        self.signoff(name).map_or(SignoffStatus::Missing, |signoff| signoff.state.status)
    }

    /// 状態を調べた確認の種類。受け取っていなければ承認とする。
    pub fn signoff_kind(&self, name: &BundleName) -> SignoffKind {
        self.signoff(name).map_or(SignoffKind::Approval, |signoff| signoff.state.kind)
    }

    pub fn is_confirmed(&self, name: &BundleName) -> bool {
        self.status(name) == SignoffStatus::Valid
    }

    /// まだ有効でない前の工程。工程の順。
    pub fn unconfirmed_before(&self, name: &BundleName) -> Vec<BundleName> {
        let mut unconfirmed: Vec<BundleName> =
            std::iter::successors(name.previous(), BundleName::previous).filter(|earlier| !self.is_confirmed(earlier)).collect();
        unconfirmed.reverse();
        unconfirmed
    }

    /// 仕様のすべての受入基準の、機能仕様の ID と受入基準の ID。機能仕様の順。
    pub fn acceptances(&self) -> Vec<(&str, &str)> {
        let features = self.spec.features.iter().map(|d| &d.value);
        features.flat_map(|f| f.acceptance.iter().map(|a| (f.id.as_str(), a.id.as_str()))).collect()
    }

    /// 製品の名前（context-map.yaml の name）。書いていなければ None。
    pub fn system_name(&self) -> Option<&str> {
        self.spec.context_map.as_ref().map(|d| d.value.name.trim()).filter(|name| !name.is_empty())
    }
}

impl StageMaterial {
    pub fn has_file(&self, path: &str) -> bool {
        self.files.iter().any(|file| file.path == path)
    }

    /// 今のコミットの受領証。
    pub fn receipt(&self) -> Option<&Receipt> {
        self.verified.as_ref()?.receipt.as_ref()
    }

    /// 要判断事項への前の対処。古い順。
    pub fn resolutions_of(&self, key: &ResolutionKey) -> Vec<&PastResolution> {
        let key = key.to_string();
        self.resolutions.iter().filter(|resolution| resolution.key == key).collect()
    }
}

impl Verified {
    /// 画面に出す受領証。今のコミットのものが無ければ、いちばん新しいもの。
    pub fn shown_receipt(&self) -> Option<&Receipt> {
        self.receipt.as_ref().or(self.latest.as_ref())
    }

    /// 今のコミットのものでない受領証を出すか。
    pub fn shows_old_receipt(&self) -> bool {
        self.receipt.is_none() && self.latest.is_some()
    }
}

impl ReviewRecord {
    /// まだ対応を決めていない指摘の数。
    pub fn open(&self) -> usize {
        self.reviewers.iter().flat_map(|r| &r.findings).filter(|f| f.answer == ANSWER_OPEN).count()
    }
}

/// 受入基準の結果の名前（`pass` など）。受領証に無ければ None。
pub fn result_of<'a>(receipt: &'a Receipt, id: &str) -> Option<&'a str> {
    receipt.results.get(&AcceptanceId::new(id)).map(|result| result.name())
}
