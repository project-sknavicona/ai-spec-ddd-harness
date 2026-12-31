//! 記録・受領証・資料・デモの保存先と、保存先で決まる 2 つの判定（POL-0203-RECORD-PLACE）。
//!
//! 2 つの判定は、目的が違うので一覧を分ける。
//!
//! | 判定 | 目的 | 資料とデモ |
//! |---|---|---|
//! | [`is_write_protected`] | sdh だけが書く記録を、AI が書き換えるのを拒否する | 含まない（AI も台本を書く） |
//! | [`keeps_receipt`] | テストの結果を変えないファイルなので、変わっても受領証を引き継ぐ | 含む |

/// 審査の記録のフォルダー。
pub const EXAMINATIONS_DIR: &str = "spec/examinations";
/// 承認の記録のフォルダー。
pub const APPROVALS_DIR: &str = "spec/approvals";
/// AI レビューの記録のフォルダー。
pub const REVIEWS_DIR: &str = "spec/reviews";
/// 要判断事項への対処の記録のフォルダー。
pub const RESOLUTIONS_DIR: &str = "spec/resolutions";
/// 合議の記録のフォルダー。
pub const PANELS_DIR: &str = "spec/panels";
/// 受容の記録。
pub const ACCEPTANCES_FILE: &str = "spec/acceptances.yaml";
/// 容認したリスクの記録。
pub const RISKS_FILE: &str = "spec/risks.yaml";
/// 見直しの記録。
pub const RESTARTS_FILE: &str = "spec/restarts.yaml";
/// 委任の記録。
pub const DELEGATIONS_FILE: &str = "spec/delegations.yaml";
/// テストの受領証のフォルダー。
pub const RECEIPTS_DIR: &str = ".sdh/attest";
/// 環境の記録（環境契約を確認した結果）のフォルダー。
pub const ENVIRONMENTS_DIR: &str = ".sdh/env";
/// 確認の資料のフォルダー。
pub const EXPLAIN_DIR: &str = ".sdh/explain";
/// デモのフォルダー。
pub const DEMO_DIR: &str = "demo";
/// 詳細（AI の領域）のフォルダー。
pub const DETAIL_DIR: &str = "spec/detail";

/// 工程成果物ごとに 1 つのファイルを置く、記録のフォルダー。
const RECORD_DIRS: [&str; 5] = [EXAMINATIONS_DIR, APPROVALS_DIR, REVIEWS_DIR, RESOLUTIONS_DIR, PANELS_DIR];
/// 案件に 1 つだけの記録。
const RECORD_FILES: [&str; 4] = [ACCEPTANCES_FILE, RISKS_FILE, RESTARTS_FILE, DELEGATIONS_FILE];

/// AI の書き込みを拒否する場所。
const WRITE_PROTECTED_DIRS: [&str; 7] =
    [EXAMINATIONS_DIR, APPROVALS_DIR, REVIEWS_DIR, RESOLUTIONS_DIR, PANELS_DIR, RECEIPTS_DIR, ENVIRONMENTS_DIR];
const WRITE_PROTECTED_FILES: [&str; 4] = [ACCEPTANCES_FILE, RISKS_FILE, RESTARTS_FILE, DELEGATIONS_FILE];

/// 変わっても、受領証を引き継げる場所。
const RECEIPT_KEEPING_DIRS: [&str; 8] =
    [RECEIPTS_DIR, APPROVALS_DIR, EXAMINATIONS_DIR, REVIEWS_DIR, RESOLUTIONS_DIR, EXPLAIN_DIR, PANELS_DIR, ENVIRONMENTS_DIR];
const RECEIPT_KEEPING_FILES: [&str; 4] = [ACCEPTANCES_FILE, RISKS_FILE, RESTARTS_FILE, DELEGATIONS_FILE];

/// デモの画像の拡張子。
const DEMO_IMAGES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// `dir` の下の相対パス。dir の下でなければ None。
fn below<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
    path.strip_prefix(dir)?.strip_prefix('/')
}

/// sdh だけが書く記録か。AI の書き込みを拒否する。
pub fn is_write_protected(path: &str) -> bool {
    WRITE_PROTECTED_FILES.contains(&path) || WRITE_PROTECTED_DIRS.iter().any(|dir| below(path, dir).is_some())
}

/// テストの結果を変えないファイルか。前のコミットとの違いがこれだけなら、受領証を引き継げる。
pub fn keeps_receipt(path: &str) -> bool {
    RECEIPT_KEEPING_FILES.contains(&path) || RECEIPT_KEEPING_DIRS.iter().any(|dir| below(path, dir).is_some()) || is_demo_file(path)
}

/// デモの台本・HTML・画像・音声か。demo/ にはプログラムも置けるので、フォルダーごとではなく、名前の決まったものだけにする。
fn is_demo_file(path: &str) -> bool {
    let Some(rest) = below(path, DEMO_DIR) else { return false };
    if let Some(asset) = below(rest, "assets") {
        return asset.rsplit_once('.').is_some_and(|(_, ext)| DEMO_IMAGES.contains(&ext.to_ascii_lowercase().as_str()));
    }
    if rest == ".gitignore" || (below(rest, "audio").is_some() && rest.ends_with(".mp3")) {
        return true;
    }
    let name = rest.strip_suffix(".yaml").or_else(|| rest.strip_suffix(".html")).filter(|name| !name.contains('/'));
    name.is_some_and(|name| matches!(name, "product" | "full") || name.starts_with("story-") || name.starts_with("change-"))
}

/// 仕様のフォルダーの中で、記録を置く決まった場所にある YAML か。
pub fn is_record_file(path: &str) -> bool {
    RECORD_FILES.contains(&path) || RECORD_DIRS.iter().any(|dir| below(path, dir).is_some_and(|name| name.ends_with(".yaml") && !name.contains('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_and_receipt_keeping_are_different_lists() {
        for (path, protected, keeps) in [
            ("spec/approvals/model.yaml", true, true),
            ("spec/acceptances.yaml", true, true),
            ("spec/risks.yaml", true, true),
            (".sdh/attest/0a.json", true, true),
            (".sdh/env/linux.json", true, true),
            (".sdh/explain/index.html", false, true),
            ("demo/product.yaml", false, true),
            ("demo/story-x/main.yaml", false, false),
            ("demo/assets/initial/画面.PNG", false, true),
            ("demo/assets/gen.go", false, false),
            ("demo/audio/product/0fc8.mp3", false, true),
            ("demo/index.html", false, false),
            ("spec/panels.go", false, false),
            ("spec/features/FEAT.yaml", false, false),
            ("src/a.go", false, false),
        ] {
            assert_eq!((is_write_protected(path), keeps_receipt(path)), (protected, keeps), "{path}");
        }
    }

    #[test]
    fn record_files_are_not_nested() {
        assert!(is_record_file("spec/panels/verify.yaml"));
        assert!(!is_record_file("spec/panels/a/verify.yaml"));
        assert!(!is_record_file("spec/panels/verify.yml"));
    }
}
