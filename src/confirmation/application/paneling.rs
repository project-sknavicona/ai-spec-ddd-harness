//! AI の合議で確認する手続き：合議にかけてよいかを調べ、票と結果を記録する。

use super::project::ConfirmedProject;
use super::refusal::Refusal;
use crate::confirmation::domain::delegation::{Delegation, DelegationState};
use crate::confirmation::domain::panel::{MAX_ROUNDS, PANEL_BY, Panel, PanelInput, Tally};
use crate::confirmation::domain::resolution::Resolution;
use crate::confirmation::domain::review::required_reviewers;
use crate::confirmation::domain::signoff::{RecordedFile, SignedBy, Signoff, kind_of_stage};
use crate::foundation::infrastructure::git;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::record_place::PANELS_DIR;
use crate::verdict::domain::decision_point::DecisionPoint;

/// 合議にかけてよいと分かった工程成果物。
pub struct PanelTurn {
    pub bundle: BundleName,
    /// 根拠にする委任
    pub delegation: Delegation,
    /// 続けて何回目の合議か
    pub round: i64,
}

impl ConfirmedProject<'_> {
    /// 合議にかけてよいかを、判定の結果が要らない範囲で調べる。
    pub fn start_panel(&self, bundle: &BundleName) -> Result<PanelTurn, Refusal> {
        if bundle.stage() == Stage::Principles {
            return Err(Refusal::not_allowed("原則は AI の合議で確定しません。人が審査で確定します（sdh examine principles）"));
        }
        if git::is_merging(&self.loaded.root) {
            return Err(Refusal::not_allowed(
                "git のマージの途中です。先にマージをコミットしてください（途中で書いた合議の記録は、sdh merge-records で置き換わって消えます）",
            ));
        }
        if let DelegationState::Expired(deadline) = self.delegation_state() {
            return Err(Refusal::not_allowed(format!(
                "AI に任せた期限（{deadline}）が過ぎています。AI の合議で続けるには、人に端末で sdh delegate を実行してもらってください。審査・承認は人に頼むこともできます（sdh status）"
            )));
        }
        let Some(delegation) = self.usable_delegation() else {
            return Err(Refusal::not_allowed(
                "AI に任されていません（sdh delegate の記録が無いか、使い終わったか、承諾されたか、やめられています）。審査・承認は人に頼んでください（sdh status）",
            ));
        };
        let current = self.evaluate(bundle);
        if current.is_valid() {
            return Err(Refusal::not_allowed(format!(
                "工程成果物 {bundle} の{}は有効です。確認し直すことはありません（sdh status）",
                current.kind.text()
            )));
        }
        if let Some(previous) = bundle.previous().filter(|previous| !self.is_valid(previous)) {
            return Err(Refusal::not_allowed(format!(
                "前の工程 {previous} の確認が有効ではありません。先に {previous} を確認してください（sdh panel --from <票> {previous}）"
            )));
        }
        let panel_file = bundle.record_file(PANELS_DIR);
        if self.records.has_conflict_marker(&panel_file) {
            return Err(Refusal::not_ready(format!(
                "{panel_file} に git の衝突の印（<<<<<<<）が残っていて、続けて通らなかった回数が分かりません。人に、マージの前のコミットから合議の記録を戻してもらってください"
            )));
        }
        let round = self.records.panel(bundle).ok().flatten().map_or(1, |last| last.next_round());
        if round > MAX_ROUNDS {
            return Err(Refusal::not_ready(format!(
                "{bundle} は、AI の合議で {MAX_ROUNDS} 回続けて通りませんでした。直し続けずに、人に確認してもらいます（sdh {} {bundle}）。合議の記録：{}",
                kind_of_stage(bundle.stage()).command(),
                panel_file
            )));
        }
        if !required_reviewers(bundle.stage()).is_empty() {
            let problems = self.review_problems(bundle);
            if !problems.is_empty() {
                return Err(Refusal::not_ready(format!("{bundle} を AI の合議にかけるには、AI レビューの記録が要ります")).with_items(&problems));
            }
        }
        self.check_verify_receipt(bundle)?;
        Ok(PanelTurn { bundle: bundle.clone(), delegation, round })
    }

    /// 残っている要判断事項を、合議の理由でそのままでよいとする対処。前にそのままでよいとした項目は除く。
    /// 理由の無い項目が 1 つでもあれば、受け付けない（INV-0612-MAJORITY）。
    pub fn panel_answers(&self, bundle: &BundleName, points: &[DecisionPoint], input: &PanelInput, at: &str) -> Result<Vec<Resolution>, Refusal> {
        let past = self.records.resolutions(bundle).ok();
        let is_settled = |point: &&DecisionPoint| past.as_ref().is_some_and(|past| past.settled(&point.key).is_some());
        let (mut answers, mut missing) = (vec![], vec![]);
        for point in points.iter().filter(|point| !is_settled(point)) {
            match input.reason_for(&point.key.to_string()) {
                Some(reason) => answers.push(Resolution::accepted(&point.key, &point.title, reason, PANEL_BY, at, "panel")),
                None => missing.push(format!("{}（{}）", point.key, point.title)),
            }
        }
        if missing.is_empty() {
            return Ok(answers);
        }
        let text = format!(
            "残っている要判断事項のうち、そのままでよいとする理由が items に無いものがあります（直すか、合議の理由を書く。鍵は sdh resolve {bundle} で見られる）："
        );
        Err(Refusal::not_ready(text).with_items(&missing))
    }

    /// 票と結果を記録する。
    pub fn save_votes(&self, turn: &PanelTurn, tally: Tally, input: PanelInput, signed: &SignedBy, files: Vec<RecordedFile>) -> Result<String, String> {
        let panel = Panel::new(&turn.bundle, &turn.delegation, turn.round, tally, signed, files, input.votes);
        self.records.save_panel(&turn.bundle, &panel)
    }

    /// 通った合議の、審査・承認の記録と対処の記録を書く。
    pub fn save_panel_signoff(
        &self,
        bundle: &BundleName,
        signed: &SignedBy,
        files: Vec<RecordedFile>,
        answers: Vec<Resolution>,
    ) -> Result<Vec<String>, String> {
        let stage = bundle.stage();
        let record = Signoff::new(kind_of_stage(stage), bundle, signed, files, self.next_round(stage));
        let mut saved = vec![self.records.save_signoff(bundle, &record)?];
        if !answers.is_empty() {
            saved.push(self.add_resolutions(bundle, answers)?);
        }
        Ok(saved)
    }
}
