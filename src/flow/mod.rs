//! 値の規約の計算と、流れ・道のつなぎ合わせ、反例の探索を持つ（03 の「通しのずれ・経路のずれの検査のしかた」）。

mod chain;
mod convention;
mod money;
mod search;

pub use chain::*;
pub use convention::*;
pub use money::*;
pub use search::*;
