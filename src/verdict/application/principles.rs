//! 承諾できるかの確認（confirmation）に渡す、判定の PRINCIPLE-UNCHECKED の対象。

use crate::specification::domain::principle::PrincipleId;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::principle;

/// 確定した原則のうち、受入基準を持つ要求が 1 件も参照していないもの。
pub fn unchecked_principles(spec: &Spec, confirmed: &[PrincipleId]) -> Vec<PrincipleId> {
    principle::unchecked_principles(spec, confirmed)
}
