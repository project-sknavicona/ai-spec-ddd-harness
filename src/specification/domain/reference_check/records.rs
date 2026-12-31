//! 変更要求・観測記録・ストーリー・設計判断・目標の検査。

use std::collections::BTreeSet;

use super::ReferenceChecker;
use crate::foundation::domain::text::quote;
use crate::specification::domain::builtin_law::is_builtin;
use crate::specification::domain::position::Position;
use crate::specification::domain::principle::PrincipleId;
use crate::specification::domain::vocabulary::{CHANGE_CAUSES, CHANGE_KINDS, STATUSES};

impl ReferenceChecker<'_> {
    /// ID の形と、ファイル名が揃っているかを調べ、ID の位置を返す。
    fn file_id(&mut self, path: &str, id: &str, kind: &str) -> Position {
        let at = self.spec.position_of_id(id, path);
        self.top_id(&at, id, kind);
        self.file_name(&at, path, id);
        at
    }

    pub(super) fn changes(&mut self) {
        for change in &self.spec.changes {
            let at = self.file_id(&change.path, &change.value.id, "CHG");
            self.one_of(&at, "kind", &change.value.kind, CHANGE_KINDS);
            self.one_of(&at, "cause", &change.value.cause, CHANGE_CAUSES);
            for source in &change.value.sources {
                if source.starts_with("OBS-") && self.spec.positions.of_id(source).is_none() {
                    self.id(&at, format!("観測記録 {} はありません", quote(source)));
                }
            }
            for element in change.value.affects.iter().filter(|element| !self.spec.has_contract(element)) {
                if !self.environment_reference(&at, element) {
                    self.known_element(&at, element);
                }
            }
        }
    }

    pub(super) fn targets(&mut self) {
        for (path, target) in self.spec.targets() {
            let is_goal = self.spec.quality.as_ref().is_some_and(|q| q.path == path);
            let at = self.spec.position_of_id(&target.id, path);
            self.top_id(&at, &target.id, if is_goal { "QLT" } else { "OPS" });
            self.one_of(&at, "status", &target.status, STATUSES);
            match target.threshold.as_ref().map(|t| (t.min, t.max)) {
                Some((None, None)) => self.schema(&at, format!("{} のしきい値（threshold）に min も max もありません", target.id)),
                Some((Some(min), Some(max))) if min > max => {
                    self.schema(&at, format!("{} のしきい値は、min（{min}）が max（{max}）より大きくなっています", target.id));
                }
                _ => {}
            }
            target.relates_to.iter().for_each(|element| self.known_element(&at, element));
        }
    }

    pub(super) fn observations(&mut self) {
        let targets: BTreeSet<&str> = self.spec.targets().map(|(_, t)| t.id.as_str()).collect();
        for observation in &self.spec.observations {
            let at = self.file_id(&observation.path, &observation.value.id, "OBS");
            observation.value.relates_to.iter().for_each(|element| self.known_element(&at, element));
            for measured in observation.value.measurements.iter().map(|m| &m.target) {
                if !measured.is_empty() && !targets.contains(measured.as_str()) {
                    self.id(&at, format!("目標 {} は quality.yaml・operations.yaml にありません", quote(measured)));
                }
            }
        }
    }

    /// 原則の ID の形、もとになったストーリー、要求が指す原則を調べる（POL-0X9R4KJ7）。
    /// 原則のファイルが読めない間は、要求が指す先を調べられないので、調べない。
    pub(super) fn principles(&mut self) {
        let spec = self.spec;
        let declared = spec.principles.iter().flat_map(|d| d.value.principles.iter().map(move |p| (d, p)));
        for (document, principle) in declared {
            let at = spec.position_of_id(&principle.id, &document.path);
            self.top_id(&at, &principle.id, "PRN");
            principle.stories.iter().for_each(|story| self.known_story(&at, story));
        }
        if spec.principles_unreadable {
            return;
        }
        let known: Vec<PrincipleId> = spec.principle_ids();
        for feature in &spec.features {
            for requirement in &feature.value.requirements {
                let at = spec.position_of_id(&requirement.id, &feature.path);
                for written in requirement.principles.iter().filter(|w| !known.iter().any(|id| id.is_referred_by(w))) {
                    self.id(&at, format!("原則 {} は principles.yaml にありません", quote(written)));
                }
            }
        }
    }

    pub(super) fn stories(&mut self) {
        for story in &self.spec.stories {
            self.file_id(&story.path, &story.value.id, "STORY");
        }
        for feature in &self.spec.features {
            let at = self.spec.position_of_id(&feature.value.id, &feature.path);
            feature.value.stories.iter().for_each(|story| self.known_story(&at, story));
        }
        for change in self.spec.changes.iter().filter(|c| !c.value.story.is_empty()) {
            let at = self.spec.position_of_id(&change.value.id, &change.path);
            self.known_story(&at, &change.value.story);
        }
    }

    fn known_story(&mut self, at: &Position, id: &str) {
        if !self.spec.stories.iter().any(|s| s.value.id == id) {
            self.id(at, format!("ストーリー {} はありません", quote(id)));
        }
    }

    /// 設計判断の relates_to には、法則の ID（組み込み・案件）と、仕様の要素の ID・名前を書ける。
    pub(super) fn decisions(&mut self) {
        for decision in &self.spec.decisions {
            let at = self.file_id(&decision.path, &decision.value.id, "ADR");
            for related in &decision.value.relates_to {
                if !is_builtin(related) && !self.spec.has_element(related) {
                    self.id(&at, format!("関わるもの {} は、法則にも仕様の要素にもありません", quote(related)));
                }
            }
        }
    }
}
