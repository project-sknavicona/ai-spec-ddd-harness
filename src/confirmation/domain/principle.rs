//! 原則の確定（INV-0X9R4KFA-PRINCIPLE-HUMAN-ONLY）。確定は原則ごとに決め、記録には ID と文のハッシュ値の一覧を持つ。

use super::signoff::RecordedFile;
use crate::foundation::domain::digest::sha256_labeled;

type PrincipleId = crate::specification::domain::principle::PrincipleId;

/// 審査の記録の項目のパスの先頭。後ろに原則の ID を付ける。
const RECORDED: &str = "spec/principles.yaml#";

/// 原則 1 つの、確定の対象：ID と、文のハッシュ値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principle {
    pub id: PrincipleId,
    pub statement_hash: String,
}

impl Principle {
    /// text は、改行を LF にし、前後の空白と改行を除いた文。
    pub fn of_statement(id: PrincipleId, text: &str) -> Principle {
        Principle { id, statement_hash: sha256_labeled(text.as_bytes()) }
    }

    /// 原則の審査の記録に書く項目。
    pub fn recorded(&self) -> RecordedFile {
        RecordedFile { path: format!("{RECORDED}{}", self.id.as_str()), blob: self.statement_hash.clone() }
    }

    /// 機能仕様と検証の確認の記録に書く項目（INV-0X9R4KH8-PRINCIPLE-STALE-RELATED）。
    /// キーワードだけを直しても同じ原則なので、番号だけを書く。
    pub fn referenced_by_stage(&self) -> RecordedFile {
        RecordedFile { path: format!("{RECORDED}{}", self.id.number()), blob: self.statement_hash.clone() }
    }
}

/// 確認の記録の項目が、原則の文のハッシュ値なら、その原則の ID。
pub fn principle_of_entry(path: &str) -> Option<&str> {
    path.strip_prefix(RECORDED)
}

/// 今の原則を、審査の記録と比べた結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PrincipleReview {
    /// 記録に無い原則（新しいもの）
    pub added: Vec<PrincipleId>,
    /// 記録した後に文を直した原則
    pub revised: Vec<PrincipleId>,
    /// 記録にあるのに、今は無い原則
    pub deleted: Vec<PrincipleId>,
    /// 記録と同じ文の原則
    pub confirmed: Vec<PrincipleId>,
}

impl PrincipleReview {
    /// 記録が無ければ、recorded は空にする。
    pub fn compare(current: &[Principle], recorded: &[RecordedFile]) -> PrincipleReview {
        let entries: Vec<(PrincipleId, &str)> =
            recorded.iter().filter_map(|f| Some((PrincipleId::new(principle_of_entry(&f.path)?), f.blob.as_str()))).collect();
        let mut review = PrincipleReview::default();
        for principle in current {
            let recorded = entries.iter().find(|(id, _)| id.number() == principle.id.number());
            let list = match recorded {
                None => &mut review.added,
                Some((_, hash)) if *hash == principle.statement_hash => &mut review.confirmed,
                Some(_) => &mut review.revised,
            };
            list.push(principle.id.clone());
        }
        let is_gone = |id: &PrincipleId| !current.iter().any(|p| p.id.number() == id.number());
        review.deleted = entries.iter().map(|(id, _)| id.clone()).filter(is_gone).collect();
        review
    }

    /// 原則の候補（新しいものと、文を直したもの）か、削除した原則があるか。
    pub fn is_pending(&self) -> bool {
        !self.added.is_empty() || !self.revised.is_empty() || !self.deleted.is_empty()
    }
}
