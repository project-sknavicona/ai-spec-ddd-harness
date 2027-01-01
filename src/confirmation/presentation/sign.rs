//! `sdh examine`・`sdh approve`：人が、工程成果物の審査・承認を記録する。

use super::console::{Console, Outcome, Stopped, exit_code, take_yes};
use super::content::content_text;
use super::sign_sheet::SignSheet;
use super::{EXIT_FAIL, EXIT_USAGE, ROOT_HELP, TODAY_HELP};
use crate::confirmation::application::judging::Judging;
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::readiness::RelatedFindings;
use crate::confirmation::application::signing::{Signing, day_of};
use crate::confirmation::domain::resolution::Resolution;
use crate::confirmation::domain::signoff::SignedBy;
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::infrastructure::clock::now_rfc3339;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::confirmed::SignoffKind;
use crate::verdict::domain::decision_point::DecisionPoint;

const YES_HELP: &str = "最後の確認（[y/N]）を y と答えたものとして進める（新しく出た要判断事項の理由は、-y でも聞く）";

/// kind が審査なら `sdh examine`、承認なら `sdh approve` を実行する。tool_version は、記録に書く sdh のバージョン。
pub fn sign(kind: SignoffKind, args: &[String], tool_version: &str, judging: &dyn Judging, console: &mut Console) -> i32 {
    exit_code(run(kind, args, tool_version, judging, console))
}

fn run(kind: SignoffKind, args: &[String], tool_version: &str, judging: &dyn Judging, console: &mut Console) -> Outcome {
    let name = kind.command();
    let (yes, rest) = take_yes(args);
    let options = CommandOptions::new(name).text("root", ".", ROOT_HELP).text("today", "", TODAY_HELP).switch("y", YES_HELP).switch("yes", YES_HELP);
    let Some(given) = options.parse(&rest, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    let yes = yes || given.is_on("y") || given.is_on("yes");
    let today = console.today(given.text("today"))?;
    let [bundle] = given.positional() else {
        let usage = format!("使い方: sdh {name} [-y] <工程成果物>（field・strategy・model・feature・verify・change:<ID>）");
        return Err(console.unusable(usage));
    };
    console.require_human()?;
    let bundle = console.bundle(bundle)?;
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    if bundle.stage() == Stage::Principles {
        return sign_principles(kind, &project, yes, tool_version, console);
    }
    let signing = project.start_signing(kind, &bundle).map_err(|refusal| console.refuse(refusal))?;

    let report = judging.report(&loaded, today);
    let receipt_unchecked = project.check_change_receipt(&bundle, judging, &report).map_err(|refusal| console.refuse(refusal))?;
    let findings = RelatedFindings::of(&report, &bundle, &signing.files);
    findings.refuse_errors(&bundle, "確認してください").map_err(|refusal| console.refuse(refusal))?;

    // 要判断事項を求められなければ、出さずに進む
    let points = |bundle: &BundleName| judging.decision_points(&loaded, bundle).unwrap_or_default();
    let own_points = points(&bundle);
    let sheet = SignSheet { project: &project, signing: &signing, report: &report, findings: &findings, points: &own_points, receipt_unchecked };
    console.write(sheet.text());
    let snapshot = project.signing_snapshot(&signing).map_err(|refusal| console.refuse(refusal))?;
    let content = content_text(&loaded.root, &snapshot.shown(), &project.previous_files(&signing), (!project.principles_broken()).then(|| project.principle_statements()).as_ref());
    console.write(format_args!("\n■ 内容\n{content}"));
    if yes {
        console.say(format_args!("\n{}します（-y）", kind.text()));
    } else {
        console.ask_or_stop(format_args!("\n{} しますか？", kind.text()), "やめました")?;
    }

    let signed = SignedBy { by: signing.who.clone(), at: now_rfc3339(), tool_version: tool_version.to_string() };
    let mut answers = vec![];
    for bundle in signing.bundles() {
        let points = if bundle == signing.bundle { own_points.clone() } else { points(&bundle) };
        let new = ask_reasons(console, &project, &signing, &bundle, &points, &signed)?;
        if !new.is_empty() {
            answers.push((bundle, new));
        }
    }
    let saved = project.save_signing(&signing, snapshot, &signed, answers).map_err(|reason| console.unusable(reason))?;
    let round = saved.round.map(|round| format!("。{bundle} は見直しの後 {round} 回目")).unwrap_or_default();
    console.say(format_args!("記録しました：{}（この記録をコミットしてください{round}）", saved.paths.join("・")));
    Ok(())
}

/// 原則の審査。ファイルの差分ではなく、原則ごとの文・理由・迷った点を表示する。
fn sign_principles(kind: SignoffKind, project: &ConfirmedProject, yes: bool, tool_version: &str, console: &mut Console) -> Outcome {
    if kind != SignoffKind::Examination {
        return Err(console.unusable("工程成果物 principles は審査で確定します（sdh examine principles）"));
    }
    let signing = project.start_principle_signing().map_err(|refusal| console.refuse(refusal))?;
    let mut text = String::from("■ 原則の審査\n");
    if signing.candidates.is_empty() && signing.deleted.is_empty() {
        text.push_str("\n確定する原則はありません。空の一覧を記録します\n");
    }
    for principle in &signing.candidates {
        let doubts = if principle.doubts.is_empty() { " なし".to_string() } else { principle.doubts.iter().map(|d| format!("\n    - {d}")).collect() };
        text.push_str(&format!(
            "\n【{}】{}\n  文：{}\n  理由：{}\n  迷った点：{}\n",
            principle.label,
            principle.id,
            principle.statement,
            principle.rationale,
            doubts.trim_start()
        ));
    }
    if !signing.deleted.is_empty() {
        text.push_str(&format!("\n■ 削除した原則\n  {}\n", signing.deleted.join("\n  ")));
    }
    console.write(text);
    if yes {
        console.say(format_args!("\n{}します（-y）", kind.text()));
    } else {
        console.ask_or_stop(format_args!("\n{} しますか？", kind.text()), "やめました")?;
    }
    let path = project.save_principle_signing(signing, &now_rfc3339(), tool_version).map_err(|reason| console.unusable(reason))?;
    console.say(format_args!("記録しました：{path}（この記録をコミットしてください）"));
    Ok(())
}

/// 残っている要判断事項ごとに、そのままでよいとした理由を聞く。前にそのままでよいとした項目は、聞き直さない。
/// 理由は `-y` でも聞く。入力が終わったら、何も記録せずに終わる。
fn ask_reasons(
    console: &mut Console,
    project: &ConfirmedProject,
    signing: &Signing,
    bundle: &BundleName,
    points: &[DecisionPoint],
    signed: &SignedBy,
) -> Result<Vec<Resolution>, Stopped> {
    if points.is_empty() {
        return Ok(vec![]);
    }
    let past = project.records.resolutions(bundle).map_err(|reason| console.unusable(reason))?;
    let (mut settled, mut new) = (vec![], vec![]);
    for (i, point) in points.iter().enumerate() {
        match past.settled(&point.key) {
            Some(last) => settled.push((i + 1, point, last)),
            None => new.push((i + 1, point)),
        }
    }
    if !settled.is_empty() {
        let count = settled.len();
        console.say(format_args!("\n■ {bundle} の残っている要判断事項のうち {count} 件は、前にそのままでよいと決めたので、聞き直しません"));
    }
    for (number, point, last) in settled {
        let note = if last.note.is_empty() { String::new() } else { format!("：{}", last.note) };
        console.say(point_text(number, point));
        console.say(format_args!("    前の判断（{}・{}）{note}", day_of(&last.at), last.by));
    }
    if new.is_empty() {
        return Ok(vec![]);
    }
    console.say(format_args!(
        "\n■ {bundle} の残っている要判断事項 {} 件を、そのままでよいと決めたものとして記録します。項目ごとに理由を書いてください（省略できません）",
        new.len()
    ));
    let mut answers = vec![];
    for (number, point) in new {
        console.say(point_text(number, point));
        let Some(reason) = console.read_reason() else {
            console.say("\n理由が無いので、やめました（何も記録していません）");
            return Err(Stopped(EXIT_FAIL));
        };
        answers.push(Resolution::accepted(&point.key, &point.title, &reason, &signed.by, &signed.at, signing.kind.command()));
    }
    Ok(answers)
}

/// 要判断事項の番号・規則・問い。
fn point_text(number: usize, point: &DecisionPoint) -> String {
    format!("  決めること {number}（{}）：{}", point.key.rule(), point.title)
}
