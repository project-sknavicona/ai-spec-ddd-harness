//! 詳細（spec/detail/）を読む。

use super::load::LoadedSpec;
use crate::foundation::infrastructure::git::converts_newlines;
use crate::specification::domain::detail::{Detail, read_details};

/// すべての詳細と、導いた元のファイルの今のハッシュ値。
pub fn details(loaded: &LoadedSpec) -> Vec<Detail> {
    read_details(&loaded.spec, &loaded.files(), converts_newlines(&loaded.root))
}
