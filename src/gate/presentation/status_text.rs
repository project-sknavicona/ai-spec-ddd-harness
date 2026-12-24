//! sdh status の表示。

use crate::confirmation::domain::signoff::Standing;
use crate::gate::application::status_reads::{BundleStatus, Entrusted, Fold, RestartNotice, SoloStatus, StatusReads};
use crate::gate::domain::unclaimed_observation::UnclaimedObservation;
use crate::showcase::application::explain::tracked_audio;
use crate::verdict::domain::correction::Corrections;

const OLD_RECORDS: &str = "前のバージョンの、機能ごとの審査・承認の記録は使いません（機能仕様と実装と検証は、機能全部をまとめて確認します。確認し直した後に削除してください）";
const ANYTIME: &str = "工程の順と別に、いつでもできること（変更要求の承認。一人で通せるものは審査。仕様が確定してから打つと、やり直しが少ない。影響範囲に受入基準があれば、テストの受領証で通ってから）：";
const UNCLAIMED: &str = "どの変更要求の出典（sources）にもなっていない観測記録（通しの約束・不変条件・法則に関わるものが先。直す（修復）か、仕様を変える（変更要求）かは、AI に /sdh:sdh-run で頼むと切り分ける）：";

/// 案件の工程の状態を、人と AI が読む文字にする。
pub fn status_text(status: &StatusReads) -> String {
    let (spec, root) = (&status.loaded.spec, &status.loaded.root);
    let entrusted = status.entrusted();
    let is_entrusted = matches!(entrusted, Entrusted::ToPanel { .. });
    let mut lines: Vec<String> = status.bundles.iter().map(bundle_line).collect();

    let mut open_changes: Vec<String> = status.open_changes().map(|change| to_do(change, is_entrusted)).collect();
    let next = match status.next() {
        Some(next) => to_do(next, is_entrusted),
        None if open_changes.is_empty() => "すべての工程が確認済みです".into(),
        None => open_changes.remove(0),
    };
    lines.push(format!("\n次にすること：{next}"));

    lines.push(entrusted_line(&entrusted));
    if !spec.stories.is_empty() {
        let ids: Vec<&str> = spec.stories.iter().map(|story| story.value.id.as_str()).collect();
        lines.push(format!("ストーリー：{} 件（{}。関連は sdh story tree で見られる）", ids.len(), ids.join("・")));
    }
    lines.extend(listed("デモ（AI に /sdh:sdh-run で頼むと作る）：", status.demo_notices()));
    let old = status.unused_records();
    if !old.is_empty() {
        lines.push(format!("{OLD_RECORDS}：{}", old.join("・")));
    }
    if let Some(notice) = status.round_notice() {
        lines.extend(notice.fold.as_ref().map(fold_line));
        lines.extend(notice.proposal.iter().flat_map(|proposal| restart_lines(proposal, is_entrusted)));
    }
    lines.extend(listed(ANYTIME, open_changes));
    lines.extend(status.solo().iter().flat_map(solo_lines));
    lines.extend(correction_lines(&Corrections::count(spec)));
    let audio = tracked_audio(root);
    if let Some(first) = audio.first() {
        let how = "音声は sdh で作り直せるので、git に入れません（git rm --cached で外す。手元のファイルは残る）";
        lines.push(format!("git に入っている音声：{} 件（{first} など）。{how}", audio.len()));
    }
    lines.extend(listed(UNCLAIMED, UnclaimedObservation::list(spec)));
    lines.join("\n") + "\n"
}

/// 見出しと、字下げした項目。項目が無ければ、見出しも出さない。
fn listed(heading: &str, items: Vec<impl ToString>) -> Vec<String> {
    let heading = (!items.is_empty()).then(|| heading.to_string());
    heading.into_iter().chain(items.iter().map(|item| format!("  {}", item.to_string()))).collect()
}

fn bundle_line(status: &BundleStatus) -> String {
    let label = match status.confirmed.standing {
        Standing::Valid => "有効",
        Standing::Stale(_) => "失効",
        Standing::Missing => "まだ",
    };
    let reason = status.stale_reason().map(|reason| format!("（{reason}）")).unwrap_or_default();
    let rounds = status.rounds.map(|rounds| format!("　確認した回数：見直しの後 {rounds} 回")).unwrap_or_default();
    let by_panel = if status.is_by_panel() { "　AI の合議で確認した" } else { "" };
    format!("{:<22} {}：{label}{reason}{rounds}{by_panel}", status.bundle.to_string(), status.confirmed.kind.text())
}

/// 工程成果物を確認する方法。
fn to_do(status: &BundleStatus, is_entrusted: bool) -> String {
    let (bundle, kind) = (&status.bundle, status.confirmed.kind);
    if is_entrusted {
        format!("{bundle} の AI の合議（AI に任されています。AI が /sdh:sdh-run の中で sdh panel --from <票> {bundle} で記録する）")
    } else {
        format!("{bundle} の{}（sdh {} {bundle}）", kind.text(), kind.command())
    }
}

fn entrusted_line(entrusted: &Entrusted) -> String {
    let how = match entrusted {
        Entrusted::ToPerson => "人が都度行う".to_string(),
        Entrusted::ToPersonAfter(delegation) => {
            let story = &delegation.story;
            format!("人が都度行う（前の作業（ストーリー {story}）の委任は使い終わりました。次の作業を AI に任せるかは、始めるときに人が決めます）")
        }
        Entrusted::ToPanel { delegation, last } => {
            let (story, by) = (&delegation.story, &delegation.by);
            let last = last.as_ref().map_or_else(|| format!("ストーリー {story} の変更要求"), |bundle| bundle.to_string());
            let scope = format!("ストーリー {story}。{last} を確認するまでの 1 回。任せた人 {by}。やめるときは sdh delegate --revoke");
            format!("AI の合議（賛成派 2・中立 1・反対派 2 の多数決）に任されています（{scope}）")
        }
    };
    format!("審査・承認の任せ方：{how}")
}

fn fold_line(fold: &Fold) -> String {
    let Fold { from, into, rounds, limit } = fold;
    let again = rounds + 1;
    format!(
        "確認の回数：{from} は見直しの後 {rounds} 回確認しています（目安 {limit} 回）。{from} の修正は、{into} の確認にまとめられます（sdh approve|examine {into}）。{from} を {again} 回目として確認することもできます"
    )
}

/// 任されている間は、見直すかを人に聞かずに進む。
fn restart_lines(notice: &RestartNotice, is_entrusted: bool) -> Vec<String> {
    let RestartNotice { bundle, over, origin } = notice;
    let (heading, how) = if is_entrusted {
        (
            format!("確認の目安を超えています（{bundle} の確認）。AI の合議に任されているので、見直さずにこのまま確認して進みます："),
            format!("  人が見直したいときは：sdh delegate --revoke でやめてから sdh restart {origin} --reason <理由>"),
        )
    } else {
        let note = format!("直しの起点は {origin}。別の工程からも始められる。その工程から後の回数は 0 になる");
        (
            format!("見直しの提案（{bundle} の確認が、目安を超えています。見直すかどうかは人が決めます）："),
            format!("  工程を一から見直すなら：sdh restart {origin} --reason <理由>（{note}）"),
        )
    };
    [heading].into_iter().chain(over.iter().map(|item| format!("  - {item}"))).chain([how]).collect()
}

fn solo_lines(solo: &SoloStatus) -> Vec<String> {
    let blocked = solo.blocked.iter().map(|(bundle, reasons)| format!("{bundle}：{}", reasons.join("／"))).collect();
    let mut lines = listed("一人で通せない工程成果物（書いた人以外の承認が要る理由）：", blocked);
    if solo.passed.is_empty() {
        lines.push("一人で通した工程成果物：0 件".into());
        return lines;
    }
    let passed: Vec<String> = solo.passed.iter().map(|(bundle, _)| bundle.to_string()).collect();
    lines.push(format!("一人で通した工程成果物：{} 件（{}）", passed.len(), passed.join("・")));
    let corrected = solo.passed.iter().filter(|(_, corrections)| !corrections.is_empty());
    let corrected: Vec<String> = corrected.map(|(bundle, corrections)| format!("{bundle}（{}）", corrections.join("・"))).collect();
    let list = if corrected.is_empty() { String::new() } else { format!("：{}", corrected.join("、")) };
    lines.push(format!("  うち、不備の訂正（cause: correction）の変更要求が出ているもの：{} 件{list}", corrected.len()));
    lines
}

/// 不備の訂正の集計。集中しているかは、人が見て決める。
fn correction_lines(corrections: &Corrections) -> Vec<String> {
    let Corrections { changes, by_step, by_element, without_cause } = corrections;
    if changes.is_empty() {
        return vec![];
    }
    let steps: Vec<String> = by_step.iter().map(|(step, count)| format!("{} {count} 件", step.label())).collect();
    let elements: Vec<String> = by_element.iter().map(|(element, count)| format!("{element} {count} 件")).collect();
    let mut lines = vec![
        format!("不備の訂正（cause: correction）の変更要求：{} 件（{}）", changes.len(), changes.join("・")),
        format!("  工程ごと：{}", if steps.is_empty() { "（なし）".into() } else { steps.join("、") }),
        format!("  要素ごと：{}", elements.join("、")),
    ];
    if *without_cause > 0 {
        lines.push(format!("  原因の種類（cause）が無い変更要求 {without_cause} 件は、数えていません"));
    }
    lines
}
