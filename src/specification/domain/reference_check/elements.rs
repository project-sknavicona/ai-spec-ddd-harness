//! モデル・機能仕様・案件の法則・手本コードの検査。

use std::collections::BTreeSet;

use super::ReferenceChecker;
use crate::foundation::domain::path::{base, dir};
use crate::foundation::domain::text::quote;
use crate::specification::domain::environment::is_environment_id;
use crate::specification::domain::feature::Touches;
use crate::specification::domain::model::{Aggregate, Event};
use crate::specification::domain::position::Position;
use crate::specification::domain::vocabulary::{FACT_KINDS, LAW_OBJECT_SELECTORS, LAW_SELECTORS, ROLES, STATUSES};

impl ReferenceChecker<'_> {
    pub(super) fn models(&mut self) {
        for model in &self.spec.models {
            let at = Position::file_only(&model.path);
            let folder = dir(&model.path);
            let (context, folder) = (&model.value.context, base(&folder));
            if !context.is_empty() && context != folder {
                self.id(&at, format!("context {} が、置き場所のフォルダー名 {} と違います", quote(context), quote(folder)));
            }
            self.known_context(&at, context);
            let mut seen = BTreeSet::new();
            for value_object in &model.value.value_objects {
                if !seen.insert(&value_object.name) {
                    self.id(&at, format!("値オブジェクト {} が重複しています", quote(&value_object.name)));
                }
                self.value_objects.insert(&value_object.name);
            }
            for aggregate in &model.value.aggregates {
                self.aggregate(&model.path, aggregate);
            }
            for policy in &model.value.policies {
                let at = self.spec.position_of_id(&policy.id, &model.path);
                self.top_id(&at, &policy.id, "POL");
                self.basis(&at, &policy.basis);
            }
            for event in &model.value.events {
                self.event(&model.path, event);
            }
        }
    }

    fn aggregate(&mut self, path: &str, aggregate: &Aggregate) {
        for invariant in &aggregate.invariants {
            let at = self.spec.position_of_id(&invariant.id, path);
            self.top_id(&at, &invariant.id, "INV");
            self.basis(&at, &invariant.basis);
        }
        // 遷移は、遷移元と遷移先の組で書く。片方だけでは、遷移の法則（STATE-*）が調べられない
        for command in &aggregate.commands {
            let (have, lack) = match (command.from.is_empty(), command.to.is_empty()) {
                (false, true) => ("from", "to"),
                (true, false) => ("to", "from"),
                _ => continue,
            };
            let at = self.spec.positions.of_name_in("command", &command.name, path).cloned().unwrap_or_else(|| Position::file_only(path));
            self.schema(
                &at,
                format!(
                    "集約 {} の操作 {} に {have} だけがあります。遷移は from（遷移元）と to（遷移先）の両方を書きます（{lack} がありません）",
                    aggregate.name, command.name
                ),
            );
        }
    }

    fn event(&mut self, path: &str, event: &Event) {
        let at = self.spec.position_of_name("event", &event.name, path);
        if event.published && event.fields.is_empty() {
            self.schema(
                &at,
                format!("公開するイベント {} には、中身（fields）が必要です。公開の契約の版を確かめるため（CONTRACT-VERSION）", event.name),
            );
        }
        if event.published && event.version < 1 {
            self.schema(&at, format!("公開するイベント {} には、1 以上の版（version）が必要です", event.name));
        }
        let mut seen = BTreeSet::new();
        for field in event.fields.iter().filter(|f| !seen.insert(&f.name)) {
            self.id(&at, format!("イベント {} の項目 {} が重複しています", event.name, quote(&field.name)));
        }
    }

    pub(super) fn features(&mut self) {
        for feature in &self.spec.features {
            let (id, path) = (&feature.value.id, &feature.path);
            let at = self.spec.position_of_id(id, path);
            self.top_id(&at, id, "FEAT");
            self.file_name(&at, path, id);
            self.one_of(&at, "status", &feature.value.status, STATUSES);
            for requirement in &feature.value.requirements {
                let at = self.spec.position_of_id(&requirement.id, path);
                self.child_id(&at, &requirement.id, "REQ", id);
                self.basis(&at, &requirement.basis);
                requirement.touches.iter().for_each(|touches| self.touches(&at, touches));
            }
            for acceptance in &feature.value.acceptance {
                let at = self.spec.position_of_id(&acceptance.id, path);
                self.child_id(&at, &acceptance.id, "AC", id);
                let target = &acceptance.requirement;
                if !target.is_empty() && !feature.value.requirements.iter().any(|r| &r.id == target) {
                    self.id(&at, format!("要求 {} は、この機能仕様にありません", quote(target)));
                }
            }
        }
    }

    fn touches(&mut self, at: &Position, touches: &Touches) {
        self.known_context(at, &touches.context);
        for flow in touches.flows.iter().filter(|flow| !self.spec.flows.iter().any(|f| f.value.id == **flow)) {
            self.id(at, format!("流れ {} はありません", quote(flow)));
        }
        for element in &touches.elements {
            if is_environment_id(element) {
                // 依存として数えるのは contracts だけ
                self.id(at, format!("環境契約 {} は、touches の contracts に書きます", quote(element)));
            } else {
                self.known_element(at, element);
            }
        }
        for contract in touches.contracts.iter().filter(|contract| !self.spec.has_contract(contract)) {
            if self.environment_reference(at, contract) {
                continue;
            }
            self.id(
                at,
                format!(
                    "公開契約 {} はありません（field.yaml の external_contracts か、context-map.yaml の external・public_contracts に書いた名前を書きます）",
                    quote(contract)
                ),
            );
        }
    }

    pub(super) fn project_laws(&mut self) {
        let Some(laws) = &self.spec.laws else { return };
        for law in &laws.value.laws {
            let at = self.spec.position_of_id(&law.id, &laws.path);
            self.top_id(&at, &law.id, "LAW");
            let Some(forbid) = &law.forbid else { continue };
            self.one_of(&at, "forbid の kind", &forbid.kind, FACT_KINDS);
            for (key, value) in &forbid.subject {
                self.law_selector(&at, "subject", key, value, LAW_SELECTORS);
            }
            let object_selectors = [LAW_SELECTORS, LAW_OBJECT_SELECTORS].concat();
            for (key, value) in &forbid.object {
                self.law_selector(&at, "object", key, value, &object_selectors);
            }
        }
    }

    fn law_selector(&mut self, at: &Position, side: &str, key: &str, value: &str, usable: &[&str]) {
        match key {
            _ if !usable.contains(&key) => {
                self.schema(at, format!("{side} の選び方 {} は使えません（使えるのは {}）", quote(key), usable.join("・")));
            }
            "context" => self.known_context(at, value),
            "role" => self.one_of(at, "role", value, ROLES),
            _ => {}
        }
    }

    pub(super) fn polestars(&mut self) {
        let Some(polestars) = &self.spec.polestars else { return };
        let at = Position::file_only(&polestars.path);
        for polestar in polestars.value.polestars.iter().filter(|p| self.spec.missing_polestars.contains(&p.path)) {
            self.id(&at, format!("手本コードのファイル {} がありません", quote(&polestar.path)));
        }
    }
}
