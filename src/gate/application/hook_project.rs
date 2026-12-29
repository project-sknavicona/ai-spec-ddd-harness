//! フックが見る案件。

use std::cell::OnceCell;
use std::path::PathBuf;

use super::gate_inputs::GateInputs;
use super::merge_state::MergeState;
use crate::gate::domain::record_guard;
use crate::gate::domain::stage_order::StageOrder;
use crate::gate::infrastructure::log_folder::LogFolder;
use crate::specification::application::load::{LoadedSpec, load};

/// 案件のルートと、判定に使う値。
pub struct HookProject<'a> {
    pub root: PathBuf,
    pub inputs: &'a dyn GateInputs,
    loaded: OnceCell<Option<LoadedSpec>>,
    merging: OnceCell<Option<MergeState>>,
}

impl<'a> HookProject<'a> {
    pub fn new(root: PathBuf, inputs: &'a dyn GateInputs) -> HookProject<'a> {
        HookProject { root, inputs, loaded: OnceCell::new(), merging: OnceCell::new() }
    }

    /// 仕様。記録の保護だけで決まる判定では読まないよう、始めに要るときに読む。spec/ が無ければ None。
    pub fn loaded(&self) -> Option<&LoadedSpec> {
        self.loaded.get_or_init(|| load(&self.root).ok()).as_ref()
    }

    /// 相手のコミットが 1 つの git のマージの途中なら、その状態。要るときに調べる。
    pub fn merging(&self) -> Option<&MergeState> {
        self.merging.get_or_init(|| MergeState::read(&self.root, self.inputs)).as_ref()
    }

    pub fn log(&self) -> LogFolder {
        LogFolder::new(&self.root)
    }

    /// AI が path を今は書けないなら、拒否する理由。記録の保護、工程の順の順に調べる。
    pub fn write_refusal(&self, path: &str) -> Option<String> {
        record_guard::write_refusal(path).or_else(|| self.stage_refusal(path))
    }

    /// 工程の順で書けないなら、拒否する理由。仕様を読めなければ調べない。
    /// マージで衝突したファイルは、すべての工程の衝突を直さないとマージを終えられないので、拒否しない。
    pub fn stage_refusal(&self, path: &str) -> Option<String> {
        let loaded = self.loaded()?;
        let confirmed = self.inputs.confirmed(loaded);
        StageOrder { spec: &loaded.spec, confirmed: confirmed.as_ref() }.refusal(path).filter(|_| !self.merging().is_some_and(|merge| merge.had_conflict(path)))
    }
}
