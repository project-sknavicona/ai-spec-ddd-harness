//! AI に任せた作業の、人の承諾の案内。要判断事項のページと、仕様の全体像のページの先頭に出す。

use super::escape::esc;
use crate::showcase::domain::materials::{AcceptableWork, Acceptance};

/// 見る人が承諾できる作業と、ほかの人の承諾を待っている作業の案内。どちらも無ければ空。
pub fn acceptance_box(acceptance: &Acceptance) -> String {
    let own = acceptance.own.iter().map(own_text);
    let others = acceptance.others.iter().map(|(story, by)| {
        let (story, by) = (esc(story), esc(by));
        format!("<p>ストーリー {story} の作業は、任せた人（{by}）の承諾を待っています。承諾できるのは、任せた人だけです。</p>")
    });
    let texts: String = own.chain(others).collect();
    if texts.is_empty() { texts } else { format!("<div class=\"howbox\" id=\"acceptance\">{texts}</div>") }
}

fn own_text(work: &AcceptableWork) -> String {
    let day: String = work.deadline.chars().take(10).collect();
    let deadline = match (day.is_empty(), work.is_expired) {
        (true, _) => String::new(),
        (false, false) => format!("AI に直しを続けさせられる期限は {} です。", esc(&day)),
        (false, true) => format!("期限（{}）が過ぎているので、AI に直しを続けさせるには <code>sdh delegate</code> でもう一度任せます。承諾は今もできます。", esc(&day)),
    };
    format!(
        "<p><b>次にすること：承諾</b>　AI に任せた作業（ストーリー {}）の確認が済みました。出来上がりを使って確かめ、よければ端末で <code>sdh complete</code> を打って承諾します。足りない点があれば、承諾せずに AI に伝えます。{deadline}</p>",
        esc(&work.story)
    )
}
