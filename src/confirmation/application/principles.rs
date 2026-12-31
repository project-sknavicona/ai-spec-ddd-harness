//! 原則の確定の状態と、原則が承諾を止める条件（INV-0X9R4KG9-PRINCIPLE-BLOCKS-COMPLETION）。

use std::collections::BTreeMap;

use super::project::ConfirmedProject;
use super::refusal::Refusal;
use crate::confirmation::domain::panel::PANEL_BY;
use crate::confirmation::domain::principle::{PrincipleFingerprint, PrincipleReview, principle_of_entry};
use crate::confirmation::domain::signoff::{Evaluated, RecordedFile, SignedBy, Signoff, Stale, Standing, sorted_by_path};
use crate::foundation::infrastructure::git;
use crate::specification::domain::position::Problem;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::principle::{PRINCIPLES_FILE, PrincipleId};
use crate::specification::domain::reference_check::check_references;
use crate::verdict::application::principles::unchecked_principles;
use crate::verdict::domain::confirmed::SignoffKind;

/// spec/principles.yaml の修正を求める、次にすること。
const FIX_FILE: &str = "AI が spec/principles.yaml を直す";
const EXAMINE: &str = "人が原則を審査する（sdh examine principles）";
const ADD_REFERENCE: &str = "AI が、原則を参照する要求（principles）と受入基準を追加する";
const UNCOUNTED: &str = "原則の審査の記録を確定に数えられません（読めないか、人の端末の審査の記録ではありません）";
const RECONFIRM: &str = "失効した機能仕様と検証の確認をやり直す。どの工程からかは、sdh status に出ます";

/// 原則が承諾を止める理由と、次にすること。
#[derive(Debug, Clone, PartialEq)]
pub struct PrincipleBlock {
    pub reason: String,
    pub next_step: &'static str,
    /// spec/principles.yaml の誤り。未確認の工程が残っていても、先に直す
    pub is_broken_file: bool,
    /// 人の原則の審査が要る
    pub needs_examination: bool,
}

impl ConfirmedProject<'_> {
    /// 原則のファイルも確定の記録も無い案件は、原則について何も表示せず、止めない。
    pub fn has_principles(&self) -> bool {
        let spec = &self.loaded.spec;
        spec.principles.is_some() || spec.principles_unreadable || !matches!(self.principle_record(), Ok(None))
    }

    fn principle_record(&self) -> Result<Option<Signoff>, String> {
        self.records.signoff(SignoffKind::Examination, &BundleName::of_stage(Stage::Principles))
    }

    /// 人の審査でない記録（合議の記録と、まとめて確認した記録）は、確定に数えない。
    fn counted_record(&self) -> Option<Signoff> {
        self.principle_record().ok().flatten().filter(|record| record.by != PANEL_BY && record.via.is_empty())
    }

    /// 今の原則（ID と文のハッシュ値）。書いた順。
    pub fn current_principles(&self) -> Vec<PrincipleFingerprint> {
        let declared = self.loaded.spec.principles.iter().flat_map(|d| &d.value.principles);
        declared.map(|p| PrincipleFingerprint::of_statement(p.principle_id(), &p.confirmed_text())).collect()
    }

    /// 原則の番号と、今の文。
    pub fn principle_statements(&self) -> BTreeMap<String, String> {
        let declared = self.loaded.spec.principles.iter().flat_map(|d| &d.value.principles);
        declared.map(|p| (p.principle_id().number().to_string(), p.confirmed_text())).collect()
    }

    /// 今の原則を、審査の記録と比べた結果。
    pub fn principle_review(&self) -> PrincipleReview {
        let recorded = self.counted_record().map(|record| record.files).unwrap_or_default();
        PrincipleReview::compare(&self.current_principles(), &recorded)
    }

    /// 確定した原則の ID。判定の入力に渡す。
    pub fn confirmed_principles(&self) -> Vec<PrincipleId> {
        self.principle_review().confirmed
    }

    /// spec/principles.yaml を読めないか、SPEC-SCHEMA か SPEC-ID の誤りがある。
    pub fn principles_broken(&self) -> bool {
        let is_here = |file: &str| file == PRINCIPLES_FILE;
        let of_form = self.loaded.form_problems.iter().any(|p| is_here(&p.at.file));
        of_form || check_references(&self.loaded.spec, env!("CARGO_PKG_VERSION")).iter().any(|p| is_here(&p.at.file))
    }

    /// 工程成果物 principles の確認の状態。
    pub(super) fn evaluate_principles(&self) -> Evaluated {
        let kind = SignoffKind::Examination;
        let record = match self.principle_record() {
            Ok(Some(record)) => record,
            Ok(None) => return Evaluated { kind, standing: Standing::Missing, record: None },
            Err(reason) => return Evaluated { kind, standing: Standing::Stale(Stale::because(reason)), record: None },
        };
        let reason = self.principle_record_reason(&record);
        Evaluated { kind, standing: reason.map_or(Standing::Valid, Standing::Stale), record: Some(record) }
    }

    /// 原則の審査の記録が有効でない理由。原則は番号で比べる（キーワードだけの変更は失効にしない）。
    pub(super) fn principle_record_reason(&self, record: &Signoff) -> Option<Stale> {
        if record.by == PANEL_BY || !record.via.is_empty() {
            Some(Stale::because("人の端末の審査でない記録は、原則の確定に数えない"))
        } else if let Some(outdated) = self.outdated(record) {
            Some(outdated)
        } else if self.loaded.spec.principles_unreadable {
            Some(Stale::because(format!("{PRINCIPLES_FILE} を読めない")))
        } else {
            self.pending_reason()
        }
    }

    fn pending_reason(&self) -> Option<Stale> {
        let review = self.principle_review();
        let parts = [("新しい原則", &review.added), ("直した原則", &review.revised), ("削除した原則", &review.deleted)];
        let listed = parts.iter().filter(|(_, ids)| !ids.is_empty()).map(|(label, ids)| format!("{label} {}", joined(ids)));
        review.is_pending().then(|| Stale::because(listed.collect::<Vec<_>>().join("、")))
    }

    /// 機能仕様と検証の確認の記録に加える項目：要求が参照する原則ごとの文のハッシュ値。原則の番号の順。
    pub(super) fn referenced_principle_entries(&self) -> Vec<RecordedFile> {
        let features = self.loaded.spec.features.iter();
        let written: Vec<&String> = features.flat_map(|f| &f.value.requirements).flat_map(|r| &r.principles).collect();
        let mut referenced: Vec<PrincipleFingerprint> = self.current_principles();
        referenced.retain(|p| written.iter().any(|w| p.id.is_referred_by(w)));
        referenced.sort_by(|a, b| a.id.cmp(&b.id));
        referenced.dedup_by(|a, b| a.id.number() == b.id.number());
        referenced.iter().map(PrincipleFingerprint::referenced_by_stage).collect()
    }

    /// 原則を直したか削除したことで失効した、機能仕様と検証の確認。
    pub fn stages_stale_by_principles(&self) -> Vec<BundleName> {
        let stages = [Stage::Feature, Stage::Verify].map(BundleName::of_stage);
        let is_changed = |bundle: &BundleName| {
            let record = self.evaluate(bundle).record;
            record.is_some_and(|record| record.files.iter().any(|f| self.is_rewritten(f)))
        };
        stages.into_iter().filter(is_changed).collect()
    }

    /// 確認の記録の項目が、記録の後に文を直したか削除した原則か。参照をやめただけの原則は含まない。
    pub(super) fn is_rewritten(&self, entry: &RecordedFile) -> bool {
        let is_same = |p: &PrincipleFingerprint| p.referenced_by_stage() == *entry;
        principle_of_entry(&entry.path).is_some() && !self.current_principles().iter().any(is_same)
    }

    /// 原則が承諾を止めているなら、その理由と次にすること。
    pub fn principle_block(&self) -> Option<PrincipleBlock> {
        let block = |reason: String, next_step| {
            Some(PrincipleBlock { reason, next_step, is_broken_file: false, needs_examination: next_step == EXAMINE })
        };
        if self.has_principles() && self.principles_broken() {
            let reason = format!("{PRINCIPLES_FILE} に誤りがあります");
            return Some(PrincipleBlock { reason, next_step: FIX_FILE, is_broken_file: true, needs_examination: false });
        }
        // 数えられない記録があると、削除した原則が分からないので、審査し直すまで止める
        if !matches!(self.principle_record(), Ok(None)) && self.counted_record().is_none() {
            return block(UNCOUNTED.to_string(), EXAMINE);
        }
        let stale = self.stages_stale_by_principles();
        if self.has_principles() {
            let review = self.principle_review();
            if review.is_pending() {
                let pending: Vec<PrincipleId> = [review.added, review.revised, review.deleted].concat();
                return block(format!("確定していない原則があります：{}", joined(&pending)), EXAMINE);
            }
        }
        if !stale.is_empty() {
            let names: Vec<String> = stale.iter().map(BundleName::to_string).collect();
            let reason = format!("原則を直したか削除したことで、{} の確認が失効しています", names.join("・"));
            return block(reason, RECONFIRM);
        }
        let unchecked = unchecked_principles(&self.loaded.spec, &self.confirmed_principles());
        if unchecked.is_empty() {
            return None;
        }
        block(format!("受入基準を持つ要求が参照していない原則があります：{}", joined(&unchecked)), ADD_REFERENCE)
    }
}

/// 審査で表示する原則の候補。
#[derive(Debug, Clone, PartialEq)]
pub struct ShownPrinciple {
    /// 「新しい原則」か「直した原則」
    pub label: &'static str,
    pub id: String,
    pub statement: String,
    pub rationale: String,
    pub doubts: Vec<String>,
}

/// sdh examine principles で表示して記録する内容。
#[derive(Debug, Clone, PartialEq)]
pub struct PrincipleSigning {
    pub who: String,
    pub candidates: Vec<ShownPrinciple>,
    /// 削除した原則の ID
    pub deleted: Vec<String>,
    files: Vec<RecordedFile>,
}

impl ConfirmedProject<'_> {
    /// 原則の審査を始める。書いた本人でもよく、AI レビューの記録・前の工程の確認・review.solo は求めない。
    pub fn start_principle_signing(&self) -> Result<PrincipleSigning, Refusal> {
        if self.principles_broken() {
            let is_here = |p: &&Problem| p.at.file == PRINCIPLES_FILE;
            let references = check_references(&self.loaded.spec, env!("CARGO_PKG_VERSION"));
            let problems = self.loaded.form_problems.iter().chain(&references).filter(is_here);
            let items: Vec<String> = problems.map(|p| format!("{}：{}", p.at, p.message)).collect();
            let text = format!("{PRINCIPLES_FILE} に誤りがあるので、記録できません。直してから審査してください");
            return Err(Refusal::not_ready(text).with_items(&items));
        }
        if self.evaluate_principles().is_valid() {
            return Err(Refusal::not_allowed("原則の審査は有効です。記録の後に原則の文は変わっていないので、もう一度は記録できません（sdh status）"));
        }
        let who = git::user_email(&self.loaded.root);
        if who.is_empty() {
            return Err(Refusal::unusable("確認した人が分かりません。git config user.email を設定してください"));
        }
        let review = self.principle_review();
        let declared = self.loaded.spec.principles.iter().flat_map(|d| &d.value.principles);
        let candidates = declared
            .filter_map(|p| {
                let id = p.principle_id();
                let label = if review.added.contains(&id) {
                    "新しい原則"
                } else if review.revised.contains(&id) {
                    "直した原則"
                } else {
                    return None;
                };
                let (statement, rationale) = (p.confirmed_text(), p.rationale.trim().to_string());
                Some(ShownPrinciple { label, id: p.id.clone(), statement, rationale, doubts: p.doubts.clone() })
            })
            .collect();
        let deleted = review.deleted.iter().map(|id| id.as_str().to_string()).collect();
        let files = self.current_principles().iter().map(PrincipleFingerprint::recorded).collect();
        Ok(PrincipleSigning { who, candidates, deleted, files })
    }

    /// 表示した内容を記録し、記録のパスを返す。
    pub fn save_principle_signing(&self, signing: PrincipleSigning, at: &str, tool_version: &str) -> Result<String, String> {
        let bundle = BundleName::of_stage(Stage::Principles);
        let signed = SignedBy { by: signing.who, at: at.to_string(), tool_version: tool_version.to_string() };
        let record = Signoff::new(SignoffKind::Examination, &bundle, &signed, sorted_by_path(signing.files), None);
        self.records.save_signoff(&bundle, &record)
    }
}

fn joined(ids: &[PrincipleId]) -> String {
    ids.iter().map(PrincipleId::as_str).collect::<Vec<_>>().join("・")
}
