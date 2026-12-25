//! 書ける値が決まっている項目の、使える値の一覧。広げるときは形式の版を上げる。

/// 要素の状態。書く途中か承認済みかは、確認の記録から決まるので書かない。
pub const STATUSES: &[&str] = &["live", "deprecated"];
/// コンテキストの役割。
pub const ROLES: &[&str] = &["stellar-core", "orbital"];
/// 関係のパターン。
pub const RELATION_PATTERNS: &[&str] = &[
    "customer-supplier",
    "conformist",
    "anticorruption-layer",
    "open-host-service",
    "published-language",
    "shared-kernel",
    "partnership",
    "separate-ways",
];
/// 変換の元の値：もとの値か、上流が変換した後の値。
pub const TRANSLATION_SOURCES: &[&str] = &["raw", "upstream"];
/// コードの読み方：コード解析か、AI の目視。
pub const READ_BY_ANALYSIS: &str = "telescope";
pub const READ_BY_VISUAL: &str = "visual";
pub const READER_METHODS: &[&str] = &[READ_BY_ANALYSIS, READ_BY_VISUAL];
/// コード解析で読める言語。
pub const LANG_NETCOBOL: &str = "netcobol";
pub const ANALYZED_LANGS: &[&str] = &["go", "java", "typescript", "python", LANG_NETCOBOL, "rust", "cedar"];
pub const ENCODINGS: &[&str] = &["utf-8", "shift_jis", "euc-jp"];
pub const COBOL_FORMATS: &[&str] = &["fixed", "free"];
pub const CHANGE_KINDS: &[&str] = &["add", "modify", "shrink", "remove"];
/// 変更要求の原因：環境の変化・学習・初期の要求定義の不備の訂正。
pub const CAUSE_ENVIRONMENT: &str = "environment";
pub const CAUSE_LEARNING: &str = "learning";
pub const CAUSE_CORRECTION: &str = "correction";
pub const CHANGE_CAUSES: &[&str] = &[CAUSE_ENVIRONMENT, CAUSE_LEARNING, CAUSE_CORRECTION];
/// 一人で通してよい工程として書ける名前。field・strategy は、もとから審査で確認する。
pub const SOLO_STAGES: &[&str] = &["model", "feature", "verify", "change"];
/// 根拠の種類。
pub const BASIS_KINDS: &[&str] = &["law", "contract", "standard", "internal-rule", "decision"];
/// 案件の法則で禁じられる、観測事実の種類。
pub const FACT_KINDS: &[&str] =
    &["component", "relation", "capability", "state", "effect", "authority", "contract", "convention", "translation", "runtime", "trace"];
/// 案件の法則の、対象の選び方。
pub const LAW_SELECTORS: &[&str] = &["context", "role", "layer"];
/// 案件の法則の、目的語（object）だけで使える選び方。
pub const LAW_OBJECT_SELECTORS: &[&str] = &["target"];

/// 根拠の種類の、人が読む呼び名。
pub fn basis_kind_label(kind: &str) -> &str {
    match kind {
        "law" => "法令",
        "contract" => "契約",
        "standard" => "規格",
        "internal-rule" => "内部の規則",
        "decision" => "設計判断",
        other => other,
    }
}

/// 根拠を 1 行にする（例：「法令：消費税法 第 29 条」）。複数あれば「、」で連結する。
pub fn basis_text(basis: &[super::context_map::Basis]) -> String {
    basis.iter().map(|b| format!("{}：{}", basis_kind_label(&b.kind), b.r#ref)).collect::<Vec<_>>().join("、")
}

/// `0.1.0` の形のバージョンを、数の組にする（先頭の v は除く）。形が違えば None。
pub fn parse_version(version: &str) -> Option<[u64; 3]> {
    let numbers: Result<Vec<u64>, _> = version.strip_prefix('v').unwrap_or(version).split('.').map(str::parse).collect();
    numbers.ok()?.try_into().ok()
}
