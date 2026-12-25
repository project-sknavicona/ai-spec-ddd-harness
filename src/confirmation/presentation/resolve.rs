//! `sdh resolve`：要判断事項の一覧と前の対処を示すか、直したことを記録する。

use super::console::{Console, Outcome, Stopped, exit_code};
use super::{EXIT_USAGE, ROOT_HELP};
use crate::confirmation::application::judging::Judging;
use crate::confirmation::application::project::ConfirmedProject;
use crate::confirmation::application::signing::day_of;
use crate::confirmation::domain::resolution::{Resolution, ResolutionRecords};
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::infrastructure::clock::now_rfc3339;
use crate::foundation::infrastructure::git;
use crate::specification::domain::bundle::BundleName;
use crate::verdict::domain::decision_point::DecisionPoint;
use crate::verdict::domain::decision_point::resolution_key;
use crate::verdict::presentation::decision_text::decision_key_text;

const USAGE: &str = "使い方: sdh resolve [--note <何をどう直したか>] <工程成果物> [<番号|鍵>]（項目を指すときは --note が要る。番号は要判断事項の一覧の「決めること」の番号。鍵は 規則:場所）";

pub fn resolve(args: &[String], judging: &dyn Judging, console: &mut Console) -> i32 {
    exit_code(run(args, judging, console))
}

fn run(args: &[String], judging: &dyn Judging, console: &mut Console) -> Outcome {
    let options = CommandOptions::new("resolve").text("root", ".", ROOT_HELP).text("note", "", "何をどう直したか（項目を指定するときは必須）");
    let Some(given) = options.parse(args, console.stderr) else { return Err(Stopped(EXIT_USAGE)) };
    let (bundle, pick) = match given.positional() {
        [bundle] => (bundle, None),
        [bundle, pick] => (bundle, Some(pick)),
        _ => return Err(console.unusable(USAGE)),
    };
    let bundle = console.bundle(bundle)?;
    let loaded = console.load(given.text("root"))?;
    let project = ConfirmedProject::new(&loaded);
    let points = judging.decision_points(&loaded, &bundle).map_err(|reason| console.unusable(reason))?;
    let past = project.records.resolutions(&bundle).map_err(|reason| console.unusable(reason))?;
    let Some(pick) = pick else {
        console.write(list_text(&bundle, &points, &past));
        return Ok(());
    };
    let picked = Picked::find(pick, &bundle, &points, &past).map_err(|reason| console.unusable(reason))?;
    let note = given.text("note").trim();
    if note.is_empty() {
        return Err(console.unusable("--note に、何をどう直したかを書いてください"));
    }
    let resolution = Resolution::fixed(&picked.key, &picked.title, note, &git::user_email(&loaded.root), &now_rfc3339());
    let path = project.add_resolutions(&bundle, vec![resolution]).map_err(|reason| console.unusable(reason))?;
    let gone = if picked.is_gone { "。今の要判断事項の一覧には無い項目なので、直して消えた項目として残しました" } else { "" };
    console.say(format_args!("記録しました：{path}（{} を直した{gone}。この記録をコミットしてください）", picked.key));
    Ok(())
}

/// 要判断事項の番号・鍵・問いと、前の対処。
fn list_text(bundle: &BundleName, points: &[DecisionPoint], past: &ResolutionRecords) -> String {
    if points.is_empty() {
        return format!("{bundle} の要判断事項の一覧に、決めることはありません\n");
    }
    let one = |(i, point): (usize, &DecisionPoint)| {
        let past: String = past.of(&point.key).into_iter().map(past_text).collect();
        decision_key_text(i + 1, point) + &past
    };
    points.iter().enumerate().map(one).collect()
}

fn past_text(resolution: &Resolution) -> String {
    let note = if resolution.note.is_empty() { String::new() } else { format!("：{}", resolution.note) };
    format!("  前の対処：{}（{}・{}）{note}\n", resolution.how_text(), day_of(&resolution.at), resolution.by)
}

/// 利用者が選んだ項目。
struct Picked {
    key: resolution_key::ResolutionKey,
    title: String,
    /// 直したので、今の一覧には無い
    is_gone: bool,
}

impl Picked {
    /// 番号は今の一覧から、鍵は今の一覧に無くても選べる。
    fn find(pick: &str, bundle: &BundleName, points: &[DecisionPoint], past: &ResolutionRecords) -> Result<Picked, String> {
        let point = match pick.parse::<usize>() {
            Ok(number) => {
                let point = number.checked_sub(1).and_then(|at| points.get(at));
                Some(point.ok_or_else(|| format!("{bundle} で決めることは {} 件です（sdh resolve {bundle} で一覧）", points.len()))?)
            }
            Err(_) => points.iter().find(|point| point.key.to_string() == pick),
        };
        if let Some(point) = point {
            return Ok(Picked { key: point.key.clone(), title: point.title.clone(), is_gone: false });
        }
        let not_a_key = || format!("{pick} は項目の番号でも鍵（規則:場所。例 F4:field-reader-go）でもありません（sdh resolve {bundle} で一覧）");
        let key = resolution_key::ResolutionKey::written(pick).ok_or_else(not_a_key)?;
        let title = past.of(&key).last().map(|last| last.title.clone()).unwrap_or_default();
        Ok(Picked { key, title, is_gone: true })
    }
}
