//! sdh：仕様とコードの食い違いを検査し、工程ごとの確認を記録するコマンド。
//! ここにはモジュールの宣言だけを書く。別名での再公開はしない（ADR-0001-ONE-WAY）。

pub mod foundation {
    pub mod domain;
    pub mod infrastructure;
}

pub mod procedure {
    pub mod domain;
    pub mod infrastructure;
}

pub mod entry;
