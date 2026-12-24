//! sdh init・sdh new・sdh why。
//! ひな型は、作った直後に sdh check が通る形にする（02 の「ID の規則」）。書く途中の項目は「（書く）」としておく。

use std::collections::BTreeMap;
use std::path::Path;

use regex::Regex;

use super::flags::Flags;
use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, Io, VERSION, first, report_err, root_of};
use crate::check;
use crate::gojson::Value;
use crate::spec::{self, Spec};
use crate::util::{glob, join};

const INIT_FILES: &[(&str, &str)] = &[
    ("spec/field.yaml", "format: sdh/field@1
contexts: [main]          # 検査するコンテキスト
laws: [builtin/*, project/*]
flows: [FLOW-*]
# code:
#   include: [src/**]
#   readers:
#     - { lang: go, by: telescope }
#   contexts:
#     - { match: \"src/main/domain/**\", context: main, layer: domain }
"),
    ("spec/harness.yaml", "format: sdh/harness@1\nmin_tool_version: 0.1.0\n"),
    ("spec/strategic/context-map.yaml", "format: sdh/context-map@1
contexts:
  - name: main
    title: （コンテキストの名前を書く）
    # status: live            # 本番で起動したら書く（書く途中・承認済みは、sdh コマンドが審査・承認の記録から決める）
"),
];

pub fn cmd_init(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("init");
    fs.string("root", ".", "リポジトリの根");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    if root.join("spec").exists() {
        let _ = writeln!(io.stderr, "spec/ はもうあります。上書きしません");
        return EXIT_USAGE;
    }
    for (name, content) in INIT_FILES {
        if let Err(e) = write_new(&root, name, content) {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
        let _ = writeln!(io.stdout, "作りました：{name}");
    }
    EXIT_OK
}

fn write_new(root: &Path, rel: &str, content: &str) -> Result<(), String> {
    let abs = join(root, rel);
    if abs.exists() {
        return Err(format!("{rel} はもうあります"));
    }
    if let Some(p) = abs.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(&abs, content).map_err(|e| e.to_string())
}

/// YAML の値として書ける形にする。記号を含む語（#123・GH: 12・@me など）は引用符で囲む。
fn yaml_word(x: &str) -> String {
    let plain = x.starts_with(char::is_alphanumeric) && !x.contains([':', '#', '[', ']', '{', '}', '"', '\'', '\\']) && x.parse::<f64>().is_err();
    if plain { x.to_string() } else { format!("\"{}\"", x.replace('\\', "\\\\").replace('"', "\\\"")) }
}

/// ID の種類ごとに、使われていない次の番号を返す。消した ID も再利用しないよう、
/// 今の仕様にある番号の最大の次を使う（廃止は消さずに deprecated にする決まりなので、最大は残っている）。
fn next_id(s: &Spec, prefix: &str) -> String {
    let re = Regex::new(&format!("^{prefix}-([0-9]{{4,}})(?:-{})?$", spec::ID_KEYWORD)).unwrap();
    let mut max: u64 = 0;
    for id in s.id_pos.keys() {
        if let Some(m) = re.captures(id)
            && let Ok(n) = m[1].parse::<u64>()
        {
            max = max.max(n);
        }
    }
    // ファイル名の番号も数える（Markdown の ADR と、YAML として読めない書きかけのファイル）
    let re = Regex::new(&format!("^{prefix}-([0-9]{{4,}})(?:[^0-9]|$)")).unwrap();
    for f in glob(&s.root, &format!("spec/*/{prefix}-*")) {
        if let Some(n) = re.captures(crate::util::base(&f)).and_then(|m| m[1].parse::<u64>().ok()) {
            max = max.max(n);
        }
    }
    format!("{prefix}-{:04}", max + 1)
}

pub fn cmd_new(args: &[String], io: &mut Io) -> i32 {
    let Some(kind) = args.first() else {
        let _ = writeln!(io.stderr, "使い方: sdh new story|feature|flow|change|observation|adr [オプション]");
        return EXIT_USAGE;
    };
    let mut fs = Flags::new(&format!("new {kind}"));
    fs.string("root", ".", "リポジトリの根")
        .string("affects", "", "変更要求が影響する要素（コンマ区切り。change のとき必須）")
        .string("source", "", "変更要求の出典（観測記録の ID か課題の番号。change のとき必須）")
        .string("key", "", "ID の後ろに付けるキーワード（英大文字。例：DOOD。何のための要素かが ID だけで分かるように付ける）")
        .string("cause", "", "変更要求の原因の種類（environment・learning・correction。change のとき。省くと、ひな型にコメントで残す）")
        .string("as", "", "ストーリーの「誰として」（story のとき。人の言葉のまま）")
        .string("want", "", "ストーリーの「何をしたい」（story のとき。人の言葉のまま）")
        .string("so-that", "", "ストーリーの「なぜなら」（story のとき。人の言葉のまま）")
        .string("story", "", "変更要求のもとになったストーリーの ID（change のとき。任意）");
    if !fs.parse(&args[1..], io.stderr) {
        return EXIT_USAGE;
    }
    let key = fs.str("key").to_string();
    if !key.is_empty() && !Regex::new(&format!("^{}$", spec::ID_KEYWORD)).unwrap().is_match(&key) {
        let _ = writeln!(io.stderr, "--key {key} は使えません（英大文字で始まる語を - でつなぐ。例：DOOD、SELF-UPDATE）");
        return EXIT_USAGE;
    }
    let with_key = |id: String| if key.is_empty() { id } else { format!("{id}-{key}") };
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let (rel, content) = match kind.as_str() {
        "story" => {
            let id = with_key(next_id(&s, "STORY"));
            let val = |k: &str, hint: &str| {
                let v = fs.str(k).trim().to_string();
                if v.is_empty() { hint.to_string() } else { yaml_scalar(&v) }
            };
            (
                format!("spec/stories/{id}.yaml"),
                format!(
                    "format: sdh/story@1\nid: {id}\ntitle: （ストーリーを短く言い表す名前）\nas: {}\nwant: {}\nso_that: {}\n# questions:               # 進める中で人に聞いた問いと答え（人が求めているものをはっきりさせる問いだけ）\n#   - {{ stage: feature, q: …, a: … }}\n",
                    val("as", "（誰として。人の言葉のまま）"),
                    val("want", "（何をしたい。人の言葉のまま）"),
                    val("so-that", "（なぜなら。人の言葉のまま）")
                ),
            )
        }
        "feature" => {
            let id = with_key(next_id(&s, "FEAT"));
            let num = spec::id_core(&id).trim_start_matches("FEAT-").to_string();
            (
                format!("spec/features/{id}.yaml"),
                format!(
                    "format: sdh/feature@1
id: {id}
title: （機能の名前を書く）
purpose: （何のための機能か。誰の、どんな困りごとを解くか）
# stories: [STORY-…]         # この機能が応えるストーリー（sdh story tree で関連を見られる）
requirements:
  - id: REQ-{num}-01          # 後ろに、この要求を表すキーワードを付ける（例：REQ-{num}-01-SOCKET）
    ears: （〜とき、システムは〜しなければならない）
    rationale: （なぜ要るかを書く）
    # basis:                   # 理由が法令・契約・規格・内部の規則によるときだけ、出典を書く（任意）
    #   - {{ kind: law, ref: … }}   # kind は law / contract / standard / internal-rule
    # touches:                 # 触れる要素を書くと、曖昧な仕様（SPEC-BLUR）の警告が消える
    #   context: …
    #   elements: […]
    #   flows: […]
    #   contracts: […]         # 依存する公開契約の名前（field.yaml の external_contracts など）
acceptance:
  - id: AC-{num}-01           # 要求と同じキーワードを付ける（例：AC-{num}-01-SOCKET）。テストは、キーワードを除いた番号（AC-{num}-01）で指してよい
    requirement: REQ-{num}-01
    given: （前提を書く）
    when: （操作を書く）
    then: （結果を書く）
"
                ),
            )
        }
        "flow" => {
            let id = with_key(next_id(&s, "FLOW"));
            let ctx = s.context_map.as_ref().and_then(|c| c.value.contexts.first()).map(|c| c.name.clone()).unwrap_or_else(|| "main".into());
            let vo = s.models.iter().find_map(|m| m.value.value_objects.first()).map(|v| v.name.clone()).unwrap_or_else(|| "Money".into());
            (
                format!("spec/flows/{id}.yaml"),
                format!(
                    "format: sdh/flow@1
id: {id}
title: （流れの名前を書く）
carries: {vo}               # 流れが運ぶ値オブジェクト
steps:
  - context: {ctx}
  # - context: …
  #   via: REL-…            # 前のステップから来る関係
# end_to_end:               # 通しの約束（必ず聞く）
#   - id: E2E-…
#     statement: …
#     tolerance: 0
#     rationale: …
"
                ),
            )
        }
        "change" => {
            let (affects, source) = (fs.str("affects"), fs.str("source"));
            if affects.is_empty() || source.is_empty() {
                let _ = writeln!(io.stderr, "sdh new change には --affects（影響する要素）と --source（出典）が要ります");
                return EXIT_USAGE;
            }
            let cause = fs.str("cause");
            if !cause.is_empty() && !spec::CHANGE_CAUSES.contains(&cause.as_str()) {
                let _ = writeln!(io.stderr, "--cause {cause} は使えません（使えるのは {}）", spec::CHANGE_CAUSES.join("・"));
                return EXIT_USAGE;
            }
            // 原因の種類は、出典から決める。決まっていなければ、コメントで残す（承認の要チェック項目 C4 に出る）
            let cause_line = if cause.is_empty() {
                "# cause:                  # 原因の種類。出典から決めて、行頭の # を取って書く：environment / learning / correction".to_string()
            } else {
                format!("cause: {cause:<17} # 原因の種類：environment / learning / correction")
            };
            let story = fs.str("story").to_string();
            if !story.is_empty() && !s.stories.iter().any(|x| x.value.id == story) {
                let _ = writeln!(io.stderr, "--story {story} はありません（sdh new story で先に作る）");
                return EXIT_USAGE;
            }
            let story_line = if story.is_empty() { String::new() } else { format!("story: {story}\n") };
            let id = with_key(next_id(&s, "CHG"));
            let sources = source.split(',').map(|x| yaml_word(x.trim())).collect::<Vec<_>>().join(", ");
            let items: Vec<&str> = affects.split(',').map(str::trim).collect();
            (
                format!("spec/changes/{id}.yaml"),
                format!(
                    "format: sdh/change@1\nid: {id}\ntitle: （変更の名前を書く）\n{story_line}sources: [{sources}]\nkind: modify              # add / modify / shrink / remove\n{cause_line}\naffects: [{}]\n# rollback:               # ロールバックの方法。変えた後に問題が出たとき、どうロールバックするか（一人で通す＝書いた本人の審査で確認するときは必須）\nrationale: （なぜ変えるかを書く）\n",
                    items.join(", ")
                ),
            )
        }
        "observation" => {
            let id = with_key(next_id(&s, "OBS"));
            (
                format!("spec/observations/{id}.yaml"),
                format!("format: sdh/observation@1\nid: {id}\ntitle: （分かったことを書く）\nsource: （出典：障害・問い合わせ・計測と日付）\nrelates_to: []\n# measurements:            # 目標（品質の目標・運用の項目）の値を測ったとき\n#   - {{ target: QLT-…, value: … }}\n"),
            )
        }
        "adr" => {
            let id = with_key(next_id(&s, "ADR"));
            let today = crate::util::local_now().format("%Y-%m-%d");
            // 先頭の YAML は sdh コマンドが読む部分。relates_to に関わる指摘と sdh contract に、選ばなかった案（rejected）を添える
            (
                format!("spec/decisions/{id}.md"),
                format!(
                    "---\nformat: sdh/decision@1\nid: {id}\ntitle: （判断の名前）\nrelates_to: []          # 関わる法則の ID・要素の ID や名前・コンテキストの名前\nrejected: []            # 選ばなかった案：- {{ option: …, reason: … }}\n---\n# {id} （判断の名前）\n\n- 日付：{today}\n\n## 背景\n\n## 選んだもの\n\n## 選ばなかったもの\n\n## 結果\n"
                ),
            )
        }
        other => {
            let _ = writeln!(io.stderr, "不明な種類です: {other}（story・feature・flow・change・observation・adr）");
            return EXIT_USAGE;
        }
    };
    if let Err(e) = write_new(&root, &rel, &content) {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let _ = writeln!(io.stdout, "作りました：{rel}");
    EXIT_OK
}

/// 人の言葉を、YAML の 1 行の値として書く。記号や : で読み違えないよう、いつも二重引用符で囲む。
fn yaml_scalar(v: &str) -> String {
    let v = v.replace(['\n', '\r'], " ");
    format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
}

/// sdh why：指摘の根拠の経路（観測事実 → ソースの位置、仕様の位置）を出す。
pub fn cmd_why(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("why");
    fs.string("root", ".", "リポジトリの根").string("law", "", "法則の ID").string("at", "", "指摘の位置（sdh check の結果の位置）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let (law, at) = (fs.str("law"), fs.str("at"));
    if law.is_empty() {
        let _ = writeln!(io.stderr, "使い方: sdh why --law <法則> [--at <位置>]");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let r = match check::run(&root, VERSION) {
        Ok(r) => r,
        Err(e) => return report_err(io.stderr, &e),
    };
    let facts = check::observe(&root, VERSION).map(|x| x.0).unwrap_or_default();
    let by_id: BTreeMap<&str, usize> = facts.iter().enumerate().map(|(i, f)| (f.id.as_str(), i)).collect();
    let mut n = 0;
    for f in &r.findings {
        if f.law != law || (!at.is_empty() && first(&f.trace) != at) {
            continue;
        }
        n += 1;
        let _ = writeln!(io.stdout, "[{}] {}（{}、主張の強さ：{}）", f.law, f.message, f.gap, f.strength);
        if let Some(c) = &f.counterexample {
            let _ = writeln!(io.stdout, "  反例：{}", go_v(c));
        }
        for d in &f.decisions {
            let _ = writeln!(io.stdout, "  {}", crate::report::decision_text(d));
        }
        for id in &f.facts {
            match by_id.get(id.as_str()) {
                Some(&i) => {
                    let x = &facts[i];
                    let ev = &x.content.evidence;
                    let _ = writeln!(
                        io.stdout,
                        "  観測事実 {id}：{} {} {} {}\n    出どころ：{}（{}、{}）",
                        x.kind,
                        x.subject,
                        x.predicate,
                        go_v(&x.content.value),
                        ev.source,
                        ev.origin,
                        ev.observer
                    );
                }
                None => {
                    let _ = writeln!(io.stdout, "  観測事実 {id}");
                }
            }
        }
        for t in &f.trace {
            let _ = writeln!(io.stdout, "  位置：{t}");
        }
    }
    if n == 0 {
        let _ = writeln!(io.stderr, "その法則と位置の指摘はありません");
        return EXIT_FAIL;
    }
    EXIT_OK
}

/// Go の %v に近い書き方（map は map[キー:値]、配列は [a b]）。
fn go_v(v: &Value) -> String {
    match v {
        Value::Null => "<nil>".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => crate::gojson::format_float(*f),
        Value::Str(s) => s.clone(),
        Value::Arr(a) => format!("[{}]", a.iter().map(go_v).collect::<Vec<_>>().join(" ")),
        Value::Obj(kv) => {
            let mut kv: Vec<_> = kv.iter().collect();
            kv.sort_by(|a, b| a.0.cmp(&b.0));
            format!("map[{}]", kv.iter().map(|(k, x)| format!("{k}:{}", go_v(x))).collect::<Vec<_>>().join(" "))
        }
    }
}
