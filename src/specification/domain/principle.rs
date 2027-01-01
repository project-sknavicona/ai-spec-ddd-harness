//! spec/principles.yaml：原則（何があっても守ること）。
//! 工程の順の外にあり、ファイルが無い案件は、原則を持たないのと同じに扱う。

use super::identifier::number_part;

/// 原則のファイルの保存先。
pub const PRINCIPLES_FILE: &str = "spec/principles.yaml";

/// 原則の ID（`PRN-<番号>[-<キーワード>]`）。番号の部分が同じなら、同じ原則を指す。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PrincipleId(String);

impl PrincipleId {
    /// 書いてある文字列を、そのまま原則の ID とみなす。形は仕様の検査が調べる。
    pub fn new(id: &str) -> PrincipleId {
        PrincipleId(id.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 番号の部分（`PRN-0001-KEEP` → `PRN-0001`）。
    pub fn number(&self) -> &str {
        number_part(&self.0)
    }

    /// 書かれた ID が、この原則を指すか（キーワードの違いと省略は区別しない）。
    pub fn is_referred_by(&self, written: &str) -> bool {
        number_part(written) == self.number()
    }
}

/// spec/principles.yaml の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Principles {
    pub format: String,
    pub principles: Vec<Principle>,
}

spec_form!(Principles "principles" { format: Required, principles: Listed });

/// 原則 1 つ。`doubts`（迷った点）は、無ければ空の一覧と書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Principle {
    pub id: String,
    pub statement: String,
    pub rationale: String,
    pub stories: Vec<String>,
    pub doubts: Vec<String>,
}

spec_form!(Principle "principle" {
    id: Required, statement: Required, rationale: Rationale, stories: Required, doubts: Listed,
});

impl Principle {
    pub fn principle_id(&self) -> PrincipleId {
        PrincipleId::new(&self.id)
    }

    /// 確認の対象になる文。改行を LF にし、前後の空白と改行を除く。
    pub fn confirmed_text(&self) -> String {
        self.statement.replace("\r\n", "\n").trim().to_string()
    }
}
