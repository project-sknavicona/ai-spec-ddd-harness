//! 判定の入力（ADR-0003-JUDGE-INPUT の表）。判定は、ここにある値だけで結果を決める（POL-0501-PURE）。

use crate::specification::domain::principle::PrincipleId;
use super::confirmed::{LeftFinding, SignoffMethod, SignoffState, SignoffStatus, WaiverEntries};
use crate::attestation::domain::current_receipt::CurrentReceipt;
use crate::attestation::domain::environment_record::EnvironmentRecords;
use crate::observation::domain::fact::Fact;
use crate::observation::domain::unobserved::Unobserved;
use crate::observation::domain::visual_entry::VisualEntry;
use crate::specification::domain::bundle::{Bundle, Stage};
use crate::specification::domain::detail::Detail;
use crate::specification::domain::position::Problem;
use crate::specification::domain::spec::Spec;

/// 判定の入力のすべて。値を集めるのは confirmation の 1 か所だけで、gate と showcase もそれを使う。
#[derive(Debug, Clone)]
pub struct JudgeInput {
    /// 読み込んだ仕様
    pub spec: Spec,
    /// 仕様の形の誤り（形・語彙・ID・参照のすべて）。見つけた順
    pub problems: Vec<Problem>,
    /// 基点。指定していなければ None
    pub base: Option<Baseline>,
    /// 詳細（`spec/detail/` のファイル）
    pub details: Vec<Detail>,
    /// 工程成果物ごとのファイル。前の工程は、名前の [`previous`](crate::specification::domain::bundle::BundleName::previous) で分かる
    pub bundles: Vec<Bundle>,
    pub observed: Observed,
    /// 今のコミットの受領証。見つからない理由と、コミットしていないファイルを含む。集めていなければ None
    pub receipt: Option<CurrentReceipt>,
    /// 環境の名前ごとの、環境の記録
    pub environments: EnvironmentRecords,
    /// 工程成果物ごとの確認の状態。工程の順
    pub signoffs: Vec<SignoffState>,
    /// 確定した原則の ID（POL-0502）
    pub confirmed_principles: Vec<PrincipleId>,
    /// 工程成果物ごとの確認の方法
    pub signoff_methods: Vec<SignoffMethod>,
    pub waivers: WaiverEntries,
    /// 実装と検証の AI レビューで残した指摘
    pub left_findings: Vec<LeftFinding>,
    /// 今日の日付（YYYY-MM-DD）。受け取っていなければ None
    pub today: Option<String>,
    /// 実行している sdh のバージョン
    pub tool_version: String,
}

/// 基点：比較の相手にする git のコミット。
#[derive(Debug, Clone)]
pub struct Baseline {
    /// `--base` に書いたコミットの名前（`HEAD` など）
    pub commit: String,
    /// 基点の仕様。そのコミットに仕様が無ければ None
    pub spec: Option<Spec>,
}

/// 観測の結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Observed {
    /// 仕様・コード解析・目視の観測事実。[`sort_facts`](crate::observation::domain::fact::sort_facts) の順
    pub facts: Vec<Fact>,
    pub unobserved: Vec<Unobserved>,
    /// テストを読むコード解析を実行したか。実行していなければ、受入基準とテストの結び付きは分からない
    pub tests_read: bool,
    /// 目視 1 件ごとの状態。古いものと誤りのあるものを含む。ファイルのパスと行の順
    pub visual: Vec<VisualEntry>,
    /// 目視のファイルごとの件数。パスの順
    pub visual_files: Vec<VisualFileCount>,
}

/// 目視のファイル 1 つと、その中の目視の件数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualFileCount {
    pub path: String,
    /// 空でない行の数。UTF-8 として読めなければ 0
    pub entries: usize,
}

impl JudgeInput {
    /// 仕様だけの入力。ほかの値は、無いか空にする。
    pub fn of_spec(spec: Spec, problems: Vec<Problem>, tool_version: &str) -> JudgeInput {
        JudgeInput {
            spec,
            problems,
            base: None,
            details: vec![],
            bundles: vec![],
            observed: Observed::default(),
            receipt: None,
            environments: EnvironmentRecords::new(),
            signoffs: vec![],
            signoff_methods: vec![],
            confirmed_principles: vec![],
            waivers: Ok(vec![]),
            left_findings: vec![],
            today: None,
            tool_version: tool_version.to_string(),
        }
    }

    /// 比較する基点の仕様。基点を指定していないか、基点に仕様が無ければ None。
    pub fn base_spec(&self) -> Option<&Spec> {
        self.base.as_ref()?.spec.as_ref()
    }

    /// 工程の確認の記録があるか。失効した記録と、読めない記録を含む。
    pub fn has_record(&self, stage: Stage) -> bool {
        self.signoffs.iter().any(|s| s.bundle.stage() == stage && s.status != SignoffStatus::Missing)
    }

    /// 工程の確認が有効か。
    pub fn is_confirmed(&self, stage: Stage) -> bool {
        self.signoffs.iter().any(|s| s.bundle.stage() == stage && s.status == SignoffStatus::Valid)
    }
}
