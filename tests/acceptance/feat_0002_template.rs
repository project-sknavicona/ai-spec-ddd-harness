//! FEAT-0002-TEMPLATE の受入テスト：init・new・story・migrate。
//! コマンドの関数を直接呼ぶ。`sdh check` は、本番の入口から動かす。

use std::collections::BTreeMap;

use sdh::foundation::domain::date::parse_rfc3339;
use sdh::foundation::infrastructure::clock;
use sdh::specification::application::load::load;
use sdh::specification::application::create::unused_id;
use sdh::specification::domain::identifier::is_time_number;
use sdh::specification::domain::migration::{Migration, migrate};
use sdh::specification::domain::numbering::new_id;
use sdh::specification::domain::position::Positions;
use sdh::specification::presentation::new::new_element_at;

use super::support::judging::{checked, listed};
use super::support::spec_project::{CONTEXT_MAP, FIELD, SpecProject, command, feature, lines, real_ids};
use super::support::{Output, Workspace, repo_file};

const NO_OLD_FILE: &str = "移すファイルはありません（すべて今の形式のバージョンです）\n";

/// init を実行した直後の案件。
fn initialized() -> Workspace {
    let w = Workspace::empty();
    assert_eq!(command(&w, &["init"]).code, 0);
    w
}

/// 案件のすべてのファイルの中身。
fn contents(w: &Workspace) -> BTreeMap<String, Vec<u8>> {
    w.files().into_iter().map(|f| (f.clone(), std::fs::read(w.join(&f)).unwrap())).collect()
}

/// 形の誤り。
fn problems(w: &Workspace) -> Vec<String> {
    let found = lines(&load(w.path()).unwrap().all_problems("0.9.19"));
    println!("実際: 形の誤り={found:?}");
    found
}

fn expect(output: &Output, code: i32, stdout: &str, stderr: &str) {
    assert_eq!((output.code, output.stdout.as_str(), output.stderr.as_str()), (code, real_ids(stdout).as_str(), stderr));
}

/// 名前が head で始まり tail で終わるファイルを作ったことを確かめ、その間にある番号を返す。
fn created(output: &Output, head: &str, tail: &str) -> String {
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    let path = output.stdout.strip_prefix("作りました：").unwrap().strip_suffix('\n').unwrap();
    let number = path.strip_prefix(head).and_then(|rest| rest.strip_suffix(tail)).unwrap_or_else(|| panic!("{path}"));
    assert!(is_time_number(number), "{number}");
    number.to_string()
}

/// 新しいファイルを作り、そのパスを返す。
fn new_file(w: &Workspace, args: &[&str]) -> String {
    let output = command(w, args);
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    output.stdout.strip_prefix("作りました：").unwrap().trim_end().to_string()
}

/// 時刻 time に、案件 w で付ける、種類 kind の番号の ID。
fn id_at(w: &Workspace, kind: &str, time: &str) -> Result<String, String> {
    let loaded = load(w.path()).unwrap();
    let id = unused_id(&loaded, kind, "", parse_rfc3339(time).unwrap());
    println!("実際: {time} の {kind}={id:?}");
    id
}

/// 何も無い案件で、時刻 time に付ける番号。
fn number_at(time: &str) -> String {
    new_id("FEAT", parse_rfc3339(time).unwrap(), &Positions::default(), &[]).unwrap()["FEAT-".len()..].to_string()
}

/// 詳細にある、見出し heading のひな型。
fn template(heading: &str) -> String {
    let detail = repo_file("spec/detail/FEAT-0002-TEMPLATE.md").replace("\r\n", "\n");
    let section = detail.split_once(&format!("\n## {heading}\n")).unwrap_or_else(|| panic!("{heading} のひな型が無い")).1;
    let body = section.split_once("```\n").unwrap().1;
    body.split_once("\n```\n").unwrap().0.to_string() + "\n"
}

/// ファイルの中で、key で始まる行の値。
fn line<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| line.strip_prefix(key))
}

#[test]
fn ac_0002_01_init() {
    let w = Workspace::empty();
    expect(&command(&w, &["init"]), 0, "作りました：spec/field.yaml\n作りました：spec/harness.yaml\n作りました：spec/strategic/context-map.yaml\n", "");
    for path in w.files() {
        assert_eq!(w.read(&path), template(&format!("init：{path}")), "{path}");
    }
    assert!(problems(&w).is_empty());
    let (code, json) = checked(w.path());
    assert_eq!((code, listed(&json, "findings").len()), (0, 0));
    // 比較する基点が無いことが未観測に出るので、条件付きの合格になる
    assert_eq!(json.get("verdict").and_then(|v| v.as_str()), Some("pass_with_boundary"));
}

#[test]
fn ac_0002_02_init_keeps_an_existing_spec() {
    let empty = Workspace::empty();
    std::fs::create_dir(empty.join("spec")).unwrap();
    let edited = initialized();
    edited.write("spec/field.yaml", "書き換えた\n");
    for w in [empty, edited] {
        let before = contents(&w);
        expect(&command(&w, &["init"]), 2, "", "spec/ はもうあります。上書きしません\n");
        println!("実際: ファイルの数={}", w.files().len());
        assert_eq!(contents(&w), before);
    }
}

#[test]
fn ac_0002_03_all_kinds() {
    let w = initialized();
    let before = w.files();
    let mut want: Vec<String> = vec![];
    let mut make = |args: &[&str], head: &str, tail: &str| {
        let number = created(&command(&w, args), head, tail);
        want.push(format!("{head}{number}{tail}"));
        number
    };
    make(&["new", "story"], "spec/stories/STORY-", ".yaml");
    make(&["new", "feature"], "spec/features/FEAT-", ".yaml");
    make(&["new", "flow"], "spec/flows/FLOW-", ".yaml");
    let observation = format!("OBS-{}", make(&["new", "observation"], "spec/observations/OBS-", ".yaml"));
    make(&["new", "adr"], "spec/decisions/ADR-", ".md");
    make(&["new", "change", "--affects", "main", "--source", &observation], "spec/changes/CHG-", ".yaml");
    make(&["new", "feature"], "spec/features/FEAT-", ".yaml");
    let added: Vec<String> = w.files().into_iter().filter(|f| !before.contains(f)).collect();
    want.sort();
    want.dedup();
    assert_eq!((added.len(), &added), (7, &want));
    assert!(problems(&w).is_empty());
    assert_eq!(checked(w.path()).0, 0);
}

#[test]
fn ac_0002_04_content_is_the_same_as_the_detail() {
    let w = initialized();
    // 詳細のひな型は、番号を 0001 と書いてある
    let same = |text: &str, number: &str, heading: &str| assert_eq!(text.replace(number, "0001"), template(heading), "{heading}");
    for (kind, head) in [("story", "spec/stories/STORY-"), ("feature", "spec/features/FEAT-"), ("flow", "spec/flows/FLOW-"), ("observation", "spec/observations/OBS-")] {
        let number = created(&command(&w, &["new", kind]), head, ".yaml");
        same(&w.read(&format!("{head}{number}.yaml")), &number, &format!("new {kind}"));
    }
    let before = clock::today();
    let number = created(&command(&w, &["new", "adr"]), "spec/decisions/ADR-", ".md");
    let days = [before, clock::today()];
    let adr = w.read(&format!("spec/decisions/ADR-{number}.md")).replace(&number, "0001");
    let day = line(&adr, "- 日付：").unwrap();
    println!("実際: 日付={day}");
    assert!(days.iter().any(|d| d == day));
    let in_detail = template("new adr");
    assert_eq!(adr, in_detail.replace(line(&in_detail, "- 日付：").unwrap(), day));

    let change = ["new", "change", "--affects", "main", "--source", "issue-1"];
    let number = created(&command(&w, &change), "spec/changes/CHG-", ".yaml");
    same(&w.read(&format!("spec/changes/CHG-{number}.yaml")), &number, "new change（--cause と --story を省いたとき）");
    story(SpecProject::new(), "STORY-0001", "").files().0.iter().filter(|(path, _)| path.contains("stories")).for_each(|(path, text)| {
        w.write(path, text);
    });
    let number = created(&command(&w, &[&change[..], &["--cause", "learning", "--story", "STORY-0001"]].concat()), "spec/changes/CHG-", ".yaml");
    let in_detail = template("new change（--cause learning --story STORY-0001）");
    assert_eq!(w.read(&format!("spec/changes/CHG-{number}.yaml")).replace(&number, "0002"), in_detail);
}

#[test]
fn ac_0002_05_flow_uses_the_first_context_and_value_object() {
    let with_model = SpecProject::new()
        .with("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts: [{ name: ordering }, { name: main }]\n")
        .with("spec/contexts/ordering/model.yaml", "format: sdh/model@1\ncontext: ordering\nvalue_objects: [{ name: Price }, { name: Other }]\n")
        .on_disk();
    for (w, value, context) in [(with_model, "Price", "ordering"), (initialized(), "Money", "main")] {
        let text = w.read(&new_file(&w, &["new", "flow"]));
        println!("実際: ひな型={text:?}");
        assert_eq!(line(&text, "carries: ").unwrap().split_whitespace().next(), Some(value));
        assert_eq!(line(&text, "  - context: "), Some(context));
    }
}

#[test]
fn ac_0002_06_unknown_kind() {
    let w = initialized();
    let before = contents(&w);
    expect(&command(&w, &["new", "zzz"]), 2, "", "不明な種類です: zzz（story・feature・flow・change・observation・adr・id）\n");
    let no_kind = super::support::spec_project::raw_command("new", &[]);
    expect(&no_kind, 2, "", "使い方: sdh new story|feature|flow|change|observation|adr|id [オプション]\n");
    assert_eq!(contents(&w), before);
}

#[test]
fn ac_0002_07_number_from_the_time() {
    let w = SpecProject::new().feature("FEAT-0001-COUPON", "").feature("FEAT-0007", "").on_disk();
    let now = || clock::now().to_rfc3339();
    let before = number_at(&now());
    let number = created(&command(&w, &["new", "feature"]), "spec/features/FEAT-", ".yaml");
    // 使えない値を避けると、後の値より 22 まで大きいことがある
    let after = number_at(&(clock::now() + std::time::Duration::from_millis(22)).to_rfc3339());
    println!("実際: {before} <= {number} <= {after}");
    assert!(before <= number && number <= after);
    let text = w.read(&format!("spec/features/FEAT-{number}.yaml"));
    println!("実際: ひな型={text}");
    assert!(text.contains(&format!("  - id: REQ-{number}-01 ")) && text.contains(&real_ids(&format!("  - id: AC@{number}-01 "))));
}

#[test]
fn ac_0002_08_numbers_of_unreadable_files() {
    let model = "format: sdh/model@1\ncontext: main\npolicies:\n  - { id: POL-0X54G1A8-KEEP, name: A, statement: s, rationale: r }\n  - { id: POL-0X54G1A9, name: B, statement: s, rationale: r }\n";
    let w = SpecProject::new()
        .with("spec/features/FEAT-0X54G1A8-X.yaml", "a: [\n")
        .with("spec/decisions/ADR-0X54G1A8-foo.md", "# 見出し\n")
        .with("spec/contexts/main/model.yaml", model)
        .on_disk();
    let of = |kind: &str| id_at(&w, kind, "2026-12-29T09:30:05.000Z").unwrap();
    assert_eq!(["FEAT", "ADR", "POL", "INV"].map(of), ["FEAT-0X54G1A9", "ADR-0X54G1A9", "POL-0X54G1AA", "INV-0X54G1A8"]);
}

#[test]
fn ac_0002_09_order_of_numbers() {
    let times = ["2026-01-01T00:00:00.000Z", "2026-12-29T09:30:05.000Z", "2026-12-29T09:30:05.001Z", "2027-01-20T00:00:00.000Z", "2036-11-20T19:43:03.679Z"];
    let numbers = times.map(number_at);
    println!("実際: {numbers:?}");
    assert_eq!(numbers, ["00000000", "0X54G1A8", "0X54G1A9", "0YWRM000", "9ZZZZZZZ"]);
    assert!(numbers.is_sorted());
}

#[test]
fn ac_0002_10_keyword() {
    let w = initialized();
    let number = created(&command(&w, &["new", "feature", "--key", "SELF-UPDATE"]), "spec/features/FEAT-", "-SELF-UPDATE.yaml");
    let text = w.read(&format!("spec/features/FEAT-{number}-SELF-UPDATE.yaml"));
    println!("実際: ひな型={text}");
    assert_eq!(line(&text, "id: "), Some(format!("FEAT-{number}-SELF-UPDATE").as_str()));
    assert_eq!(line(&text, "  - id: ").unwrap().split_whitespace().next(), Some(format!("REQ-{number}-01").as_str()));
}

#[test]
fn ac_0002_11_invalid_keyword() {
    let w = initialized();
    let before = contents(&w);
    for key in ["abc", "A-1", "A_B", "A-"] {
        let message = format!("--key {key} は使えません（英大文字で始まる語を - でつなぐ。例：DOOD、SELF-UPDATE）\n");
        expect(&command(&w, &["new", "feature", "--key", key]), 2, "", &message);
        expect(&command(&w, &["new", "id", "INV", "--key", key]), 2, "", &message);
    }
    assert_eq!(contents(&w), before);
}

#[test]
fn ac_0002_12_words_are_quoted() {
    let w = initialized();
    let args = ["new", "story", "--as", "司書: \"A\"", "--want", "#1 を\n見る", "--so-that", "  なぜ\\  "];
    new_file(&w, &args);
    assert!(problems(&w).is_empty());
    let story = load(w.path()).unwrap().spec.stories.remove(0).value;
    println!("実際: as={:?} want={:?} so_that={:?}", story.who, story.want, story.so_that);
    assert_eq!((story.who.as_str(), story.want.as_str(), story.so_that.as_str()), ("司書: \"A\"", "#1 を 見る", "なぜ\\"));
}

#[test]
fn ac_0002_13_words_left_out() {
    let w = initialized();
    let text = w.read(&new_file(&w, &["new", "story"]));
    println!("実際: ひな型={text}");
    assert_eq!(line(&text, "as: "), Some("（誰として。人の言葉のまま）"));
    assert_eq!(line(&text, "want: "), Some("（何をしたい。人の言葉のまま）"));
    assert_eq!(line(&text, "so_that: "), Some("（なぜなら。人の言葉のまま）"));
    assert!(problems(&w).is_empty());
    assert_eq!(checked(w.path()).0, 0);
}

#[test]
fn ac_0002_14_change_needs_affects_and_source() {
    let w = initialized();
    for given in [&["--affects", "main"][..], &["--source", "OBS-0001"], &[]] {
        let message = "sdh new change には --affects（影響する要素）と --source（出典）が要ります\n";
        expect(&command(&w, &[&["new", "change"], given].concat()), 2, "", message);
    }
    assert!(!w.files().iter().any(|f| f.starts_with("spec/changes/")));
}

const CHANGE: [&str; 6] = ["new", "change", "--affects", "main", "--source", "issue-1"];

#[test]
fn ac_0002_15_cause() {
    let w = initialized();
    let typo = command(&w, &[&CHANGE[..], &["--cause", "typo"]].concat());
    expect(&typo, 2, "", "--cause typo は使えません（使えるのは environment・learning・correction）\n");
    let text = w.read(&new_file(&w, &[&CHANGE[..], &["--cause", "correction"]].concat()));
    println!("実際: 原因の行={:?}", line(&text, "cause: "));
    assert!(line(&text, "cause: ").unwrap().starts_with("correction "));
    let text = w.read(&new_file(&w, &CHANGE));
    println!("実際: 省いたときのコメント={:?}", line(&text, "# cause:"));
    assert!(line(&text, "# cause:").is_some() && line(&text, "cause:").is_none());
    assert!(problems(&w).is_empty());
    assert_eq!(checked(w.path()).0, 0);
}

#[test]
fn ac_0002_16_story_of_a_change() {
    let w = story(SpecProject::new(), "STORY-0001", "").on_disk();
    let created = new_file(&w, &[&CHANGE[..], &["--story", "STORY-0001"]].concat());
    assert!(w.read(&created).contains("\nstory: STORY-0001\n"));
    let unknown = command(&w, &[&CHANGE[..], &["--story", "STORY-0009"]].concat());
    expect(&unknown, 2, "", "--story STORY-0009 はありません（sdh new story で先に作る）\n");
    let changes: Vec<String> = w.files().into_iter().filter(|f| f.starts_with("spec/changes/")).collect();
    println!("実際: 変更要求のファイル={changes:?}");
    assert_eq!(changes, [created]);
}

#[test]
fn ac_0002_17_sources() {
    let w = initialized();
    let text = w.read(&new_file(&w, &["new", "change", "--source", "#123,OBS-0001,12,GH: 1", "--affects", "main, FEAT-0001"]));
    println!("実際: sources={:?} affects={:?}", line(&text, "sources: "), line(&text, "affects: "));
    assert_eq!(line(&text, "sources: "), Some(r##"["#123", OBS-0001, "12", "GH: 1"]"##));
    assert_eq!(line(&text, "affects: "), Some("[main, FEAT-0001]"));
}

/// ストーリーを足す。rest は、id の次に入れる行。
fn story(p: SpecProject, id: &str, rest: &str) -> SpecProject {
    let text = format!("format: sdh/story@1\nid: {id}\n{rest}as: 司書\nwant: 期限切れを毎朝見たい\nso_that: 督促を漏れなくするため\n");
    p.with(&format!("spec/stories/{id}.yaml"), &text)
}

const LIBRARIAN: &str = "司書として、期限切れを毎朝見たい。なぜなら、督促を漏れなくするため";

#[test]
fn ac_0002_18_list_of_stories() {
    let w = story(story(SpecProject::new(), "STORY-0001", ""), "STORY-0002", "title: 返却\n").on_disk();
    for args in [&["story"][..], &["story", "list"]] {
        let output = command(&w, args);
        assert_eq!((output.code, output.stderr.as_str()), (0, ""));
        let shown: Vec<&str> = output.stdout.lines().collect();
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0], format!("STORY-0001  {LIBRARIAN}"));
        assert!(shown[1].starts_with("STORY-0002  【返却】"));
    }
}

#[test]
fn ac_0002_19_no_story() {
    const NONE: &str = "ストーリーはまだありません（sdh new story で作る）\n";
    let w = initialized();
    expect(&command(&w, &["story"]), 0, NONE, "");
    expect(&command(&w, &["story", "tree"]), 0, NONE, "");
    let with_change = initialized();
    command(&with_change, &CHANGE);
    for w in [SpecProject::new().feature("FEAT-0001", "").on_disk(), with_change] {
        let output = command(&w, &["story", "tree"]);
        assert_eq!(output.code, 0);
        assert_eq!(output.stdout.lines().next(), Some("ストーリーに関連していないもの"));
        expect(&command(&w, &["story"]), 0, NONE, "");
    }
}

#[test]
fn ac_0002_20_usage() {
    let w = story(SpecProject::new(), "STORY-0001", "").on_disk();
    for (args, message) in [
        (&["story", "list", "STORY-0001"][..], "使い方: sdh story [list]"),
        (&["story", "--format", "json"], "--format は text か mermaid です"),
        (&["story", "--depth", "-1"], "--depth は 0 以上です"),
    ] {
        let output = command(&w, args);
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        assert!(output.stderr.starts_with(message));
    }
}

const LENDING_FIELD: &str = "external_contracts:\n  - { name: 貸出の API, kind: api, provider: A, items: [{ name: a, description: d }] }\n";

/// コンテキスト lending に、集約 Loan と流れ FLOW-0001 がある案件。
fn lending() -> SpecProject {
    SpecProject::new()
        .with("spec/field.yaml", &(FIELD.replace("main", "lending") + LENDING_FIELD))
        .with("spec/strategic/context-map.yaml", &CONTEXT_MAP.replace("main", "lending"))
        .with("spec/contexts/lending/model.yaml", "format: sdh/model@1\ncontext: lending\nvalue_objects: [{ name: Money }]\naggregates: [{ name: Loan }]\n")
        .with("spec/flows/FLOW-0001.yaml", "format: sdh/flow@1\nid: FLOW-0001\ntitle: 貸出の流れ\ncarries: Money\nsteps: [{ context: lending }]\n")
}

/// 題と touches を持つ機能仕様。
fn linked_feature(id: &str, story: &str, title: &str, touches: &str) -> String {
    feature(id, &format!("stories: [{story}]\n")).replace("title: t", &format!("title: {title}")).replace("rationale: r", &format!("rationale: r, touches: {touches}"))
}

#[test]
fn ac_0002_21_shape_of_the_tree() {
    let p = story(lending(), "STORY-0001", "questions: [{ stage: feature, q: 問い, a: 答え }]\n")
        .with("spec/features/FEAT-0001.yaml", &linked_feature("FEAT-0001", "STORY-0001", "貸出", "{ context: lending, elements: [Loan], flows: [FLOW-0001], contracts: [貸出の API] }"))
        .with(
            "spec/changes/CHG-0001.yaml",
            "format: sdh/change@1\nid: CHG-0001\ntitle: 延長\nstory: STORY-0001\nsources: [x]\nkind: modify\naffects: [Loan]\nrationale: r\n",
        );
    p.expect(&[]);
    let w = p.on_disk();
    let output = command(&w, &["story", "tree", "STORY-0001"]);
    print!("{}", output.stdout);
    let want = format!(
        "ストーリー STORY-0001  {LIBRARIAN}
├─ 機能 FEAT-0001  貸出
│  └─ 要求 REQ-0001-01  e
│     ├─ 受入基準 AC@0001-01
│     ├─ コンテキスト lending
│     │  └─ 要素 Loan
│     ├─ 流れ FLOW-0001  貸出の流れ
│     └─ 依存する公開契約 貸出の API
├─ 変更要求 CHG-0001  延長
│  └─ 変える要素 Loan
├─ まとめ
│  ├─ コンテキスト：lending
│  └─ 流れ：FLOW-0001
└─ 人に聞いたこと：1 件
"
    );
    expect(&output, 0, &want, "");
}

const LOOSE: &str = "ストーリーに関連していないもの";

#[test]
fn ac_0002_22_features_without_a_story() {
    let w = story(SpecProject::new(), "STORY-0001", "").feature("FEAT-0002", "").on_disk();
    let all = command(&w, &["story", "tree"]).stdout;
    let below: Vec<&str> = all.lines().skip_while(|line| *line != LOOSE).collect();
    assert!(below[1].starts_with("└─ 機能 FEAT-0002"), "{below:?}");
    let one = command(&w, &["story", "tree", "STORY-0001"]).stdout;
    assert!(!one.contains(LOOSE) && !one.contains("FEAT-0002"));
}

#[test]
fn ac_0002_23_story_without_features() {
    let w = story(SpecProject::new(), "STORY-0001", "").on_disk();
    let want = format!("ストーリー STORY-0001  {LIBRARIAN}\n└─ （まだ機能仕様・変更要求と関連していない）\n");
    expect(&command(&w, &["story", "tree", "STORY-0001"]), 0, &want, "");
    expect(&command(&w, &["story", "tree", "STORY-0009"]), 1, "", "ストーリー STORY-0009 はありません\n");
}

#[test]
fn ac_0002_24_long_sentences() {
    let (forty, long) = ("あ".repeat(40), "い".repeat(41));
    let lines = format!("|\n      {}\n      {}  {}　う\n", "う".repeat(10), "う".repeat(10), "う".repeat(16));
    let text = format!(
        "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - {{ id: REQ-0001-01, ears: {forty}, rationale: r }}\n  - {{ id: REQ-0001-02, ears: {long}, rationale: r }}\n  - id: REQ-0001-03\n    rationale: r\n    ears: {lines}acceptance:\n  - {{ id: AC@0001-01, requirement: REQ-0001-01, given: g, when: w, then: t }}\n"
    );
    let p = SpecProject::new().with("spec/features/FEAT-0001.yaml", &text);
    p.expect(&[]);
    let output = command(&p.on_disk(), &["story", "tree"]);
    let shown = |id: &str| output.stdout.lines().find_map(|line| line.split_once(&format!("要求 {id}  "))).unwrap().1.to_string();
    // 3 つ目は、空白を 1 つにまとめ、両端を除くと、ちょうど 40 文字になる
    let third = format!("{0} {0} {1} う", "う".repeat(10), "う".repeat(16));
    assert_eq!(third.chars().count(), 40);
    assert_eq!([shown("REQ-0001-01"), shown("REQ-0001-02"), shown("REQ-0001-03")], [forty, format!("{}…", "い".repeat(40)), third]);
}

#[test]
fn ac_0002_25_depth() {
    let w = story(SpecProject::new(), "STORY-0001", "").feature("FEAT-0001", "stories: [STORY-0001]\n").on_disk();
    let shallow = command(&w, &["story", "tree", "--depth", "1"]).stdout;
    assert!(shallow.contains("機能 FEAT-0001  t（下に 2 件。--depth を増やすと出る）\n"));
    assert!(!shallow.contains("REQ-0001-01"));
    let all = command(&w, &["story", "tree"]).stdout;
    assert!(all.contains("要求 REQ-0001-01") && all.contains(&real_ids("受入基準 AC@0001-01")) && !all.contains("（下に"));
    assert_eq!(command(&w, &["story", "tree", "--depth", "0"]).stdout, all);
}

#[test]
fn ac_0002_26_mermaid() {
    let p = story(story(lending(), "STORY-0001", ""), "STORY-0002", "")
        .with("spec/features/FEAT-0001.yaml", &linked_feature("FEAT-0001", "STORY-0001", "'貸出 \"A\"'", "{ context: lending }"))
        .with("spec/features/FEAT-0002.yaml", &linked_feature("FEAT-0002", "STORY-0002", "返却", "{ context: lending }"));
    p.expect(&[]);
    let chart = command(&p.on_disk(), &["story", "tree", "--format", "mermaid"]).stdout;
    print!("{chart}");
    assert_eq!(chart.lines().next(), Some("flowchart LR"));
    let nodes = |label: &str| -> Vec<&str> {
        chart.lines().filter(|line| line.contains(label) && !line.contains("-->")).map(|line| line.trim().split(['[', '(']).next().unwrap()).collect()
    };
    let context = nodes("\"コンテキスト lending");
    assert_eq!(context.len(), 1);
    for requirement in ["要求 REQ-0001-01", "要求 REQ-0002-01"] {
        let from = nodes(requirement);
        assert_eq!(from.len(), 1);
        assert!(chart.lines().any(|line| line.trim() == format!("{} --> {}", from[0], context[0])), "{requirement} からの線");
    }
    assert!(chart.contains("機能 FEAT-0001  貸出 'A'"));
}

#[test]
fn ac_0002_27_nothing_to_migrate() {
    for w in [SpecProject::new().feature("FEAT-0001", "").on_disk(), Workspace::empty()] {
        let before = contents(&w);
        for args in [&["migrate"][..], &["migrate", "--dry-run"]] {
            expect(&command(&w, args), 0, NO_OLD_FILE, "");
        }
        assert_eq!(contents(&w), before);
    }
}

#[test]
fn ac_0002_28_no_way_to_migrate() {
    let old = feature("FEAT-0030", "").replace("sdh/feature@1\n", "sdh/feature@0  \r\n");
    let new = feature("FEAT-0031", "").replace("sdh/feature@1", "sdh/feature@2");
    let w = SpecProject::new().with("spec/features/FEAT-0030.yaml", &old).with("spec/features/FEAT-0031.yaml", &new).on_disk();
    let before = contents(&w);
    for args in [&["migrate"][..], &["migrate", "--dry-run"]] {
        let output = command(&w, args);
        assert_eq!(output.code, 1);
        let shown = output.stdout + &output.stderr;
        assert_eq!(
            shown,
            "spec/features/FEAT-0030.yaml：形式 sdh/feature@0 を移す手順がありません\nspec/features/FEAT-0031.yaml：形式 sdh/feature@2 は、このバージョンの sdh コマンド（0.9.19）より新しいバージョンです。sdh コマンドを新しくしてください\n"
        );
    }
    assert_eq!(contents(&w), before);
}

#[test]
fn ac_0002_29_requirement_without_a_context() {
    let p = lending().with("spec/features/FEAT-0001.yaml", &linked_feature("FEAT-0001", "", "t", "{ elements: [Money] }"));
    let output = command(&p.on_disk(), &["story", "tree"]);
    let below: Vec<&str> = output.stdout.lines().skip_while(|line| !line.contains("要求 REQ-0001-01")).collect();
    assert_eq!(below[2].trim(), "└─ 要素 Money");
    assert!(!below.iter().any(|line| line.contains("コンテキスト ")));
}

#[test]
fn ac_0002_30_files_that_are_not_migrated() {
    let w = SpecProject::new()
        .with("spec/misc/a.yaml", "format: \"sdh/feature@0\"\n")
        .with("spec/misc/b.yaml", "format: sdh/feature@0 # c\n")
        .with("spec/misc/c.yml", "format: sdh/feature@0\n")
        .with("spec/decisions/ADR-0001.md", "---\nformat: sdh/decision@0\nid: ADR-0001\ntitle: t\n---\n")
        .on_disk();
    let before = contents(&w);
    expect(&command(&w, &["migrate"]), 0, NO_OLD_FILE, "");
    assert_eq!(contents(&w), before);
    // 行の全体が形式のバージョンなら、対象になる
    println!("実際: 対象になる書き方={:?}", migrate("format: sdh/feature@0\n"));
    assert!(!matches!(migrate("format: sdh/feature@0\n"), Migration::Current));
}

#[test]
fn ac_0002_31_several_stories() {
    let w = ["STORY-0001", "STORY-0002", "STORY-0003"].iter().fold(SpecProject::new(), |p, id| story(p, id, "")).on_disk();
    let output = command(&w, &["story", "tree", "STORY-0003", "STORY-0001"]);
    assert_eq!(output.code, 0);
    let tops: Vec<&str> = output.stdout.lines().filter_map(|line| line.strip_prefix("ストーリー ")).map(|line| &line[..10]).collect();
    assert_eq!(tops, ["STORY-0001", "STORY-0003"]);
    let unknown = command(&w, &["story", "tree", "STORY-0001", "STORY-0009", "STORY-0008"]);
    expect(&unknown, 1, "", "ストーリー STORY-0009 はありません\n");
}

/// 出力の先頭の行にある、ストーリーの ID。
fn shown_stories(output: &Output) -> Vec<&str> {
    output.stdout.lines().filter_map(|line| line.strip_prefix("ストーリー ")?.split("  ").next()).collect()
}

#[test]
fn ac_0002_32_story_by_its_number() {
    let w = ["STORY-0001-LIST", "STORY-0002-EXPORT"].iter().fold(SpecProject::new(), |p, id| story(p, id, "")).on_disk();
    let whole = command(&w, &["story", "tree", "STORY-0001-LIST"]);
    assert_eq!(shown_stories(&whole), ["STORY-0001-LIST"]);
    for ids in [&["STORY-0001"][..], &["STORY-0001", "STORY-0001-LIST"]] {
        expect(&command(&w, &[&["story", "tree"], ids].concat()), 0, &whole.stdout, "");
    }
    for unknown in ["STORY-0001-OTHER", "STORY-001"] {
        expect(&command(&w, &["story", "tree", unknown]), 1, "", &format!("ストーリー {unknown} はありません\n"));
    }
}

#[test]
fn ac_0002_33_stories_of_the_same_number() {
    for (ids, want) in [
        (["STORY-0001", "STORY-0001-LIST"], &["STORY-0001"][..]),
        (["STORY-0001-LIST", "STORY-0001-EXPORT"], &["STORY-0001-EXPORT", "STORY-0001-LIST"]),
    ] {
        let p = ids.iter().fold(SpecProject::new(), |p, id| story(p, id, ""));
        let found = p.found();
        assert!(found.iter().any(|problem| problem.starts_with("SPEC-ID ") && problem.contains("STORY-0001")), "番号の重複が誤りになっていない：{found:?}");
        let w = p.on_disk();
        let output = command(&w, &["story", "tree", "STORY-0001"]);
        assert_eq!((output.code, output.stderr.as_str()), (0, ""));
        assert_eq!(shown_stories(&output), want);
    }
}

/// REQ-0002-10-SHORTID：番号の部分で探すのは、番号だけの形の ID のときだけ。番号を書き忘れた ID のストーリーには当たらない。
#[test]
fn story_without_a_number() {
    let w = story(SpecProject::new(), "STORY-LIST", "").on_disk();
    expect(&command(&w, &["story", "tree", "STORY"]), 1, "", "ストーリー STORY はありません\n");
}

/// REQ-0002-08-TREE：同じ ID のストーリーが 2 つのファイルにあれば、それぞれの木を 1 回ずつ、ファイルの順に出す（0.9.19 と同じ）。
#[test]
fn stories_of_the_same_id() {
    let p = story(story(SpecProject::new(), "STORY-0001", "title: 一つ目\n"), "STORY-0002", "");
    let second = "format: sdh/story@1\nid: STORY-0001\ntitle: 二つ目\nas: 司書\nwant: 期限切れを毎朝見たい\nso_that: 督促を漏れなくするため\n";
    let w = p.with("spec/stories/STORY-0001-B.yaml", second).on_disk();
    for args in [&["story", "tree", "STORY-0001"][..], &["story", "tree", "STORY-0001", "STORY-0001"]] {
        let output = command(&w, args);
        assert_eq!((output.code, output.stderr.as_str()), (0, ""));
        let tops: Vec<&str> = output.stdout.lines().filter(|line| line.starts_with("ストーリー ")).collect();
        let mut want = ["一つ目", "二つ目"].map(|title| format!("ストーリー STORY-0001  【{title}】{LIBRARIAN}"));
        // ファイルの名前の順。`-` は `.` より前なので、STORY-0001-B.yaml が先になる
        want.reverse();
        assert_eq!(tops, want);
    }
}

#[test]
fn ac_0002_34_unusable_values() {
    assert_eq!(number_at("2027-02-28T18:06:58.957Z"), "1234ABD0");
    assert_eq!(number_at("2027-02-28T18:06:58.976Z"), "1234ABD0");
    println!("実際: {}", number_at("2027-02-28T18:06:58.957Z"));
}

#[test]
fn ac_0002_35_time_out_of_range() {
    let w = SpecProject::new().feature("FEAT-9ZZZZZZZ", "").on_disk();
    let before = contents(&w);
    let root = w.path().to_str().unwrap();
    for time in ["2025-12-31T23:59:59.999Z", "2036-11-20T19:43:03.680Z", "2036-11-20T19:43:03.679Z"] {
        let message = format!(
            "端末の時刻（{time}）からは、新しい番号を付けられません（使えるのは 2026-01-01T00:00:00.000Z から 2036-11-20T19:43:03.679Z まで。時計が正しければ、sdh を新しくしてください）"
        );
        assert_eq!(id_at(&w, "FEAT", time), Err(message.clone()));
        // FEAT-9ZZZZZZZ と重なるのは、機能仕様だけ
        let commands: &[&[&str]] = if time.ends_with("679Z") { &[&["feature"]] } else { &[&["feature"], &["id", "INV"]] };
        for args in commands {
            let args: Vec<String> = args.iter().chain(&["--root", root]).map(|arg| arg.to_string()).collect();
            let (mut out, mut err) = (vec![], vec![]);
            let code = new_element_at(parse_rfc3339(time).unwrap(), &args, &mut out, &mut err);
            let shown = (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap());
            println!("実際: {args:?}={shown:?}");
            assert_eq!(shown, (2, String::new(), format!("{message}\n")));
        }
    }
    assert_eq!(contents(&w), before);
}

#[test]
fn ac_0002_36_two_branches() {
    let w = initialized();
    w.init_git("dev@example.com").commit_all("始め");
    let make = |branch: &str, key: &str| {
        w.git(&["checkout", "-q", "-b", branch, "main"]);
        let files = ["story", "feature"].map(|kind| new_file(&w, &["new", kind, "--key", key]));
        w.commit_all(branch);
        files
    };
    let first = make("a", "LIST");
    std::thread::sleep(std::time::Duration::from_millis(23));
    let second = make("b", "EXPORT");
    w.git(&["checkout", "-q", "main"]);
    for branch in ["a", "b"] {
        w.git(&["merge", "-q", "--no-edit", branch]);
    }
    let (code, json) = checked(w.path());
    let of_ids = listed(&json, "findings").iter().filter(|f| f.get("law").and_then(|v| v.as_str()) == Some("SPEC-ID")).count();
    println!("実際: 終了コード={code} SPEC-ID={of_ids}");
    assert_eq!((code, of_ids), (0, 0));
    for (folder, at) in [("spec/stories/", 0), ("spec/features/", 1)] {
        let files: Vec<String> = w.files().into_iter().filter(|f| f.starts_with(folder)).collect();
        println!("実際: {files:?}");
        assert_eq!(files, [first[at].clone(), second[at].clone()]);
    }
}

#[test]
fn ac_0002_37_new_id() {
    let w = initialized();
    let before = contents(&w);
    let of = |args: &[&str], head: &str, tail: &str| {
        let output = command(&w, &[&["new", "id"], args].concat());
        assert_eq!((output.code, output.stderr.as_str()), (0, ""));
        let number = output.stdout.strip_prefix(head).and_then(|rest| rest.strip_suffix(tail)).unwrap();
        assert!(is_time_number(number), "{number}");
    };
    of(&["INV", "--key", "KEEP-ORDER"], "INV-", "-KEEP-ORDER\n");
    for kind in ["PRN", "POL", "LAW", "REL", "TR", "E2E", "ENV", "QLT", "OPS"] {
        of(&[kind], &format!("{kind}-"), "\n");
    }
    assert_eq!(contents(&w), before);
}

#[test]
fn ac_0002_38_usage_of_new_id() {
    let w = initialized();
    let before = contents(&w);
    for args in [&[][..], &["FEAT"], &["REQ"], &["inv"], &["INV", "POL"]] {
        let output = command(&w, &[&["new", "id"], args].concat());
        expect(&output, 2, "", "使い方: sdh new id PRN|INV|POL|LAW|REL|TR|E2E|ENV|QLT|OPS [--key <キーワード>]\n");
    }
    assert_eq!(contents(&w), before);
}

#[test]
fn ac_0002_39_story_by_its_time_number() {
    let w = story(story(SpecProject::new(), "STORY-0X54G1A8-LIST", ""), "STORY-0X54G1A9-EXPORT", "").on_disk();
    let want = format!("ストーリー STORY-0X54G1A8-LIST  {LIBRARIAN}\n└─ （まだ機能仕様・変更要求と関連していない）\n");
    expect(&command(&w, &["story", "tree", "STORY-0X54G1A8"]), 0, &want, "");
    expect(&command(&w, &["story", "tree", "STORY-0X54G1A"]), 1, "", "ストーリー STORY-0X54G1A はありません\n");
}
