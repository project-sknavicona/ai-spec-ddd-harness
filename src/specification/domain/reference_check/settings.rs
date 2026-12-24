//! harness.yaml・field.yaml・用語集の検査。

use super::ReferenceChecker;
use crate::foundation::domain::text::quote;
use crate::specification::domain::builtin_law::ALL_PROJECT_LAWS;
use crate::specification::domain::field::FieldCode;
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
