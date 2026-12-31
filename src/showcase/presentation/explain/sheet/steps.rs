//! 記録のしかた：先に済ませる工程、打つコマンド、直してほしいときの伝え方。

use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::labels::{bundle_title, usual_signoff};
use crate::showcase::presentation::explain::parts::sheet_href;
use crate::specification::domain::bundle::BundleName;
use crate::verdict::domain::confirmed::SignoffStatus;

/// 記録のしかたの囲み。
pub fn how_to_record(given: &Materials, stage: &StageMaterial) -> String {
    let signoff = usual_signoff(stage.name.stage());
    let how = signoff.text();
    let mut steps = earlier_stages(given, &given.unconfirmed_before(&stage.name), how);
    if let Some(previous) = stage.name.previous() {
        steps.push_str(&format!(
            "<li>この{how}の記録には、前の工程（{}まで）の今の内容も一緒に入ります（前の工程が変わったら、この記録も失効させるため）。前の工程の内容は、それぞれの審査・承認で確認したものとして扱います。ここで読み直す必要はなく、あなたが引き受けるのは、このページの「決めること」です。</li>",
            esc(&bundle_title(&previous))
        ));
    }
    if given.delegated && given.completion.own.is_none() && !given.completion.has_principles_to_examine {
        steps.push_str("<li>今は、審査・承認を AI の合議に任せています（<code>sdh delegate</code>）。合議で過半数が賛成すれば記録されるので、人が打つコマンドはありません。人が自分で確認したいときは、次のとおりにします。</li>");
    }
    steps.push_str(&format!(
        "<li>このページの「決めること」を読んで決めます。よければ、端末で <code>sdh {} {}</code> を打って記録します（AI のセッションの中では打てません）。よくなければ記録せず、直してほしい所を、項目の番号を添えて書いた人に伝えます。<details class=\"how2\"><summary>伝え方の型</summary>伝える先は、書いた人（仕様を AI に書かせているなら、その AI のセッション）。型：「決めること 2：直してほしい（何を）」「決めること 3：質問（何を）」「決めること 1：よいが気になる（何が）」「決めること 4：保留（何があれば決められるか）」。</details></li>",
        signoff.command(),
        esc(&stage.name.to_string())
    ));
    format!("<details class=\"howbox\"><summary>記録のしかた（前の工程・コマンド・伝え方）</summary><ol class=\"howto\">{steps}</ol></details>")
}

/// 先に済ませる、まだ有効でない工程。直前だけでなく、いちばん前のものからすべて挙げる。
fn earlier_stages(given: &Materials, unconfirmed: &[BundleName], how: &str) -> String {
    match unconfirmed {
        [] => String::new(),
        [only] => {
            let signoff = given.signoff_kind(only);
            format!(
                "<li>先に、前の工程（{}）の{}を済ませます（今は{}。<a href=\"{}\">その要判断事項の一覧</a>を読み、端末で <code>sdh {} {only}</code>）。この{how}は、前の工程が有効になってからできます。</li>",
                esc(&bundle_title(only)),
                signoff.text(),
                if given.status(only) == SignoffStatus::Stale { "失効" } else { "まだ記録が無い" },
                sheet_href(only),
                signoff.command()
            )
        }
        several => {
            let link = |name: &BundleName| {
                format!("<a href=\"{}\">{}</a>（<code>sdh {} {name}</code>）", sheet_href(name), esc(&bundle_title(name)), given.signoff_kind(name).command())
            };
            let list: Vec<String> = several.iter().map(link).collect();
            format!("<li>先に、前の工程を順に済ませます（どれもまだ有効でない）：{}。この{how}は、それらが有効になってからできます。</li>", list.join(" → "))
        }
    }
}
