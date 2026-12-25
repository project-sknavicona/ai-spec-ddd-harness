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

pub mod specification {
    pub mod application;
    pub mod domain;
    pub mod infrastructure;
    pub mod presentation;
}

pub mod observation {
    pub mod application;
    pub mod domain;
    pub mod infrastructure;
    pub mod presentation;
}

pub mod attestation {
    pub mod application;
    pub mod domain;
    pub mod infrastructure;
    pub mod presentation;
}

pub mod verdict {
    pub mod application;
    pub mod domain;
    pub mod presentation;
}

pub mod showcase {
    pub mod application;
    pub mod domain;
    pub mod infrastructure;
    pub mod presentation;
}

pub mod confirmation {
    pub mod application;
    pub mod domain;
    pub mod infrastructure;
    pub mod presentation;
}

pub mod gate {
    pub mod application;
    pub mod domain;
    pub mod infrastructure;
    pub mod presentation;
}

pub mod entry;
