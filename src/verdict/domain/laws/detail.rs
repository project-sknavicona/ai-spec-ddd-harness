//! 詳細（`spec/detail/`、AI の領域）の法則：DETAIL-REF・DETAIL-STALE。
//! 人の領域と意味の上で食い違っていないかは見ない（AI レビュアーとテストが見る）。

use crate::specification::domain::detail::DetailSource;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// ファイルのハッシュ値。詳細に書いた値と、今のファイルの値を比べる。
type ContentDigest = crate::specification::domain::content_digest::ContentDigest;

/// DETAIL-REF：詳細の形が正しく、derives_from が仕様にある要素を指しているか。
pub fn reference(input: &JudgeInput) -> LawOutcome {
    const LAW: &str = "DETAIL-REF";
    let mut findings = vec![];
    for detail in &input.details {
        match &detail.sources {
            Err(why) => {
                let question = "この詳細は、どの決定（人の領域の要素）から導いたものですか";
                findings.push(Finding::error(LAW, format!("AI の領域の詳細の形が違います：{why}"), question).at([&detail.path]));
            }
            Ok(sources) => findings.extend(sources.iter().filter(|s| s.file.is_none()).map(|DetailSource { element, .. }| {
                let message = format!("AI の領域の詳細が、人の領域に無い要素 {element} を指しています");
                let question = format!("{element} は消えたか、名前が変わりましたか。詳細の derives_from を直しますか");
                Finding::error(LAW, message, question).at([&detail.path])
            })),
        }
    }
    LawOutcome { findings, ..Default::default() }
}

/// DETAIL-STALE：詳細を書いた後に、もとの要素のあるファイルが変わっていないか。ファイルを読めなければ、何も出さない。
pub fn stale(input: &JudgeInput) -> LawOutcome {
    let mut findings = vec![];
    for detail in &input.details {
        for source in detail.sources.iter().flatten().filter(|s| has_changed(&s.written, &s.current)) {
            let Some(file) = &source.file else { continue };
            let message = format!("AI の領域の詳細が古くなっています（{} のある {file} が、詳細を書いた後に変わった）", source.element);
            findings.push(Finding::warning("DETAIL-STALE", message, "詳細を、今の決定に合わせて書き直しますか").at([&detail.path, file]));
        }
    }
    LawOutcome { findings, ..Default::default() }
}

/// 書いた値が、今の値（改行を直した値と、直さない値）のどれとも違うか。読めないファイルには今の値が無く、変わったとはみなさない。
fn has_changed(written: &ContentDigest, current: &[ContentDigest]) -> bool {
    !current.is_empty() && !current.contains(written)
}
