//! 案件にある環境の記録を読む。判定に渡す。

use std::collections::BTreeSet;
use std::path::Path;

use crate::attestation::domain::environment_record::EnvironmentRecords;
use crate::attestation::infrastructure::environment_files;
use crate::specification::domain::environment::is_environment_name;
use crate::specification::domain::spec::Spec;

/// 仕様の環境契約が挙げている、環境の名前。名前の順。形の誤った名前は、ファイルの名前に使わないように除く。
pub fn environment_names(spec: &Spec) -> BTreeSet<&str> {
    let names = spec.environment_contracts().iter().flat_map(|c| &c.environments);
    names.map(String::as_str).filter(|name| is_environment_name(name)).collect()
}

/// 仕様に出てくるすべての環境の記録。
pub fn environment_records(root: &Path, spec: &Spec) -> EnvironmentRecords {
    let load = |name: &str| Some((name.to_string(), environment_files::load(root, name).transpose()?));
    environment_names(spec).into_iter().filter_map(load).collect()
}
