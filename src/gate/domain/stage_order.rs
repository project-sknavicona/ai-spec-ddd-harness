//! 工程の順による拒否（INV-0703-STAGE）：前の工程の確認が無いのに、次の工程の成果物を書くのを止める。

use crate::observation::domain::code_scope::is_in_scope;
use crate::specification::domain::bundle::{Stage, bundle_names, stage_of_file};
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::confirmed::{SignoffState, SignoffStatus};

/// 工程成果物の名前（`model` など）。
type BundleName = crate::specification::domain::bundle::BundleName;

/// 検査範囲を決める工程で、コンテキストの名前を登録するファイル。中の関係と変換は、strategy の審査で確認する。
const CONTEXT_MAP: &str = "spec/strategic/context-map.yaml";

/// 審査・承認（confirmation）から受け取る、案件の確認の状態。
pub trait ConfirmedStages {
    /// 工程成果物の確認の状態。前の工程の失効も含めて決めたもの。
    fn state(&self, bundle: &BundleName) -> SignoffState;
    /// 審査か承認の記録が、1 つでもあるか。有効かどうかは問わない。
    fn has_record(&self, bundle: &BundleName) -> bool;
    /// 前の見直しと、前の作業の終わりの後に、工程を確認した回数。
    fn rounds_used(&self, stage: Stage) -> i64;
    /// 確認の回数の目安。0 なら、前の工程をまとめて確認しない。
    fn round_limit(&self) -> i64;
}

/// 工程の順の検査。
pub struct StageOrder<'a> {
    pub spec: &'a Spec,
    pub confirmed: &'a dyn ConfirmedStages,
}

impl StageOrder<'_> {
    /// path を今は書けないなら、拒否する理由。
    pub fn refusal(&self, path: &str) -> Option<String> {
        if path == CONTEXT_MAP {
            return None;
        }
        if let Some(stage) = stage_of_file(path) {
            return self.spec_refusal(path, stage);
        }
        if path.starts_with("spec/") || path.starts_with(".sdh/") {
            return None;
        }
        self.code_refusal(path)
    }

    /// 工程 stage で書く仕様のファイル。
    fn spec_refusal(&self, path: &str, stage: Stage) -> Option<String> {
        let needed = BundleName::of_stage(stage.previous()?);
        let state = self.confirmed.state(&needed);
        let now = match state.status {
            SignoffStatus::Valid => return None,
            SignoffStatus::Stale => "失効",
            SignoffStatus::Missing => "まだ",
        };
        let kind = state.kind.text();
        (!self.folds_into(stage)).then(|| format!("{path} を書く前に、{needed} の{kind}が要ります（今は{now}）。sdh status で確認してください"))
    }

    /// 検査範囲のコード。機能仕様があり、その確認が有効なときだけ書ける。
    fn code_refusal(&self, path: &str) -> Option<String> {
        let code = self.spec.field.as_ref()?.value.code.as_ref()?;
        if !is_in_scope(code, path) {
            return None;
        }
        let writable = !self.spec.features.is_empty() && (self.is_valid(Stage::Feature) || self.folds_into(Stage::Verify));
        (!writable).then(|| {
            format!("{path} は検査範囲のコードですが、承認の有効な機能仕様がありません。先に機能仕様の承認を受けてください（sdh status）")
        })
    }

    fn is_valid(&self, stage: Stage) -> bool {
        self.confirmed.state(&BundleName::of_stage(stage)).status == SignoffStatus::Valid
    }

    /// 有効でない前の工程の直しを、工程 writing の確認にまとめられるか。
    /// 一番前の工程の確認の回数が目安に達していて、有効でない工程のすべてに確認の記録があること。
    /// 記録を求める所は、確認をまとめて記録する条件（POL-0602-FOLD）と違う。
    fn folds_into(&self, writing: Stage) -> bool {
        let in_spec = bundle_names(self.spec);
        let is_invalid = |stage: &Stage| in_spec.contains(&BundleName::of_stage(*stage)) && !self.is_valid(*stage);
        let invalid: Vec<Stage> = Stage::ALL.into_iter().filter(|stage| *stage < writing).filter(is_invalid).collect();
        let limit = self.confirmed.round_limit();
        let reached = invalid.first().is_some_and(|first| limit != 0 && self.confirmed.rounds_used(*first) >= limit);
        reached && invalid.iter().all(|stage| self.confirmed.has_record(&BundleName::of_stage(*stage)))
    }
}
