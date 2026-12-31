//! 集約 Signoff：工程成果物の審査・承認の記録と、記録が今の内容に対して有効かの規則。
//! 記録を読み、前の工程も調べて状態を決める処理は [`crate::confirmation::application::project`] にある。

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, FixedOffset};

use super::round::Round;
use crate::foundation::domain::date::parse_rfc3339;
use crate::foundation::domain::yaml_write::YamlValue;
use crate::specification::domain::bundle::Stage;
use crate::specification::domain::content_digest::FileDigest;
use crate::specification::domain::record_place::{APPROVALS_DIR, EXAMINATIONS_DIR};
use crate::verdict::domain::confirmed::{SignoffKind, SignoffState, SignoffStatus};

type ContentDigest = crate::specification::domain::content_digest::ContentDigest;
type BundleName = crate::specification::domain::bundle::BundleName;

const FORMAT: &str = "sdh/signoff@1";

/// 審査・承認の記録。sdh だけが書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Signoff {
    pub format: String,
    /// `examination` か `approval`
    pub kind: String,
    pub bundle: String,
    pub by: String,
    pub at: String,
    pub tool_version: String,
    pub files: Vec<RecordedFile>,
    /// 見直しの後、何回目の確認か。0 は、回数を数える前の版の記録か、回数を数えない変更要求の記録
    pub round: i64,
    /// 記録したときの、その工程に及ぶ見直しの回数
    pub epoch: i64,
    /// 後の工程の確認にまとめて記録したなら、その工程成果物。自分の工程で確認したなら空
    pub via: String,
}

/// 確認したファイルと、そのハッシュ値。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordedFile {
    pub path: String,
    pub blob: String,
}

crate::yaml_fields!(RecordedFile as "FileBlob" { path: "path", blob: "blob" });
crate::yaml_fields!(Signoff as "Record" {
    format: "format",
    kind: "kind",
    bundle: "bundle",
    by: "by",
    at: "at",
    tool_version: "tool_version",
    files: "files",
    round: "round",
    epoch: "epoch",
    via: "via",
});

impl RecordedFile {
    pub fn new(path: &str, digest: &ContentDigest) -> RecordedFile {
        RecordedFile { path: path.to_string(), blob: digest.to_string() }
    }

    pub fn to_yaml(&self) -> YamlValue {
        YamlValue::map([("path", self.path.as_str().into()), ("blob", self.blob.as_str().into())])
    }

    /// 案件のファイルではなく、受容の一部やコード全体のハッシュ値を表す項目か。
    pub fn is_derived(&self) -> bool {
        self.path.contains('#')
    }
}

impl From<FileDigest> for RecordedFile {
    fn from(file: FileDigest) -> RecordedFile {
        RecordedFile { path: file.path, blob: file.digest.to_string() }
    }
}

/// パスの順に並べる。
pub fn sorted_by_path(mut files: Vec<RecordedFile>) -> Vec<RecordedFile> {
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

/// 1 回の確認の、記録に共通の値。まとめて確認した前の工程の記録も、同じ値を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedBy {
    pub by: String,
    pub at: String,
    pub tool_version: String,
}

impl Signoff {
    /// 自分の工程で確認した記録。変更要求には、回数（round）を付けない。
    pub fn new(kind: SignoffKind, bundle: &BundleName, signed: &SignedBy, files: Vec<RecordedFile>, round: Option<Round>) -> Signoff {
        let round = round.unwrap_or_default();
        Signoff {
            format: FORMAT.into(),
            kind: kind_name(kind).into(),
            bundle: bundle.to_string(),
            by: signed.by.clone(),
            at: signed.at.clone(),
            tool_version: signed.tool_version.clone(),
            files,
            round: round.number,
            epoch: round.epoch,
            via: String::new(),
        }
    }

    /// 後の工程 via の確認に、まとめて記録したものにする。
    pub fn folded_into(self, via: &BundleName) -> Signoff {
        Signoff { via: via.to_string(), ..self }
    }

    /// 今の版の形で、name の工程成果物の kind の記録として書いたものか。
    pub fn is_of(&self, kind: SignoffKind, name: &str) -> bool {
        self.format == FORMAT && self.kind == kind_name(kind) && self.bundle == name
    }

    pub fn signoff_kind(&self) -> SignoffKind {
        if self.kind == kind_name(SignoffKind::Examination) { SignoffKind::Examination } else { SignoffKind::Approval }
    }

    /// 日時。読めなければ None。時差の違う記録も比較できるように、文字列でなく日時で比較する。
    pub fn time(&self) -> Option<DateTime<FixedOffset>> {
        parse_rfc3339(&self.at)
    }

    /// 書き出す形。回数と、まとめた先は、あるときだけ書く。前の版の記録は、同じバイト列で書き直せる。
    pub fn to_yaml(&self) -> YamlValue {
        let mut items: Vec<(&str, YamlValue)> = vec![
            ("format", self.format.as_str().into()),
            ("kind", self.kind.as_str().into()),
            ("bundle", self.bundle.as_str().into()),
            ("by", self.by.as_str().into()),
            ("at", self.at.as_str().into()),
            ("tool_version", self.tool_version.as_str().into()),
            ("files", files_to_yaml(&self.files)),
        ];
        if self.round > 0 {
            items.extend([("round", self.round.into()), ("epoch", self.epoch.into())]);
        }
        if !self.via.is_empty() {
            items.push(("via", self.via.as_str().into()));
        }
        YamlValue::map(items)
    }

    /// 今のファイルと違うもの（変更・追加・削除）のパス。パスの順。
    pub fn changed_files(&self, current: &[RecordedFile]) -> Vec<String> {
        let recorded: BTreeMap<&str, &str> = self.files.iter().map(|f| (f.path.as_str(), f.blob.as_str())).collect();
        let now: BTreeSet<&str> = current.iter().map(|f| f.path.as_str()).collect();
        let differs = |f: &&RecordedFile| recorded.get(f.path.as_str()).copied().unwrap_or("") != f.blob;
        let changed = current.iter().filter(differs).map(|f| f.path.as_str());
        let mut paths: Vec<String> = changed.chain(recorded.keys().copied().filter(|p| !now.contains(p))).map(str::to_string).collect();
        paths.sort();
        paths
    }

    /// 記録した sdh が、案件が求める最低のバージョンより古いか。
    pub fn is_older_than(&self, min_tool_version: &str) -> bool {
        !min_tool_version.is_empty() && version_numbers(&self.tool_version) < version_numbers(min_tool_version)
    }
}

pub fn files_to_yaml(files: &[RecordedFile]) -> YamlValue {
    YamlValue::Seq(files.iter().map(RecordedFile::to_yaml).collect())
}

/// 記録に書く、確認の種類の名前。
fn kind_name(kind: SignoffKind) -> &'static str {
    match kind {
        SignoffKind::Examination => "examination",
        SignoffKind::Approval => "approval",
    }
}

/// 確認の種類ごとの、記録のファイルの場所。
pub fn record_file(kind: SignoffKind, bundle: &BundleName) -> String {
    bundle.record_file(signoff_dir(kind))
}

/// 確認の種類ごとの、記録のフォルダー。
pub fn signoff_dir(kind: SignoffKind) -> &'static str {
    match kind {
        SignoffKind::Examination => EXAMINATIONS_DIR,
        SignoffKind::Approval => APPROVALS_DIR,
    }
}

/// 工程の、もとからの確認の種類。一人で通す条件を満たす工程成果物では、承認の代わりに審査でもよい。
pub fn kind_of_stage(stage: Stage) -> SignoffKind {
    match stage {
        Stage::Field | Stage::Strategy | Stage::Principles => SignoffKind::Examination,
        Stage::Model | Stage::Feature | Stage::Verify | Stage::Change => SignoffKind::Approval,
    }
}

/// バージョンの先頭の 3 つの数。先頭の v は無視し、無い数は 0 とみなす。
fn version_numbers(version: &str) -> [i64; 3] {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.').map(leading_integer);
    std::array::from_fn(|_| parts.next().unwrap_or(0))
}

/// 先頭の整数（符号を含む）。無ければ 0。
fn leading_integer(text: &str) -> i64 {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    text[..text.len() - digits.len() + end].parse().unwrap_or(0)
}

/// 失効：記録はあるが、今の内容に対して有効でない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    pub reason: String,
    /// 記録の後に変わったファイル。ほかの理由で失効したなら空
    pub changed: Vec<String>,
}

impl Stale {
    pub fn because(reason: impl Into<String>) -> Stale {
        Stale { reason: reason.into(), changed: vec![] }
    }

    pub fn by_changes(changed: Vec<String>) -> Stale {
        Stale { reason: format!("記録の後に変わったファイルがある：{}", changed.join("・")), changed }
    }

    pub fn by_previous(previous: &BundleName, kind: SignoffKind) -> Stale {
        Stale::because(format!("前の工程（{previous}）の{}が有効でない", kind.text()))
    }
}

/// 確認が、今の内容に対して有効か。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// 記録が無い
    Missing,
    Valid,
    Stale(Stale),
}

/// 調べた確認の種類と、その結果。
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluated {
    pub kind: SignoffKind,
    pub standing: Standing,
    /// 調べた記録。無いか読めなければ None
    pub record: Option<Signoff>,
}

impl Evaluated {
    pub fn is_valid(&self) -> bool {
        self.standing == Standing::Valid
    }

    pub fn is_stale(&self) -> bool {
        matches!(self.standing, Standing::Stale(_))
    }

    /// 判定に渡す形。
    pub fn to_state(&self, bundle: &BundleName) -> SignoffState {
        let (status, stale) = match &self.standing {
            Standing::Missing => (SignoffStatus::Missing, None),
            Standing::Valid => (SignoffStatus::Valid, None),
            Standing::Stale(stale) => (SignoffStatus::Stale, Some(stale)),
        };
        SignoffState {
            bundle: bundle.clone(),
            kind: self.kind,
            status,
            reason: stale.map(|s| s.reason.clone()).unwrap_or_default(),
            record: self.record.as_ref().map(|_| record_file(self.kind, bundle)),
            changed: stale.map(|s| s.changed.clone()).unwrap_or_default(),
        }
    }
}

/// 承認の工程で、一人で通す条件の記載があるときに、承認と審査の記録のどちらで状態を決めるか。承認が有効なら、それで決まるので呼ばない。
/// needed は、承認が要る理由。None なら、審査で足りる。
pub fn choose_record(approval: Evaluated, examination: Evaluated, needed: Option<&[String]>) -> Evaluated {
    match needed {
        // 審査の記録が無く、失効した承認の記録だけがあれば、承認の失効を示す
        None if examination.standing == Standing::Missing && approval.is_stale() => Evaluated { kind: SignoffKind::Examination, ..approval },
        None => examination,
        Some(reasons) if approval.standing == Standing::Missing && examination.record.is_some() => Evaluated {
            kind: SignoffKind::Approval,
            standing: Standing::Stale(Stale {
                reason: format!("審査の記録はあるが、承認が要る：{}", reasons.join("／")),
                changed: match examination.standing {
                    Standing::Stale(stale) => stale.changed,
                    _ => vec![],
                },
            }),
            record: examination.record,
        },
        Some(_) => approval,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        let older = |a: &str, b: &str| Signoff { tool_version: a.into(), ..Default::default() }.is_older_than(b);
        assert!(older("0.9.0", "0.10.0") && older("v0.9.19", "0.9.20") && older("", "0.0.1"));
        assert!(!older("0.9.0", "0.9.0") && !older("1.0.0", "1.0") && !older("v1.0", "1.0.0") && !older("0.9.0", "") && !older("1.2-rc", "1.2"));
    }

    #[test]
    fn changed_files_include_added_and_removed() {
        let file = |path: &str, blob: &str| RecordedFile { path: path.into(), blob: blob.into() };
        let record = Signoff { files: vec![file("b", "1"), file("c", "1"), file("d", "1")], ..Default::default() };
        assert_eq!(record.changed_files(&[file("a", "1"), file("b", "2"), file("d", "1")]), ["a", "b", "c"]);
    }
}
