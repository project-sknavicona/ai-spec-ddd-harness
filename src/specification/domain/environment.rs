//! 環境契約：前提にしている環境（OS・コマンド・通信など）の挙動。spec/field.yaml の environment_contracts に書く。

use chrono::NaiveDate;

use super::field::Field;
use super::identifier::number_part;
use super::spec::Spec;

/// 日数をどこにも書いていないときの、結果を古いとみなす日数（POL-0207-ENV-DAYS）。
const DEFAULT_MAX_AGE_DAYS: i64 = 30;

/// 記録の日付が今日より後でも、有効とする日数。タイムゾーンの違いで 1 日ずれるため。
const DAYS_AHEAD: i64 = 1;

/// 使う場面の値。runtime だけは、使うコンテキストも要る。
pub const USED_AT_RUNTIME: &str = "runtime";
pub const USED_IN: &[&str] = &[USED_AT_RUNTIME, "build", "test", "release"];

pub const BY_TEST: &str = "test";
pub const BY_MANUAL: &str = "manual";
pub const BY_RUNTIME: &str = "runtime";
pub const BY_VERSION: &str = "version";
pub const BY_NONE: &str = "none";
/// 検証の手段の値。
pub const VERIFY_METHODS: &[&str] = &[BY_TEST, BY_MANUAL, BY_RUNTIME, BY_VERSION, BY_NONE];

/// 環境契約 1 件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnvironmentContract {
    pub id: String,
    /// 前提の文
    pub statement: String,
    /// 使う場面
    pub used_in: Vec<String>,
    /// 使うコンテキスト
    pub contexts: Vec<String>,
    /// 確認が必要な環境の名前
    pub environments: Vec<String>,
    /// 崩れたときに起きること
    pub breaks: String,
    pub verify: Option<Verify>,
    /// 前提にするバージョン
    pub version: String,
    pub max_age_days: Option<i64>,
}

spec_form!(EnvironmentContract "environmentcontract" {
    id: Required, statement: Required, used_in: Listed, contexts: Optional, environments: Listed, breaks: Required, verify: Optional,
    version: Optional, max_age_days: Optional,
});

/// 検証の手段。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verify {
    pub by: String,
    /// 手作業の手順
    pub procedure: String,
    /// 実行時の通知の方法
    pub notice: String,
    /// 確認する手段が無い理由
    pub reason: String,
}

spec_form!(Verify "verify" { by: Required, procedure: Optional, notice: Optional, reason: Optional });

/// 確認した結果の古さ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultAge {
    Valid,
    /// 日数を過ぎた
    Expired,
    /// 日付が今日より先すぎる。日数が過ぎたと同じに扱う
    Future,
}

impl EnvironmentContract {
    /// ID の番号の部分。記録とテストは、この部分で照合する。
    pub fn number(&self) -> &str {
        number_part(&self.id)
    }

    /// 仕様に書いた今の検証の手段。書いていなければ空。
    pub fn method(&self) -> &str {
        self.verify.as_ref().map_or("", |v| &v.by)
    }

    pub fn is_used_at_runtime(&self) -> bool {
        self.used_in.iter().any(|scene| scene == USED_AT_RUNTIME)
    }

    /// 結果を古いとみなす日数：環境契約の値、案件全体の値、30 の順に、最初にあるもの（POL-0207-ENV-DAYS）。
    pub fn max_age_days(&self, field: &Field) -> i64 {
        self.max_age_days.or(field.environment_max_age_days).unwrap_or(DEFAULT_MAX_AGE_DAYS)
    }

    /// checked の日に確認した結果の、today での古さ。決めた日数の日までは有効とする（POL-0207-ENV-DAYS）。
    pub fn age_of(&self, field: &Field, checked: NaiveDate, today: NaiveDate) -> ResultAge {
        let days = today.signed_duration_since(checked).num_days();
        if days > self.max_age_days(field) {
            ResultAge::Expired
        } else if days < -DAYS_AHEAD {
            ResultAge::Future
        } else {
            ResultAge::Valid
        }
    }

    /// 使う場面の、人が読む呼び名。「・」で連結する。
    pub fn scenes(&self) -> String {
        self.used_in.iter().map(|scene| scene_label(scene)).collect::<Vec<_>>().join("・")
    }
}

impl Spec {
    /// 環境契約。欄が無ければ空。
    pub fn environment_contracts(&self) -> &[EnvironmentContract] {
        self.field.as_ref().and_then(|f| f.value.environment_contracts.as_deref()).unwrap_or_default()
    }

    /// ID の全体（キーワードを含む）が一致する環境契約。
    pub fn environment_contract(&self, id: &str) -> Option<&EnvironmentContract> {
        self.environment_contracts().iter().find(|c| c.id == id)
    }
}

/// 環境契約の ID の書き方か。公開契約の名前と区別する。
pub fn is_environment_id(id: &str) -> bool {
    id.strip_prefix("ENV-").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// 2 つの前提の文が同じか。空白と改行の違いは無視する（POL-0206-ENV-FORM）。
/// YAML は折り返しの改行を空白に変えるので、空白はすべて除いて比較する。
pub fn same_statement(a: &str, b: &str) -> bool {
    a.chars().filter(|c| !c.is_whitespace()).eq(b.chars().filter(|c| !c.is_whitespace()))
}

/// 文を 1 行にする。改行は空白にする。
pub fn one_line(text: &str) -> String {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ")
}

/// 環境の名前の形：英小文字か数字で始まり、英小文字・数字・ハイフンだけ。ファイルの名前に使う。
pub fn is_environment_name(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.starts_with(plain) && name.chars().all(|c| plain(c) || c == '-')
}

pub fn scene_label(scene: &str) -> &str {
    match scene {
        USED_AT_RUNTIME => "動作",
        "build" => "ビルド",
        "test" => "テスト",
        "release" => "リリース",
        other => other,
    }
}

/// 検証の手段の、人が読む呼び名。
pub fn method_label(method: &str) -> &str {
    match method {
        "" => "書かれていない",
        BY_TEST => "テスト",
        BY_MANUAL => "手作業",
        BY_RUNTIME => "実行時の通知",
        BY_VERSION => "バージョンの比較",
        BY_NONE => "手段が無い",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statements_are_compared_without_spaces() {
        assert!(same_statement("前提の 文\n", " 前提の文"));
        assert!(!same_statement("前提の文", "前提の分"));
    }

    #[test]
    fn age_is_counted_in_days() {
        let day = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
        let age = |max_age_days, today| EnvironmentContract { max_age_days, ..Default::default() }.age_of(&Field::default(), day("2026-01-10"), day(today));
        assert_eq!([age(None, "2026-02-09"), age(None, "2026-02-10")], [ResultAge::Valid, ResultAge::Expired]);
        assert_eq!([age(Some(1), "2026-01-11"), age(Some(1), "2026-01-12")], [ResultAge::Valid, ResultAge::Expired]);
        assert_eq!([age(None, "2026-01-09"), age(None, "2026-01-08")], [ResultAge::Valid, ResultAge::Future]);
    }

    #[test]
    fn names_are_safe_as_file_names() {
        assert!(is_environment_name("linux") && is_environment_name("2-x"));
        for bad in ["", "Linux", "linux_x64", "-linux", "a/b", ".."] {
            assert!(!is_environment_name(bad), "{bad}");
        }
    }
}
