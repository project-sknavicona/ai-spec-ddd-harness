//! コンテキスト・外部のシステム・関係・公開契約・流れの検査。

use std::collections::{BTreeMap, BTreeSet};

use super::ReferenceChecker;
use crate::foundation::domain::text::quote;
use crate::specification::domain::context_map::{External, Relation};
use crate::specification::domain::flow::Flow;
use crate::specification::domain::position::Position;
use crate::specification::domain::published::{SnapshotDigest, is_snapshot_path};
use crate::specification::domain::vocabulary::{RELATION_PATTERNS, ROLES, STATUSES, TRANSLATION_SOURCES};

const CONTEXT_MAP_FILE: &str = "spec/strategic/context-map.yaml";

impl ReferenceChecker<'_> {
    pub(super) fn context_map(&mut self) {
        let Some(map) = &self.spec.context_map else { return };
        for context in &map.value.contexts {
            let at = self.spec.position_of_name("context", &context.name, &map.path);
            if self.contexts.contains_key(context.name.as_str()) {
                self.id(&at, format!("コンテキスト {} が重複しています", quote(&context.name)));
                continue;
            }
            self.contexts.insert(&context.name, context);
            self.one_of(&at, "status", &context.status, STATUSES);
            self.one_of(&at, "role", &context.role, ROLES);
            context.external.iter().for_each(|external| self.external(&at, &context.name, external));
        }
    }

    /// 外部のシステムの約束の書き方。コピーの中身とハッシュ値が合うかは、判定が調べる。
    fn external(&mut self, at: &Position, name: &str, external: &External) {
        let name = quote(name);
        if !external.snapshot.is_empty() && !is_snapshot_path(&external.snapshot) {
            self.schema(at, format!("外部 {name} の写し {} は、spec/external/ の下に置きます（.. や絶対パスは使えません）", quote(&external.snapshot)));
        }
        if !external.digest.is_empty() && !SnapshotDigest::is_well_formed(&external.digest) {
            self.schema(at, format!("外部 {name} の digest {} は、sha256:<16 進 64 桁> の形で書きます", quote(&external.digest)));
        }
        if external.uses.is_empty() {
            self.schema(at, format!("外部 {name} に、使う操作・イベント（uses）がありません。何を使うかが無いと、相手の変更の影響を照合できません"));
        }
        let is_model = self.spec.events_in_snapshot(&external.snapshot).is_some();
        let mut seen = BTreeSet::new();
        for used in &external.uses {
            let item = quote(&used.name);
            if !used.name.is_empty() && !seen.insert(&used.name) {
                self.id(at, format!("外部 {name} の uses に、{item} が重複しています"));
            }
            if used.fields.is_empty() {
                self.schema(at, format!("外部 {name} の {item} に、使う項目（fields）がありません"));
            }
            if used.r#type.is_empty() {
                self.schema(at, format!("外部 {name} の {item} に、翻訳する層の型の名前（type）がありません（EXTERNAL-ACL-FIELDS が照合する）"));
            }
            if is_model && used.version.is_none() {
                self.schema(
                    at,
                    format!(
                        "外部 {name} の {item} に、前提にするイベントの版（version）がありません。写しが ほかの案件の model.yaml のときは必須です（EXTERNAL-PUBLISHED が照合する）"
                    ),
                );
            }
        }
    }

    /// 公開契約のコンテキストと、名前の重なり。依存は名前で指すので、同じ名前が 2 つあると、どちらに依存するかが決まらない。
    pub(super) fn public_contracts(&mut self) {
        let spec = self.spec;
        let used = spec.field.iter().flat_map(|f| f.value.external_contracts.iter().flatten().map(|c| ("externalcontract", &c.name, &c.contexts, &f.path)));
        let public = spec.context_map.iter().flat_map(|m| m.value.public_contracts.iter().flatten().map(|c| ("publiccontract", &c.name, &c.contexts, &m.path)));
        for (kind, name, contexts, path) in used.chain(public) {
            let at = spec.position_of_name(kind, name, path);
            contexts.iter().for_each(|context| self.known_context(&at, context));
        }
        let mut seen = BTreeSet::new();
        let repeated: BTreeSet<&str> = spec.contracts().into_iter().map(|(name, _)| name).filter(|name| !name.is_empty() && !seen.insert(*name)).collect();
        for name in repeated {
            let kind = if spec.positions.of_name("externalcontract", name).is_some() { "externalcontract" } else { "publiccontract" };
            let at = spec.position_of_name(kind, name, CONTEXT_MAP_FILE);
            self.id(&at, format!("公開契約 {} が重複しています（external_contracts・external・public_contracts を通して、違う名前にします）", quote(name)));
        }
    }

    pub(super) fn relations(&mut self) {
        let Some(map) = &self.spec.context_map else { return };
        for relation in &map.value.relations {
            let at = self.spec.position_of_id(&relation.id, &map.path);
            self.top_id(&at, &relation.id, "REL");
            self.known_context(&at, &relation.upstream);
            self.known_context(&at, &relation.downstream);
            self.one_of(&at, "pattern", &relation.pattern, RELATION_PATTERNS);
            self.one_of(&at, "status", &relation.status, STATUSES);
            relation.carries.iter().for_each(|value| self.known_value_object(&at, value));
            for translation in &relation.translations {
                let at = self.spec.position_of_id(&translation.id, &map.path);
                self.top_id(&at, &translation.id, "TR");
                self.one_of(&at, "source", &translation.source, TRANSLATION_SOURCES);
                self.basis(&at, &translation.basis);
                if !translation.value.is_empty() && !relation.carries.contains(&translation.value) {
                    self.id(&at, format!("変換の値 {} は、関係 {} の carries にありません", quote(&translation.value), relation.id));
                }
            }
        }
    }

    pub(super) fn flows(&mut self) {
        let relations: BTreeMap<&str, &Relation> =
            self.spec.context_map.iter().flat_map(|m| &m.value.relations).map(|r| (r.id.as_str(), r)).collect();
        for flow in &self.spec.flows {
            let at = self.spec.position_of_id(&flow.value.id, &flow.path);
            self.top_id(&at, &flow.value.id, "FLOW");
            self.file_name(&at, &flow.path, &flow.value.id);
            self.one_of(&at, "status", &flow.value.status, STATUSES);
            if !flow.value.carries.is_empty() {
                self.known_value_object(&at, &flow.value.carries);
            }
            self.flow_steps(&Position::file_only(&flow.path), &flow.value, &relations);
            for promise in &flow.value.end_to_end {
                let at = self.spec.position_of_id(&promise.id, &flow.path);
                self.top_id(&at, &promise.id, "E2E");
            }
        }
    }

    fn flow_steps(&mut self, at: &Position, flow: &Flow, relations: &BTreeMap<&str, &Relation>) {
        for (i, step) in flow.steps.iter().enumerate() {
            self.known_context(at, &step.context);
            if i == 0 {
                if !step.via.is_empty() {
                    self.id(at, "流れの最初のステップに via は書けません".into());
                }
                continue;
            }
            if step.via.is_empty() {
                self.schema(at, format!("流れの {} 番目のステップ（{}）に via がありません", i + 1, step.context));
                continue;
            }
            let Some(relation) = relations.get(step.via.as_str()) else {
                self.id(at, format!("関係 {} は context-map.yaml にありません", quote(&step.via)));
                continue;
            };
            let before = &flow.steps[i - 1].context;
            if &relation.upstream != before || relation.downstream != step.context {
                self.id(
                    at,
                    format!(
                        "関係 {} は {before} → {} を結んでいません（{} → {} です）",
                        step.via, step.context, relation.upstream, relation.downstream
                    ),
                );
            }
        }
    }
}
