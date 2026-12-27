//! harness.yaml・field.yaml・用語集の検査。

use std::collections::BTreeSet;

use super::ReferenceChecker;
use crate::foundation::domain::text::quote;
use crate::foundation::domain::yaml_node::Kind;
use crate::specification::domain::builtin_law::ALL_PROJECT_LAWS;
use crate::specification::domain::document::Document;
use crate::specification::domain::environment::{
    BY_MANUAL, BY_NONE, BY_RUNTIME, BY_VERSION, EnvironmentContract, USED_IN, VERIFY_METHODS, is_environment_id, is_environment_name,
};
use crate::specification::domain::field::{Field, FieldCode};
use crate::specification::domain::harness::{Rework, Solo};
use crate::specification::domain::position::Position;
use crate::specification::domain::vocabulary::{
    ANALYZED_LANGS, COBOL_FORMATS, ENCODINGS, LANG_NETCOBOL, READ_BY_ANALYSIS, READ_BY_VISUAL, READER_METHODS, SOLO_STAGES, parse_version,
};

impl ReferenceChecker<'_> {
    pub(super) fn harness(&mut self, tool_version: &str) {
        let Some(harness) = &self.spec.harness else { return };
        let at = Position::file_only(&harness.path);
        if let Some(review) = &harness.value.review {
            review.solo.iter().for_each(|solo| self.solo(&at, solo));
            review.rework.iter().for_each(|rework| self.rework(&at, rework));
        }
        self.min_version(&at, &harness.value.min_tool_version, tool_version);
    }

    fn solo(&mut self, at: &Position, solo: &Solo) {
        for stage in solo.stages.iter().filter(|stage| !SOLO_STAGES.contains(&stage.as_str())) {
            self.schema(at, format!("review.solo.stages の {} は使えません（使えるのは {}）", quote(stage), SOLO_STAGES.join("・")));
        }
        for _ in solo.trusted.iter().filter(|who| who.trim().is_empty()) {
            self.schema(at, "review.solo.trusted に、空の値があります（git の user.email を書く）".into());
        }
        let limits = [("max_contexts", solo.max_contexts), ("max_corrections", solo.max_corrections), ("max_rounds", solo.max_rounds)];
        self.not_negative(at, "review.solo", &limits);
    }

    fn rework(&mut self, at: &Position, rework: &Rework) {
        self.not_negative(at, "review.rework", &[("rounds", rework.rounds), ("max_stages", rework.max_stages)]);
        let percents = [("diff_percent", rework.diff_percent), ("root_percent", rework.root_percent), ("feature_percent", rework.feature_percent)];
        for (name, _) in percents.iter().filter(|(_, value)| value.is_some_and(|n| !(0..=100).contains(&n))) {
            self.schema(at, format!("review.rework.{name} は 0 から 100 までの数（百分率）です"));
        }
    }

    fn not_negative(&mut self, at: &Position, group: &str, values: &[(&str, Option<i64>)]) {
        for (name, _) in values.iter().filter(|(_, value)| value.is_some_and(|n| n < 0)) {
            self.schema(at, format!("{group}.{name} は 0 以上の数です"));
        }
    }

    /// 仕様が求めるバージョンより古い sdh でないか（POL-0201-MIN-VERSION）。
    fn min_version(&mut self, at: &Position, needed: &str, tool_version: &str) {
        if needed.is_empty() {
            return;
        }
        match (parse_version(needed), parse_version(tool_version)) {
            (None, _) => self.schema(at, format!("min_tool_version {} の形が違います（例：0.1.0）", quote(needed))),
            (Some(need), Some(have)) if have < need => {
                self.schema(at, format!("sdh コマンドの版 {tool_version} は、min_tool_version {needed} より古いので使えません"));
            }
            _ => {}
        }
    }

    pub(super) fn field(&mut self) {
        let Some(field) = &self.spec.field else { return };
        let at = Position::file_only(&field.path);
        for context in &field.value.contexts {
            self.known_context(&at, context);
        }
        for pattern in &field.value.laws {
            if pattern != ALL_PROJECT_LAWS && self.spec.laws_matching(pattern).is_empty() {
                self.id(
                    &at,
                    format!(
                        "laws の {} に当たる法則がありません。組み込みの法則は builtin/<ID>、案件の法則（spec/laws.yaml）は project/<ID> で書きます（ID のキーワードも省かない。* も使えます）",
                        quote(pattern)
                    ),
                );
            }
        }
        field.value.code.iter().for_each(|code| self.field_code(&at, code));
        self.days(&at, "environment_max_age_days", field.value.environment_max_age_days);
        self.spec.environment_contracts().iter().for_each(|contract| self.environment_contract(&field.path, contract));
        self.empty_lists(field);
    }

    /// 環境契約の、空の一覧（[]）を書いた項目。項目ごと無いものは、形の検査が調べる。
    fn empty_lists(&mut self, field: &Document<Field>) {
        let contracts = self.spec.environment_contracts();
        if contracts.iter().all(|c| !c.used_in.is_empty() && !c.environments.is_empty()) {
            return;
        }
        let Some(tree) = field.tree() else { return };
        let written = tree.get("environment_contracts").map(|n| n.content.as_slice()).unwrap_or_default();
        for (contract, node) in contracts.iter().zip(written) {
            for item in ["used_in", "environments"] {
                if node.get(item).is_some_and(|list| list.kind == Kind::Seq && list.content.is_empty()) {
                    let at = self.spec.position_of_id(&contract.id, &field.path);
                    self.schema(&at, format!("環境契約 {} の {item} が空です", contract.id));
                }
            }
        }
    }

    fn days(&mut self, at: &Position, item: &str, days: Option<i64>) {
        if days.is_some_and(|days| days < 1) {
            self.schema(at, format!("{item} は 1 以上の整数です"));
        }
    }

    /// 環境契約 1 件（POL-0206-ENV-FORM）。必須の文字列の項目と、番号の重複は、ほかの要素と同じ検査が調べる。
    fn environment_contract(&mut self, path: &str, contract: &EnvironmentContract) {
        let id = &contract.id;
        let at = self.spec.position_of_id(id, path);
        self.top_id(&at, id, "ENV");
        contract.used_in.iter().for_each(|scene| self.scene(&at, scene));
        if contract.is_used_at_runtime() && contract.contexts.iter().all(|context| context.trim().is_empty()) {
            self.schema(&at, format!("環境契約 {id} は動作（runtime）で使うので、使うコンテキスト（contexts）が必要です"));
        }
        contract.contexts.iter().for_each(|context| self.known_context(&at, context));
        self.environment_names(&at, contract);
        self.days(&at, "max_age_days", contract.max_age_days);
        let Some(verify) = &contract.verify else { return };
        self.one_of(&at, "verify の by", &verify.by, VERIFY_METHODS);
        let (needed, written) = match verify.by.as_str() {
            BY_MANUAL => ("手順（procedure）", &verify.procedure),
            BY_RUNTIME => ("通知の方法（notice）", &verify.notice),
            BY_NONE => ("理由（reason）", &verify.reason),
            BY_VERSION => ("前提のバージョン（version）", &contract.version),
            _ => return,
        };
        if written.trim().is_empty() {
            self.schema(&at, format!("環境契約 {id} の検証の手段（{}）には、{needed} が必要です", verify.by));
        }
    }

    /// 使う場面。空の文字列も、使えない値として示す。
    fn scene(&mut self, at: &Position, scene: &str) {
        if !USED_IN.contains(&scene) {
            self.schema(at, format!("used_in {} は使えません（使えるのは {}）", quote(scene), USED_IN.join("・")));
        }
    }

    fn environment_names(&mut self, at: &Position, contract: &EnvironmentContract) {
        let mut seen = BTreeSet::new();
        for name in &contract.environments {
            if !is_environment_name(name) {
                self.schema(at, format!("環境の名前 {} は使えません（英小文字か数字で始め、英小文字・数字・ハイフンで書きます）", quote(name)));
            }
            if !seen.insert(name) {
                self.schema(at, format!("環境契約 {} の environments に、{} が重複しています", contract.id, quote(name)));
            }
        }
    }

    /// 環境契約の ID の書き方なら、その環境契約があるかを調べて true を返す。ほかの参照先なら false。
    pub(super) fn environment_reference(&mut self, at: &Position, id: &str) -> bool {
        if !is_environment_id(id) {
            return false;
        }
        if self.spec.environment_contract(id).is_none() {
            let message = "はありません（field.yaml の environment_contracts に書いた ID を、キーワードも含めて書きます）";
            self.id(at, format!("環境契約 {} {message}", quote(id)));
        }
        true
    }

    fn field_code(&mut self, at: &Position, code: &FieldCode) {
        for reader in &code.readers {
            self.one_of(at, "readers の by", &reader.by, READER_METHODS);
            if reader.by == READ_BY_ANALYSIS {
                self.one_of(at, "コード解析で読む言語", &reader.lang, ANALYZED_LANGS);
            }
            self.one_of(at, "encoding", &reader.encoding, ENCODINGS);
            if reader.by == READ_BY_VISUAL && reader.extensions.is_empty() {
                self.schema(at, format!("目視で読む言語 {} には、ファイルの拡張子（extensions）が必要です", quote(&reader.lang)));
            }
            if reader.lang == LANG_NETCOBOL {
                self.one_of(at, "NetCOBOL の format", &reader.format, COBOL_FORMATS);
            }
        }
        for place in &code.contexts {
            self.known_context(at, &place.context);
            let layers = self.contexts.get(place.context.as_str()).map(|c| c.layers.as_slice()).unwrap_or_default();
            if !layers.is_empty() && !layers.contains(&place.layer) {
                self.id(at, format!("層 {} は、コンテキスト {} の layers にありません", quote(&place.layer), quote(&place.context)));
            }
        }
    }

    pub(super) fn glossary(&mut self) {
        let Some(glossary) = &self.spec.glossary else { return };
        let at = Position::file_only(&glossary.path);
        for meaning in glossary.value.terms.iter().flat_map(|t| &t.meanings) {
            self.known_context(&at, &meaning.context);
        }
    }
}
