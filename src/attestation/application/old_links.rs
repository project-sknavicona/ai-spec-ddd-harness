//! 受入基準との結び付きを残していない、古い受領証（0.9.14 まで）の結び付き。今のテストのコードから求める。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::attestation::domain::acceptance_id::AcceptanceId;
use crate::attestation::domain::receipt::Receipt;
use crate::attestation::domain::test_link::links_from_facts;
use crate::observation::domain::fact::Fact;

/// 受領証を区別する値：案件のルート・コミット・日時。
type ReceiptKey = (PathBuf, String, String);
type Links = BTreeMap<AcceptanceId, Vec<String>>;

/// 求めた結び付きの控え。コードを読むのに時間がかかるため、受領証ごとに 1 回だけ求める。複製しても、控えは共有する。
#[derive(Debug, Clone, Default)]
pub struct OldLinks {
    known: Arc<Mutex<BTreeMap<ReceiptKey, Links>>>,
}

impl OldLinks {
    /// 受領証に結び付きを補う。結び付きがあれば何もしない。facts は、今のコードの観測事実を返す関数で、初めての受領証でだけ呼ぶ。
    pub fn fill(&self, root: &Path, receipt: &mut Receipt, acceptance: &[AcceptanceId], facts: impl FnOnce() -> Vec<Fact>) {
        if !receipt.links.is_empty() {
            return;
        }
        let key = (root.to_path_buf(), receipt.commit.clone(), receipt.at.clone());
        if let Some(links) = self.lock().get(&key) {
            receipt.links = links.clone();
            return;
        }
        // facts の中でも、この控えを使うことがあるので、ロックせずに求める
        receipt.fill_links(acceptance, &links_from_facts(&facts(), acceptance));
        // 結び付きが 1 つも無かったことも残す。空のままでは、まだ求めていない受領証と区別できない
        if let Some(id) = acceptance.first() {
            receipt.links.entry(id.clone()).or_default();
        }
        receipt.links = self.lock().entry(key).or_insert_with(|| receipt.links.clone()).clone();
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<ReceiptKey, Links>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attestation::domain::outcome::TestOutcome;
    use crate::json_map;
    use crate::observation::domain::fact::{Evidence, FactKind, Origin, SourceLocation};

    #[test]
    fn code_is_read_once_for_each_receipt() {
        let links = OldLinks::default();
        let acceptance = [AcceptanceId::new("AC-1-1")];
        let reads = std::cell::Cell::new(0);
        let fill = |root: &str, at: &str| {
            let mut receipt = Receipt { at: at.into(), ..Receipt::default() };
            links.clone().fill(Path::new(root), &mut receipt, &acceptance, || {
                reads.set(reads.get() + 1);
                vec![]
            });
            reads.get()
        };
        assert_eq!([fill("a", "1"), fill("a", "1"), fill("a", "2"), fill("b", "1"), fill("a", "1")], [1, 1, 2, 3, 3]);
    }

    #[test]
    fn kept_links_are_the_same_as_the_first() {
        let links = OldLinks::default();
        let acceptance = [AcceptanceId::new("AC-1-1")];
        let evidence = Evidence { origin: Origin::Telescope, source: SourceLocation::written("a_test.go:1"), digest: None, observer: "t".into() };
        let tested = Fact::new(FactKind::Trace, "test", "AC-1-1", "tested_by", json_map! {"file" => "a_test.go", "test" => "TestA"}, evidence);
        let fill = |facts: Vec<Fact>| {
            let mut receipt = Receipt { at: "1".into(), tests: [("TestA".to_string(), TestOutcome::Pass)].into(), ..Receipt::default() };
            links.clone().fill(Path::new("a"), &mut receipt, &acceptance, || facts);
            receipt.links
        };
        let want = BTreeMap::from([(acceptance[0].clone(), vec!["TestA".to_string()])]);
        // 2 回目は控えから返るので、観測事実が無くても同じになる
        assert_eq!([fill(vec![tested]), fill(vec![])], [want.clone(), want]);
    }
}
