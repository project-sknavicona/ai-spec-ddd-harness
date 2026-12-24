//! spec/ を読み込む。形の問題は Problem として返し、読めないファイルがあっても続ける。

use std::collections::BTreeMap;
use std::path::Path;

use super::schema::{Schema, Walker};
use super::types::*;
use super::{Doc, Pos, Problem, Spec};
use crate::util::{glob, join, match_glob, sha256_hex, walk_files};
use crate::yaml::{self, FromNode};

#[derive(Default)]
pub struct Loader {
    pub(super) problems: Vec<Problem>,
    pub(super) id_pos: BTreeMap<String, Pos>,
    pub(super) id_all: BTreeMap<String, Vec<Pos>>,
    pub(super) name_pos: BTreeMap<String, Pos>,
}

impl Loader {
    pub fn add(&mut self, law: &str, file: &str, line: usize, message: String) {
        self.problems.push(Problem { law: law.into(), file: file.into(), line, message });
    }
}

/// spec/ が無いなど、検査そのものができないとき。
#[derive(Debug)]
pub struct NoSpec;

impl std::fmt::Display for NoSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("spec/ がありません")
    }
}
impl std::error::Error for NoSpec {}

/// root/spec を読み込む。
pub fn load(root: &Path) -> Result<(Spec, Vec<Problem>), NoSpec> {
    if !root.join("spec").is_dir() {
        return Err(NoSpec);
    }
    let mut l = Loader::default();
    let harness = load_one::<Harness>(&mut l, root, "spec/harness.yaml", "harness", true);
    let field = load_one::<Field>(&mut l, root, "spec/field.yaml", "field", true);
    let context_map = load_one::<ContextMap>(&mut l, root, "spec/strategic/context-map.yaml", "context-map", true);
    let glossary = load_one::<Glossary>(&mut l, root, "spec/strategic/glossary.yaml", "glossary", false);
    let laws = load_one::<Laws>(&mut l, root, "spec/laws.yaml", "laws", false);
    let polestars = load_one::<Polestars>(&mut l, root, "spec/polestars.yaml", "polestars", false);
    let models = load_many::<Model>(&mut l, root, "spec/contexts/*/model.yaml", "model");
    let flows = load_many::<Flow>(&mut l, root, "spec/flows/FLOW-*.yaml", "flow");
    let features = load_many::<Feature>(&mut l, root, "spec/features/FEAT-*.yaml", "feature");
    let changes = load_many::<Change>(&mut l, root, "spec/changes/CHG-*.yaml", "change");
    let observations = load_many::<Observation>(&mut l, root, "spec/observations/OBS-*.yaml", "observation");
    let stories = load_many::<Story>(&mut l, root, "spec/stories/STORY-*.yaml", "story");
    let decisions: Vec<Doc<Decision>> = glob(root, "spec/decisions/ADR-*.md").into_iter().filter_map(|rel| load_decision(&mut l, root, &rel)).collect();

    let mut unchecked = vec![];
    let quality = load_formed::<Quality>(&mut l, root, "spec/strategic/quality.yaml", "quality", &mut unchecked);
    let operations = load_formed::<Operations>(&mut l, root, "spec/operations.yaml", "operations", &mut unchecked);
    check_unknown_files(&mut l, root);
    let (snapshots, published) = snapshots(root, context_map.as_ref());

    let s = Spec {
        root: root.to_path_buf(),
        harness,
        field,
        context_map,
        glossary,
        quality,
        operations,
        models,
        flows,
        features,
        laws,
        polestars,
        changes,
        observations,
        stories,
        decisions,
        snapshots,
        published,
        refresh_workflow: crate::forge::refresh_workflow(root),
        unchecked,
        id_pos: l.id_pos,
        id_all: l.id_all,
        name_pos: l.name_pos,
    };
    Ok((s, l.problems))
}

/// 外部のシステムの約束の写しを読み、ハッシュ値を求める。写しが ほかの案件の model.yaml なら、公開するイベントも読む。
#[allow(clippy::type_complexity)]
fn snapshots(root: &Path, cm: Option<&Doc<ContextMap>>) -> (BTreeMap<String, Option<String>>, BTreeMap<String, Vec<crate::published::Event>>) {
    let mut out = BTreeMap::new();
    let mut published = BTreeMap::new();
    let Some(cm) = cm else { return (out, published) };
    for e in cm.value.contexts.iter().filter_map(|c| c.external.as_ref()) {
        if !super::external_snapshot_path_ok(&e.snapshot) {
            continue;
        }
        let bytes = std::fs::read(join(root, &e.snapshot)).ok();
        // 写しが ほかの案件の model.yaml なら、ハッシュ値は公開するイベントの部分だけから求める
        let digest = match bytes.as_deref().and_then(crate::published::parse_model) {
            Some(evs) => {
                let d = crate::published::digest(&evs);
                published.insert(e.snapshot.clone(), evs);
                Some(d)
            }
            None => bytes.map(|b| format!("sha256:{}", sha256_hex(&b))),
        };
        out.insert(e.snapshot.clone(), digest);
    }
    (out, published)
}

fn load_one<T: FromNode + Schema>(l: &mut Loader, root: &Path, rel: &str, kind: &str, required: bool) -> Option<Doc<T>> {
    if !join(root, rel).exists() {
        if required {
            l.add("SPEC-SCHEMA", rel, 0, format!("{rel} がありません"));
        }
        return None;
    }
    load_file(l, root, rel, kind)
}

/// 形を後から決めたファイル（quality.yaml・operations.yaml）を読む。
/// format の無いファイルは、形を決める前に書かれたものとみなし、読まずに unchecked に入れる（エラーにしない）。
fn load_formed<T: FromNode + Schema>(l: &mut Loader, root: &Path, rel: &str, kind: &str, unchecked: &mut Vec<String>) -> Option<Doc<T>> {
    if !join(root, rel).exists() {
        return None;
    }
    let has_format = std::fs::read(join(root, rel))
        .ok()
        .and_then(|b| yaml::parse(&String::from_utf8_lossy(&b)).ok().flatten())
        .is_some_and(|top| top.kind == yaml::Kind::Map && top.get("format").is_some());
    if !has_format {
        unchecked.push(rel.to_string());
        return None;
    }
    load_file(l, root, rel, kind)
}

fn load_many<T: FromNode + Schema>(l: &mut Loader, root: &Path, pattern: &str, kind: &str) -> Vec<Doc<T>> {
    glob(root, pattern).into_iter().filter_map(|rel| load_file(l, root, &rel, kind)).collect()
}

/// ADR（Markdown）の先頭の YAML を読む。1 行目が --- で、次の --- の行までが YAML。
/// 先頭に YAML の無い ADR は、人が読むだけの記録として、読まずに飛ばす（エラーにしない）。
fn load_decision(l: &mut Loader, root: &Path, rel: &str) -> Option<Doc<Decision>> {
    let bytes = std::fs::read(join(root, rel)).ok()?;
    let src = String::from_utf8_lossy(&bytes).into_owned();
    let front = front_matter(&src)?;
    // 1 行目の --- の分だけ空行を前に置き、YAML の行番号をファイルの行番号に揃える
    let text = format!("\n{front}");
    let top = match yaml::parse(&text) {
        Ok(Some(n)) => n,
        Ok(None) => {
            l.add("SPEC-SCHEMA", rel, 1, "先頭の YAML（--- で囲んだ部分）が空です".into());
            return None;
        }
        Err(e) => {
            l.add("SPEC-SCHEMA", rel, 1, format!("先頭の YAML を読めません：{e}"));
            return None;
        }
    };
    {
        let mut w = Walker { l, file: rel.to_string() };
        Decision::walk(&top, "", &mut w);
        w.check_format(&top, "decision");
    }
    let mut errs = vec![];
    let value = Decision::from_node(&top, &mut errs);
    for e in errs {
        l.add("SPEC-SCHEMA", rel, e.line, format!("値の型が違います：{}", e.message));
    }
    Some(Doc { path: rel.to_string(), bytes, value })
}

/// Markdown の先頭の --- と --- の間を返す。無ければ None。
pub fn front_matter(src: &str) -> Option<String> {
    let mut lines = src.strip_prefix('\u{feff}').unwrap_or(src).split('\n');
    if lines.next()?.trim_end_matches('\r') != "---" {
        return None;
    }
    let mut out = vec![];
    for line in lines {
        if line.trim_end_matches('\r') == "---" {
            return Some(out.join("\n"));
        }
        out.push(line.trim_end_matches('\r'));
    }
    None
}

fn load_file<T: FromNode + Schema>(l: &mut Loader, root: &Path, rel: &str, kind: &str) -> Option<Doc<T>> {
    let bytes = match std::fs::read(join(root, rel)) {
        Ok(b) => b,
        Err(e) => {
            l.add("SPEC-SCHEMA", rel, 0, format!("読めません：{e}"));
            return None;
        }
    };
    let src = String::from_utf8_lossy(&bytes).into_owned();
    let top = match yaml::parse(&src) {
        Ok(Some(n)) => n,
        Ok(None) => {
            l.add("SPEC-SCHEMA", rel, 0, "中身が空です".into());
            return None;
        }
        Err(e) => {
            l.add("SPEC-SCHEMA", rel, 0, format!("YAML として読めません：{e}"));
            return None;
        }
    };
    {
        let mut w = Walker { l, file: rel.to_string() };
        T::walk(&top, "", &mut w);
        w.check_format(&top, kind);
    }
    let mut errs = vec![];
    let value = T::from_node(&top, &mut errs);
    for e in errs {
        l.add("SPEC-SCHEMA", rel, e.line, format!("値の型が違います：{}", e.message));
    }
    Some(Doc { path: rel.to_string(), bytes, value })
}

/// spec/ の中の、形を知らない YAML を SPEC-SCHEMA にする。決まった置き場所以外に YAML を置くと、検査されないまま残るため。
fn check_unknown_files(l: &mut Loader, root: &Path) {
    const KNOWN: &[&str] = &[
        "spec/harness.yaml",
        "spec/field.yaml",
        "spec/strategic/context-map.yaml",
        "spec/strategic/glossary.yaml",
        "spec/strategic/quality.yaml",
        "spec/contexts/*/model.yaml",
        "spec/flows/FLOW-*.yaml",
        "spec/features/FEAT-*.yaml",
        "spec/laws.yaml",
        "spec/polestars.yaml",
        "spec/operations.yaml",
        "spec/observations/OBS-*.yaml",
        "spec/changes/CHG-*.yaml",
        "spec/acceptances.yaml",
        "spec/restarts.yaml",
        "spec/examinations/*.yaml",
        "spec/approvals/*.yaml",
        "spec/reviews/*.yaml",
        "spec/resolutions/*.yaml",
        "spec/stories/STORY-*.yaml",
        "spec/delegations.yaml",
        "spec/panels/*.yaml",
    ];
    let mut files = vec![];
    walk_files(&root.join("spec"), &|_| false, &mut files);
    let mut unknown: Vec<String> = files
        .into_iter()
        .map(|f| format!("spec/{f}"))
        .filter(|f| f.ends_with(".yaml") || f.ends_with(".yml"))
        // 外部のシステムの約束の写し（相手の仕様書。形は相手が決める）
        .filter(|f| !f.starts_with(super::EXTERNAL_DIR))
        .filter(|f| !KNOWN.iter().any(|k| match_glob(k, f)))
        .collect();
    unknown.sort();
    for u in unknown {
        l.add("SPEC-SCHEMA", &u, 0, "決まった置き場所でない YAML です。検査されません（置き場所は 02 の「ファイルの置き方」）".into());
    }
}
