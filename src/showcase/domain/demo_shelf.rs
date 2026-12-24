//! デモの一覧の並び：製品、ストーリーごとの最新と「これまでの変更」、どれにもつながらないもの。

use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::demo_script::{DemoKind, DemoScript, INITIAL_EDITION};

/// 一覧に出すデモ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedDemo {
    /// 台本の名前（`product`・`story-STORY-0001` など）。URL の `#` の後ろに使う
    pub name: String,
    pub kind: DemoKind,
    pub title: String,
    pub summary: String,
    /// 製品の紹介文。製品のデモだけが持つ
    pub about: String,
    pub story: String,
    pub change: String,
    /// 最初に作ったときの版か
    pub is_initial: bool,
    /// 変えた日か、最初に作った日。分からなければ空
    pub date: String,
    /// 読み上げの声のクレジット
    pub credit: String,
    pub slides: usize,
    /// 通しで再生したときの長さ（秒）
    pub seconds: i64,
    /// HTML を作ってあるか
    pub is_built: bool,
    /// 台本を読めないか
    pub is_broken: bool,
}

impl ListedDemo {
    /// 読めた台本のデモ。日付は、台本に書いてあるもの。
    pub fn of(name: &str, script: DemoScript, is_built: bool) -> ListedDemo {
        ListedDemo {
            name: name.into(),
            kind: script.kind(),
            slides: script.slides().len(),
            seconds: script.seconds(),
            credit: script.effective_voice().credit,
            is_initial: script.edition == INITIAL_EDITION,
            title: script.title,
            summary: script.summary,
            about: script.about,
            story: script.story,
            change: script.change,
            date: script.date,
            is_built,
            is_broken: false,
        }
    }

    /// 読めない台本のデモ。種類とストーリーは、台本の名前から決める。
    pub fn broken(name: &str) -> ListedDemo {
        let story = name.strip_prefix("story-").filter(|story| !story.ends_with("-initial"));
        let kind = match story {
            Some(_) => DemoKind::Story,
            None if name == "product" => DemoKind::Product,
            None => DemoKind::Unknown,
        };
        ListedDemo {
            name: name.into(),
            kind,
            title: name.into(),
            summary: String::new(),
            about: String::new(),
            story: story.unwrap_or_default().into(),
            change: String::new(),
            is_initial: false,
            date: String::new(),
            credit: String::new(),
            slides: 0,
            seconds: 0,
            is_built: false,
            is_broken: true,
        }
    }

    /// 日付を画面に出すデモか。
    pub fn shows_date(&self) -> bool {
        self.is_initial || self.kind == DemoKind::Change
    }

    /// 通しで再生したときの、おおよその長さ。
    pub fn length(&self) -> String {
        match (self.seconds + 30) / 60 {
            minutes if minutes >= 1 => format!("約 {minutes} 分"),
            _ => format!("約 {} 秒", self.seconds),
        }
    }
}

/// 一覧の 1 項目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShelfRow<'a> {
    Product(&'a ListedDemo),
    Story {
        story: &'a str,
        latest: Option<&'a ListedDemo>,
        /// これまでの変更。新しい順で、最初に作ったときの版が最後
        history: Vec<&'a ListedDemo>,
        /// 上のデモと同じストーリー・変更要求の、2 つ目から後のデモ。カードにはしない
        duplicates: Vec<&'a ListedDemo>,
    },
    /// どのストーリーにもつながらないデモ
    Loose(&'a ListedDemo),
}

/// 並べたデモの一覧。
///
/// stories は仕様のストーリーの ID。changes は、変更要求の ID と、影響するストーリーの ID。
/// 変更点のデモは、影響するすべてのストーリーに出す。
pub fn shelf<'a>(demos: &'a [ListedDemo], stories: &[&'a str], changes: &[(String, Vec<String>)]) -> Vec<ShelfRow<'a>> {
    let mut rest: Vec<&ListedDemo> = demos.iter().collect();
    let mut rows: Vec<ShelfRow> = take(&mut rest, |demo| demo.kind.is_product()).into_iter().map(ShelfRow::Product).collect();
    let mut placed: BTreeMap<&str, &ListedDemo> = BTreeMap::new();
    for story in stories {
        let mut duplicates = vec![];
        let mut first = |is_wanted: &dyn Fn(&ListedDemo) -> bool| {
            let mut taken = take(&mut rest, is_wanted).into_iter();
            let first = taken.next();
            duplicates.extend(taken);
            first
        };
        let latest = first(&|demo| demo.kind == DemoKind::Story && demo.story == *story);
        let initial = first(&|demo| demo.kind == DemoKind::InitialStory && demo.story == *story);
        let mut history = vec![];
        for (change, _) in changes.iter().filter(|(_, affected)| affected.iter().any(|id| id == story)) {
            let found = placed.get(change.as_str()).copied();
            let found = found.or_else(|| first(&|demo| demo.kind == DemoKind::Change && demo.change == *change));
            if let Some(demo) = found {
                placed.insert(change, demo);
                history.push(demo);
            }
        }
        // 日付の無い変更は、まだコミットしていないので、いちばん新しい
        history.sort_by_key(|demo| Reverse((demo.date.is_empty(), &demo.date, &demo.change)));
        history.extend(initial);
        rows.push(ShelfRow::Story { story, latest, history, duplicates });
    }
    rows.extend(rest.into_iter().map(ShelfRow::Loose));
    rows
}

/// 条件に合うデモを、残りから取り出す。
fn take<'a>(rest: &mut Vec<&'a ListedDemo>, is_wanted: impl Fn(&ListedDemo) -> bool) -> Vec<&'a ListedDemo> {
    let (taken, left) = rest.iter().partition(|demo| is_wanted(demo));
    *rest = left;
    taken
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(id: &str, date: &str) -> ListedDemo {
        ListedDemo { kind: DemoKind::Change, change: id.into(), date: date.into(), is_broken: false, ..ListedDemo::broken(&format!("change-{id}")) }
    }

    #[test]
    fn newest_change_comes_first_and_the_initial_edition_last() {
        let initial = ListedDemo { kind: DemoKind::InitialStory, story: "S".into(), is_initial: true, date: "2026-12-21".into(), ..ListedDemo::broken("i") };
        let demos = [initial, change("C1", "2027-01-10"), change("C2", "2027-03-01"), change("C3", "")];
        let changes: Vec<(String, Vec<String>)> = ["C1", "C2", "C3"].map(|id| (id.to_string(), vec!["S".to_string(), "T".to_string()])).into();
        let rows = shelf(&demos, &["S", "T"], &changes);
        let names = |row: &ShelfRow| match row {
            ShelfRow::Story { history, .. } => history.iter().map(|demo| demo.name.clone()).collect::<Vec<_>>(),
            _ => vec![],
        };
        assert_eq!(names(&rows[0]), ["change-C3", "change-C2", "change-C1", "i"]);
        // 同じ変更を、影響する別のストーリーにも出す
        assert_eq!(names(&rows[1]), ["change-C3", "change-C2", "change-C1"]);
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn broken_script_is_placed_by_its_name() {
        let kinds = ["product", "story-S", "story-S-initial", "change-C"].map(|name| ListedDemo::broken(name).kind);
        assert_eq!(kinds, [DemoKind::Product, DemoKind::Story, DemoKind::Unknown, DemoKind::Unknown]);
    }

    #[test]
    fn length_is_rounded_to_minutes() {
        let length = |seconds| ListedDemo { seconds, ..ListedDemo::broken("product") }.length();
        assert_eq!([length(29), length(30), length(89), length(90)], ["約 29 秒", "約 1 分", "約 1 分", "約 2 分"]);
    }
}
