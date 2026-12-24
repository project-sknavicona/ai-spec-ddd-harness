//! AI レビューの記録（spec/reviews/*.yaml）。sdh review が書く（04 の「AI レビューの記録」）。
//! 一人で通す（承認の代わりに、書いた本人が審査する）ときは、書いた人以外の目の代わりに、AI レビュアーの結果を証拠として残す。
//! 記録は、レビューした時点の中身のハッシュ値を持つ。中身が変われば、レビューし直す。

use std::path::Path;

use sha1_smol::Sha1;

use super::{FileBlob, KIND_APPROVAL, KIND_EXAMINATION, file_blob_id, load, parse, snapshot};
use crate::spec::Spec;
use crate::telescope::Scope;
use crate::util::join;
use crate::yaml::Out;

pub const REVIEW_FORMAT: &str = "sdh/review@1";
pub const REVIEWS_DIR: &str = "spec/reviews";
/// 検査範囲のコード全体のハッシュ値を入れる、記録の上の名前（verify のレビューは、コードも見るため）。
pub const CODE_ENTRY: &str = "code#field";

pub const RESOLUTION_OPEN: &str = "open";
pub const RESOLUTION_DECLINED: &str = "declined";
pub const RESOLUTION_FALSE_POSITIVE: &str = "false_positive";
pub const RESOLUTIONS: &[&str] = &[RESOLUTION_OPEN, RESOLUTION_DECLINED, RESOLUTION_FALSE_POSITIVE];

/// AI レビューの記録。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Review {
    pub format: String,
    pub bundle: String,
    /// 何回目のレビューか（中身を直してレビューし直すたびに増える。審査・承認が済むと 1 に戻る）
    pub round: i64,
    pub at: String,
    pub tool_version: String,
    pub files: Vec<FileBlob>,
    pub reviews: Vec<ReviewerResult>,
}

/// レビュアー 1 つの結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReviewerResult {
    pub reviewer: String,
    /// 直さずに残した指摘（直した指摘は、中身が変わってレビューし直すので、ここには残らない）
    pub findings: Vec<ReviewFinding>,
}

/// 直さずに残した指摘。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReviewFinding {
    pub summary: String,
    /// 指摘の位置（あれば）
    pub at: String,
    /// open（まだ対応していない）・declined（意図どおりなので直さない）・false_positive（指摘の誤り）
    pub resolution: String,
    /// 直さない理由（open 以外は必須）
    pub reason: String,
}

crate::yaml_struct!(ReviewFinding { summary: String = "summary", at: String = "at", resolution: String = "resolution", reason: String = "reason" });
crate::yaml_struct!(ReviewerResult { reviewer: String = "reviewer", findings: Vec<ReviewFinding> = "findings" });
crate::yaml_struct!(Review {
    format: String = "format",
    bundle: String = "bundle",
    round: i64 = "round",
    at: String = "at",
    tool_version: String = "tool_version",
    files: Vec<FileBlob> = "files",
    reviews: Vec<ReviewerResult> = "reviews",
});

/// sdh review --from で渡す、レビュアーの結果（AI が書く）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReviewInput {
    pub reviews: Vec<ReviewerResult>,
}
crate::yaml_struct!(ReviewInput { reviews: Vec<ReviewerResult> = "reviews" });

impl Review {
    pub fn to_yaml(&self) -> Out {
        let finding = |f: &ReviewFinding| {
            let mut kv = vec![("summary".to_string(), Out::Str(f.summary.clone()))];
            if !f.at.is_empty() {
                kv.push(("at".into(), Out::Str(f.at.clone())));
            }
            kv.push(("resolution".into(), Out::Str(f.resolution.clone())));
            if !f.reason.is_empty() {
                kv.push(("reason".into(), Out::Str(f.reason.clone())));
            }
            Out::Map(kv)
        };
        Out::Map(vec![
            ("format".into(), Out::Str(self.format.clone())),
            ("bundle".into(), Out::Str(self.bundle.clone())),
            ("round".into(), Out::Int(self.round)),
            ("at".into(), Out::Str(self.at.clone())),
            ("tool_version".into(), Out::Str(self.tool_version.clone())),
            ("files".into(), Out::Seq(self.files.iter().map(FileBlob::to_yaml).collect())),
            (
                "reviews".into(),
                Out::Seq(
                    self.reviews
                        .iter()
                        .map(|r| {
                            Out::Map(vec![
                                ("reviewer".into(), Out::Str(r.reviewer.clone())),
                                ("findings".into(), Out::Seq(r.findings.iter().map(finding).collect())),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    /// 未対応の指摘の数。
    pub fn open(&self) -> usize {
        self.reviews.iter().flat_map(|r| &r.findings).filter(|f| f.resolution == RESOLUTION_OPEN).count()
    }
}

/// 記録の置き場所。
pub fn review_path(bundle: &str) -> String {
    format!("{REVIEWS_DIR}/{}.yaml", bundle.replace(':', "-"))
}

/// 工程ごとの、結果が要る AI レビュアー（05 の skill が起動するものと同じ）。
pub fn required_reviewers(stage: &str) -> &'static [&'static str] {
    match stage {
        "model" => &["spec-reviewer", "domain-reviewer", "flow-reviewer"],
        "feature" => &["spec-reviewer", "domain-reviewer"],
        "verify" => &["code-reviewer", "domain-reviewer"],
        "change" => &["spec-reviewer"],
        _ => &[],
    }
}

/// 記録を読む。無ければ None。
pub fn load_review(root: &Path, bundle: &str) -> Result<Option<Review>, String> {
    let rel = review_path(bundle);
    let b = match std::fs::read(join(root, &rel)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let r: Review = crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    Ok(Some(r))
}

/// レビューした中身のハッシュ値。工程成果物のファイルに加えて、verify では検査範囲のコード全体のハッシュ値も入れる。
pub fn review_snapshot(s: &Spec, bundle: &str) -> Result<Vec<FileBlob>, String> {
    let mut out = snapshot(s, bundle)?;
    if bundle == "verify"
        && let Some(code) = s.field.as_ref().and_then(|f| f.value.code.as_ref())
    {
        let mut h = Sha1::new();
        let mut fs = Scope::new(&s.root, Some(code)).files;
        fs.sort();
        // .gitignore で外したもの（ビルドで作るファイルなど）は、取り出した環境ごとに違うので含めない
        let ignored = crate::gitx::run(&s.root, &["ls-files", "-z", "--others", "--ignored", "--exclude-standard"]).unwrap_or_default();
        let ignored: std::collections::BTreeSet<&str> = ignored.split('\0').collect();
        for f in fs.into_iter().filter(|f| !ignored.contains(f.as_str())) {
            let b = std::fs::read(join(&s.root, &f)).unwrap_or_default();
            h.update(format!("{f}\0{}\n", file_blob_id(&s.root, &b)).as_bytes());
        }
        out.push(FileBlob { path: CODE_ENTRY.into(), blob: h.digest().to_string() });
    }
    Ok(out)
}

fn spec_files(fs: &[FileBlob]) -> Vec<&FileBlob> {
    fs.iter().filter(|f| f.path != CODE_ENTRY).collect()
}

/// 渡された結果の形を確かめる。
fn validate_input(stage: &str, input: &ReviewInput) -> Result<(), String> {
    for need in required_reviewers(stage) {
        if !input.reviews.iter().any(|r| r.reviewer == *need) {
            return Err(format!("レビュアー {need} の結果がありません（指摘が無いときも、findings: [] として書きます）"));
        }
    }
    for r in &input.reviews {
        if r.reviewer.trim().is_empty() {
            return Err("reviewer（レビュアーの名前）が空です".into());
        }
        for (i, f) in r.findings.iter().enumerate() {
            let at = format!("{} の指摘 {}", r.reviewer, i + 1);
            if f.summary.trim().is_empty() {
                return Err(format!("{at}：summary（指摘の内容）が空です"));
            }
            if !RESOLUTIONS.contains(&f.resolution.as_str()) {
                return Err(format!("{at}：resolution は {} のどれかです", RESOLUTIONS.join("・")));
            }
            if f.resolution != RESOLUTION_OPEN && f.reason.trim().is_empty() {
                return Err(format!("{at}：直さない指摘には、reason（理由）が要ります"));
            }
        }
    }
    Ok(())
}

/// レビュアーの結果を、今の中身のハッシュ値と一緒に記録する。置き場所と記録を返す。
pub fn record_review(s: &Spec, bundle: &str, input: ReviewInput, tool_version: &str, at: &str) -> Result<(String, Review), String> {
    let (st, _) = parse(bundle)?;
    validate_input(st.name, &input)?;
    let files = review_snapshot(s, bundle)?;
    let round = match load_review(&s.root, bundle)? {
        None => 1,
        Some(prev) if prev.files == files => prev.round.max(1),
        Some(prev) => {
            // 前のレビューの中身が審査・承認されていれば、新しい変更の 1 回目として数え直す
            let signed = [KIND_EXAMINATION, KIND_APPROVAL].iter().any(|k| {
                load(&s.root, k, bundle).ok().flatten().is_some_and(|rec| rec.files.iter().collect::<Vec<_>>() == spec_files(&prev.files))
            });
            if signed { 1 } else { prev.round.max(1) + 1 }
        }
    };
    let rec = Review {
        format: REVIEW_FORMAT.into(),
        bundle: bundle.into(),
        round,
        at: at.into(),
        tool_version: tool_version.into(),
        files,
        reviews: input.reviews,
    };
    let rel = review_path(bundle);
    let abs = join(&s.root, &rel);
    if let Some(d) = abs.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&abs, crate::yaml::emit(&rec.to_yaml())).map_err(|e| e.to_string())?;
    Ok((rel, rec))
}

/// 一人で通す前に要る、AI レビューの条件を確かめる。問題が無ければ空。
pub fn review_problems(s: &Spec, bundle: &str) -> Vec<String> {
    let Ok((st, _)) = parse(bundle) else { return vec![] };
    let rec = match load_review(&s.root, bundle) {
        Ok(Some(r)) => r,
        Ok(None) => return vec![format!("AI レビューの記録がありません（AI が sdh review --from <結果のファイル> {bundle} で残す）")],
        Err(e) => return vec![e],
    };
    let mut out = vec![];
    if rec.format != REVIEW_FORMAT || rec.bundle != bundle {
        out.push("AI レビューの記録の形（format・bundle）が、保存場所と合っていません".to_string());
    }
    match review_snapshot(s, bundle) {
        Ok(cur) if cur == rec.files => {}
        Ok(_) => out.push("AI レビューの後に、内容が変わっています。レビューし直して、記録し直してください".to_string()),
        Err(e) => out.push(e),
    }
    for need in required_reviewers(st.name) {
        if !rec.reviews.iter().any(|r| r.reviewer == *need) {
            out.push(format!("レビュアー {need} の結果が、AI レビューの記録にありません"));
        }
    }
    let open = rec.open();
    if open > 0 {
        out.push(format!("対処していない AI レビューの指摘が {open} 件あります"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(names: &[&str]) -> ReviewInput {
        ReviewInput { reviews: names.iter().map(|n| ReviewerResult { reviewer: n.to_string(), findings: vec![] }).collect() }
    }

    // 実装と検証では、code-reviewer に加えて、コードの境界を見る domain-reviewer の結果も要る。
    #[test]
    fn verify_needs_code_and_domain_reviewers() {
        let err = validate_input("verify", &input(&["code-reviewer"])).unwrap_err();
        assert!(err.contains("domain-reviewer の結果がありません"), "{err}");
        assert!(validate_input("verify", &input(&["code-reviewer", "domain-reviewer"])).is_ok());
    }
}
