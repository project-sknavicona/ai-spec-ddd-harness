//! 語彙・ID・参照の検査。形の検査（schema）の後に、ファイルをまたいで調べる。
//!
//! | モジュール | 調べるもの |
//! |---|---|
//! | `settings` | harness.yaml・field.yaml・用語集 |
//! | `strategy` | コンテキスト・外部のシステム・関係・公開契約・流れ |
//! | `elements` | モデル・機能仕様・案件の法則・手本コード |
//! | `records` | 変更要求・観測記録・ストーリー・設計判断・目標 |

mod elements;
mod records;
mod settings;
mod strategy;

use std::collections::{BTreeMap, BTreeSet};

use super::context_map::{Basis, Context};
use super::identifier::{number_part, split_child, split_top};
use super::position::{LAW_ID, LAW_SCHEMA, Position, Problem};
use super::spec::Spec;
use super::vocabulary::BASIS_KINDS;
use crate::foundation::domain::path::{base, ext};
use crate::foundation::domain::text::quote;

/// 語彙・ID・参照の誤りを、ファイル・行の順に返す。同じ行の誤りは、調べた順に並べる。
/// tool_version は、実行している sdh のバージョン（POL-0201-MIN-VERSION）。
pub fn check_references(spec: &Spec, tool_version: &str) -> Vec<Problem> {
    let mut checker = ReferenceChecker { spec, contexts: BTreeMap::new(), value_objects: BTreeSet::new(), problems: vec![] };
    checker.harness(tool_version);
    checker.duplicate_ids();
    checker.context_map();
    checker.field();
    checker.public_contracts();
    checker.glossary();
    checker.models();
    checker.relations();
    checker.flows();
    checker.features();
    checker.project_laws();
    checker.polestars();
    checker.changes();
    checker.targets();
    checker.observations();
    checker.stories();
    checker.decisions();
    checker.principles();
    checker.problems.sort_by(|a, b| a.at.cmp(&b.at));
    checker.problems
}

struct ReferenceChecker<'a> {
    spec: &'a Spec,
    /// 名前 → コンテキスト（重複していれば最初のもの）
    contexts: BTreeMap<&'a str, &'a Context>,
    /// どれかのモデルにある値オブジェクトの名前
    value_objects: BTreeSet<&'a str>,
    problems: Vec<Problem>,
}

impl ReferenceChecker<'_> {
    fn schema(&mut self, at: &Position, message: String) {
        self.problems.push(Problem { law: LAW_SCHEMA, at: at.clone(), message, is_missing_value_object: false });
    }

    fn id(&mut self, at: &Position, message: String) {
        self.problems.push(Problem { law: LAW_ID, at: at.clone(), message, is_missing_value_object: false });
    }

    /// 使える値の決まった項目を調べる。書いていなければ何もしない。
    fn one_of(&mut self, at: &Position, what: &str, value: &str, allowed: &[&str]) {
        if value.is_empty() || allowed.contains(&value) {
            return;
        }
        let value_shown = quote(value);
        let message = if what == "status" && matches!(value, "draft" | "approved") {
            format!(
                "status {value_shown} は書きません。書く途中か承認済みかは、審査・承認の記録から sdh コマンドが決めます（status に書くのは live・deprecated だけ。書く途中なら status を書かない）"
            )
        } else {
            format!("{what} {value_shown} は使えません（使えるのは {}）", allowed.join("・"))
        };
        self.schema(at, message);
    }

    /// 根拠の種類を調べる。種類と参照先が書いてあるかは、形の検査が調べる。
    fn basis(&mut self, at: &Position, basis: &[Basis]) {
        for b in basis {
            self.one_of(at, "basis の kind", &b.kind, BASIS_KINDS);
        }
    }

    /// 要素の ID の形と種類（`INV` など）を調べる。
    fn top_id(&mut self, at: &Position, id: &str, kind: &str) {
        if id.is_empty() {
            return;
        }
        match split_top(id) {
            None => self.id(at, format!("ID {} の形が違います（{kind}-<番号>。番号は、sdh new が付ける 8 文字か、4 桁以上の数字。後ろに -<英大文字のキーワード> を付けてよい）", quote(id))),
            Some((written, _)) => self.id_kind(at, id, written, kind),
        }
    }

    /// 要求と受入基準の ID の形と種類、機能仕様 parent と番号が揃っているかを調べる。
    fn child_id(&mut self, at: &Position, id: &str, kind: &str, parent: &str) {
        if parent.is_empty() {
            return self.top_id(at, id, kind);
        }
        if id.is_empty() {
            return;
        }
        let Some((written, number)) = split_child(id) else {
            return self.id(
                at,
                format!("ID {} の形が違います（{kind}-<機能仕様の番号>-<2 桁以上の番号>。後ろに -<英大文字のキーワード> を付けてよい）", quote(id)),
            );
        };
        self.id_kind(at, id, written, kind);
        if split_top(parent).is_some_and(|(_, parent_number)| parent_number != number) {
            self.id(at, format!("ID {} の番号が、機能仕様 {parent} の番号と揃っていません", quote(id)));
        }
    }

    fn id_kind(&mut self, at: &Position, id: &str, written: &str, kind: &str) {
        if written != kind {
            self.id(at, format!("ID {} の種類が違います（ここでは {kind}-）", quote(id)));
        }
    }

    /// ファイル名が ID と揃っているか（FLOW-0001.yaml の中の ID は FLOW-0001）。
    fn file_name(&mut self, at: &Position, path: &str, id: &str) {
        let name = base(path);
        if !id.is_empty() && name.strip_suffix(ext(path)).unwrap_or(name) != id {
            self.id(at, format!("ファイル名 {} と ID {} が揃っていません", quote(name), quote(id)));
        }
    }

    fn known_context(&mut self, at: &Position, name: &str) {
        if !name.is_empty() && !self.contexts.contains_key(name) {
            self.id(at, format!("コンテキスト {} は context-map.yaml にありません", quote(name)));
        }
    }

    fn known_element(&mut self, at: &Position, element: &str) {
        if !self.spec.has_element(element) {
            self.id(at, format!("要素 {} は仕様にありません", quote(element)));
        }
    }

    /// モデルが 1 つも無い間は、値オブジェクトの名前を調べない。
    fn known_value_object(&mut self, at: &Position, name: &str) {
        if !self.spec.models.is_empty() && !self.value_objects.contains(name) {
            let message = format!("値オブジェクト {} は、どのモデルにもありません", quote(name));
            self.problems.push(Problem { law: LAW_ID, at: at.clone(), message, is_missing_value_object: true });
        }
    }

    /// 同じ ID と、キーワードだけを変えた同じ番号（INV-0203-UNIQUE-NUMBER）。
    fn duplicate_ids(&mut self) {
        let spec = self.spec;
        let mut by_number: BTreeMap<&str, Vec<(&str, &Position)>> = BTreeMap::new();
        for (id, places) in spec.positions.ids() {
            by_number.entry(number_part(id)).or_default().push((id, &places[0]));
            for again in &places[1..] {
                self.id(again, format!("ID {} が重複しています（最初は {}）", quote(id), places[0]));
            }
        }
        for (number, ids) in by_number {
            if let [_, (_, second), ..] = ids[..] {
                let written: Vec<&str> = ids.iter().map(|(id, _)| *id).collect();
                self.id(second, format!("番号 {number} を、キーワードを変えて 2 度使っています（{}）", written.join("・")));
            }
        }
    }
}
