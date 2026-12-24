//! 審査・承認・警告の受容（04 の「審査と承認」）。
//! 審査（examination）は書いた本人もできる確かめ、承認（approval）は書いた人以外しかできない確かめ。
//! どちらも、工程成果物（工程ごとに一緒に確かめるファイルの集まり）の、各ファイルのブロブ ID を記録する。

mod accept;
mod ci;
mod delegate;
mod diff;
mod human;
mod resolution;
mod review;
mod rounds;
mod tier;
mod undo;

pub use accept::*;
pub use ci::*;
pub use delegate::*;
pub use diff::diff;
pub use human::*;
pub use resolution::*;
pub use review::*;
pub use rounds::*;
pub use tier::*;
pub use undo::*;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sha1_smol::Sha1;

use crate::spec::Spec;
use crate::util::{base, glob, join, q};
use crate::yaml::Out;

pub const KIND_EXAMINATION: &str = "examination";
pub const KIND_APPROVAL: &str = "approval";
pub const FORMAT: &str = "sdh/signoff@1";

pub const VALID: &str = "valid";
pub const STALE: &str = "stale";
pub const MISSING: &str = "missing";

/// 審査・承認の記録（spec/examinations/*.yaml・spec/approvals/*.yaml）。sdh コマンドだけが書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    pub format: String,
    pub kind: String,
    pub bundle: String,
    pub by: String,
    pub at: String,
    pub tool_version: String,
    pub files: Vec<FileBlob>,
    /// 見直し（sdh restart）の後、何回目の確かめか。まとめて確かめた記録（via）は、前の記録の回数のまま。
    /// 0 は、回数を数える前の版の記録（1 回として数える）
    pub round: i64,
    /// 記録したときの、見直しの回数（その工程に及ぶもの）。今の見直しの回数と違えば、回数は 0 に戻っている
    pub epoch: i64,
    /// 後の工程の確かめで、まとめて確かめた記録なら、その工程成果物（例：model）。自分の工程で確かめた記録なら空
    pub via: String,
}

/// ファイルとそのブロブ ID。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileBlob {
    pub path: String,
    pub blob: String,
}

crate::yaml_struct!(FileBlob { path: String = "path", blob: String = "blob" });
crate::yaml_struct!(Record {
    format: String = "format",
    kind: String = "kind",
    bundle: String = "bundle",
    by: String = "by",
    at: String = "at",
    tool_version: String = "tool_version",
    files: Vec<FileBlob> = "files",
    round: i64 = "round",
    epoch: i64 = "epoch",
    via: String = "via",
});

/// 工程成果物の審査・承認の状態。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub bundle: String,
    /// 要る確かめ方
    pub kind: String,
    /// valid / stale / missing
    pub status: String,
    /// stale のときの理由
    pub reason: String,
    pub record: Option<Record>,
    /// 記録の後に変わったファイル
    pub changed: Vec<String>,
}

/// git がファイルの中身から計算する ID と同じ方法で、ブロブ ID を計算する。
/// git の実行ファイルが無くても計算でき、git の中の内容と照らし合わせられる。
pub fn blob_id(b: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("blob {}\0", b.len()).as_bytes());
    h.update(b);
    h.digest().to_string()
}

/// 手元のファイルのブロブ ID。git が改行を直して入れる設定（Windows の core.autocrlf=true など）なら、
/// 手元の CRLF を LF にしてから計算する（git の中と同じ ID になり、どの環境で取り出しても記録が失効しない）。
pub fn file_blob_id(root: &std::path::Path, b: &[u8]) -> String {
    if crate::gitx::autocrlf(root) { blob_id(&crate::gitx::lf(b)) } else { blob_id(b) }
}

/// 記録のファイルの置き場所。ファイル名に : は使えない OS があるので - に置き換える。
pub fn record_path(kind: &str, bundle: &str) -> String {
    let dir = if kind == KIND_EXAMINATION { "spec/examinations" } else { "spec/approvals" };
    format!("{dir}/{}.yaml", bundle.replace(':', "-"))
}

/// 確かめ方の名前（審査・承認）。
pub fn kind_text(k: &str) -> &'static str {
    if k == KIND_EXAMINATION { "審査" } else { "承認" }
}

impl Record {
    /// Go の yaml.Marshal と同じ形で書くための値。
    /// 回数（round・epoch・via）は、数える版の記録にだけ書く（前の版の記録は、同じバイト列で書き戻せる）。
    pub fn to_yaml(&self) -> Out {
        let mut kv = vec![
            ("format".into(), Out::Str(self.format.clone())),
            ("kind".into(), Out::Str(self.kind.clone())),
            ("bundle".into(), Out::Str(self.bundle.clone())),
            ("by".into(), Out::Str(self.by.clone())),
            ("at".into(), Out::Str(self.at.clone())),
            ("tool_version".into(), Out::Str(self.tool_version.clone())),
            ("files".into(), Out::Seq(self.files.iter().map(FileBlob::to_yaml).collect())),
        ];
        if self.round > 0 {
            kv.push(("round".into(), Out::Int(self.round)));
            kv.push(("epoch".into(), Out::Int(self.epoch)));
        }
        if !self.via.is_empty() {
            kv.push(("via".into(), Out::Str(self.via.clone())));
        }
        Out::Map(kv)
    }
}

impl FileBlob {
    pub fn to_yaml(&self) -> Out {
        Out::Map(vec![("path".into(), Out::Str(self.path.clone())), ("blob".into(), Out::Str(self.blob.clone()))])
    }
}

/// 工程の工程成果物の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stage {
    /// field / strategy / model / feature / verify / change
    pub name: &'static str,
    /// その工程成果物に要る確かめ方
    pub kind: &'static str,
    /// 前の工程の工程成果物の種類（"" なら無し）
    pub previous: &'static str,
}

/// 工程と工程成果物の対応（04 の表）。
pub const STAGES: &[Stage] = &[
    Stage { name: "field", kind: KIND_EXAMINATION, previous: "" },
    Stage { name: "strategy", kind: KIND_EXAMINATION, previous: "field" },
    Stage { name: "model", kind: KIND_APPROVAL, previous: "strategy" },
    Stage { name: "feature", kind: KIND_APPROVAL, previous: "model" },
    Stage { name: "verify", kind: KIND_APPROVAL, previous: "feature" },
    Stage { name: "change", kind: KIND_APPROVAL, previous: "" },
];

/// 工程の名前から、工程成果物の種類を引く（Go の Stages[name]）。
pub fn stage(name: &str) -> Option<Stage> {
    STAGES.iter().find(|s| s.name == name).copied()
}

/// 工程成果物の名前（field・feature・change:CHG-0003 など）を、種類と ID に分ける。
/// 機能仕様（feature）と実装と検証（verify）は、機能 1 つずつではなく、機能全部をまとめて 1 つの工程成果物にする（ID は付けない）。
pub fn parse(bundle: &str) -> Result<(Stage, String), String> {
    let (name, id) = bundle.split_once(':').unwrap_or((bundle, ""));
    let Some(st) = stage(name) else {
        return Err(format!("工程成果物 {} はありません（field・strategy・model・feature・verify・change:<ID>）", q(bundle)));
    };
    if name == "change" && id.is_empty() {
        return Err("工程成果物 change には ID が要ります（例：change:CHG-0003）".into());
    }
    if matches!(name, "feature" | "verify") && !id.is_empty() {
        return Err(format!("工程成果物 {name} は、機能全部をまとめて確認します。ID は付けません（{name}）"));
    }
    if name != "change" && !id.is_empty() {
        return Err(format!("工程成果物 {name} に ID は付けません"));
    }
    Ok((st, id.to_string()))
}

/// 前の版の、機能ごとの工程成果物の名前（feature:FEAT-0012・verify:FEAT-0012）を、今の名前（feature・verify）に直す。
/// 前の版で書いた受容の記録（acceptances.yaml の bundle）を、そのまま読むため。
pub fn current_bundle(name: &str) -> &str {
    match name.split_once(':') {
        Some((k @ ("feature" | "verify"), _)) => k,
        _ => name,
    }
}

/// 前の工程の工程成果物の名前を返す（feature の前は model、verify の前は feature）。
pub fn previous_bundle(bundle: &str) -> String {
    let Ok((st, _)) = parse(bundle) else { return String::new() };
    st.previous.to_string()
}

/// 工程成果物に入るファイル（根からの相対パス、並べ替え済み）を返す。
pub fn files(s: &Spec, bundle: &str) -> Result<Vec<String>, String> {
    let (st, id) = parse(bundle)?;
    let root = s.root.as_path();
    let mut set = BTreeSet::new();
    let add = |set: &mut BTreeSet<String>, p: &str| {
        if !p.is_empty() && join(root, p).exists() {
            set.insert(p.to_string());
        }
    };
    let globp = |set: &mut BTreeSet<String>, pattern: &str| {
        for m in glob(root, pattern) {
            add(set, &m);
        }
    };
    let field_files = |set: &mut BTreeSet<String>| add(set, "spec/field.yaml");
    let strategy_files = |set: &mut BTreeSet<String>| {
        globp(set, "spec/strategic/*.yaml");
        globp(set, "spec/flows/*.yaml");
    };
    match st.name {
        "field" => field_files(&mut set),
        "strategy" => strategy_files(&mut set),
        "model" => {
            globp(&mut set, "spec/contexts/*/model.yaml");
            add(&mut set, "spec/laws.yaml");
            add(&mut set, "spec/polestars.yaml");
            field_files(&mut set);
            strategy_files(&mut set);
        }
        "feature" | "verify" => {
            for f in &s.features {
                for p in feature_files(s, &f.value.id) {
                    add(&mut set, &p);
                }
            }
        }
        "change" => {
            let Some(c) = s.changes.iter().rfind(|d| d.value.id == id) else {
                return Err(format!("変更要求 {id} がありません"));
            };
            add(&mut set, &c.path);
            for a in &c.value.affects {
                add(&mut set, &pos_file(s, a));
                add(&mut set, &contract_file(s, a));
            }
        }
        _ => {}
    }
    Ok(set.into_iter().collect())
}

/// 機能仕様 1 つと、それが touches で参照する要素のあるファイル（触れるコンテキストのモデル、流れなど）。
/// 無いファイルも返す（呼ぶ側が、あるものだけを使う）。
pub fn feature_files(s: &Spec, id: &str) -> Vec<String> {
    let mut out = BTreeSet::new();
    let Some(f) = s.features.iter().rfind(|d| d.value.id == id) else { return vec![] };
    out.insert(f.path.clone());
    for r in &f.value.requirements {
        let Some(t) = &r.touches else { continue };
        if !t.context.is_empty() {
            out.insert(format!("spec/contexts/{}/model.yaml", t.context));
        }
        for fl in &t.flows {
            out.insert(pos_file(s, fl));
        }
        for el in &t.elements {
            out.insert(pos_file(s, el));
        }
    }
    out.remove("");
    out.into_iter().collect()
}

/// ID か名前で書かれた要素がある仕様のファイルを返す。
pub fn pos_file(s: &Spec, el: &str) -> String {
    if let Some(p) = s.id_pos.get(el) {
        return p.file.clone();
    }
    for k in ["aggregate", "value_object", "event", "command", "context"] {
        if let Some(p) = s.name_pos.get(&format!("{k}:{el}")) {
            return p.file.clone();
        }
    }
    contract_file(s, el)
}

/// 公開契約（使っている外部のもの・公開しているもの）が、その名前で書かれた仕様のファイルを返す。無ければ空。
pub fn contract_file(s: &Spec, name: &str) -> String {
    ["externalcontract", "publiccontract"].iter().find_map(|k| s.name_pos.get(&format!("{k}:{name}"))).map(|p| p.file.clone()).unwrap_or_default()
}

/// 工程成果物の各ファイルの今のブロブ ID を返す。受容（acceptances.yaml）の、その工程成果物の分も含める。
pub fn snapshot(s: &Spec, bundle: &str) -> Result<Vec<FileBlob>, String> {
    let fs = files(s, bundle)?;
    let mut out = vec![];
    for f in fs {
        let b = std::fs::read(join(&s.root, &f)).map_err(|e| e.to_string())?;
        out.push(FileBlob { path: f, blob: file_blob_id(&s.root, &b) });
    }
    if let Ok(acc) = load_acceptances(&s.root)
        && let Some(fb) = acceptance_blob(&acc, bundle)
    {
        out.push(fb);
    }
    Ok(out)
}

/// 記録を読む。無ければ None。
pub fn load(root: &Path, kind: &str, bundle: &str) -> Result<Option<Record>, String> {
    let rel = record_path(kind, bundle);
    let b = match std::fs::read(join(root, &rel)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let r: Record = crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    Ok(Some(r))
}

/// 記録を書き、置き場所（根からの相対パス）を返す。
pub fn save(root: &Path, r: &Record) -> Result<String, String> {
    let rel = record_path(&r.kind, &r.bundle);
    let abs = join(root, &rel);
    if let Some(d) = abs.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&abs, crate::yaml::emit(&r.to_yaml())).map_err(|e| e.to_string())?;
    Ok(rel)
}

/// 工程成果物の状態を求める。前の工程が有効でなければ、この工程も失効として扱う（04 の「失効」）。
/// 承認の工程は、有効な承認の記録があれば有効。一人で通す条件（04 の「一人で通す」）を満たす工程成果物は、有効な審査の記録でも有効。
pub fn evaluate(s: &Spec, bundle: &str, tool_version: &str) -> State {
    let st = match parse(bundle) {
        Ok((st, _)) => st,
        Err(e) => return State { bundle: bundle.into(), status: MISSING.into(), reason: e, ..Default::default() },
    };
    if st.kind == KIND_EXAMINATION {
        return evaluate_record(s, bundle, KIND_EXAMINATION, tool_version);
    }
    let approval = evaluate_record(s, bundle, KIND_APPROVAL, tool_version);
    if approval.status == VALID {
        return approval;
    }
    let t = tier(s, bundle);
    if !t.policy {
        return approval;
    }
    let exam = evaluate_record(s, bundle, KIND_EXAMINATION, tool_version);
    if t.solo() {
        // 審査でよい。審査の記録が無く、承認の記録だけが失効しているときは、承認の失効を示す
        if exam.status == MISSING && approval.status == STALE {
            return State { kind: KIND_EXAMINATION.into(), ..approval };
        }
        return exam;
    }
    // 承認が要る。審査の記録があっても足りない
    if approval.status == MISSING && exam.record.is_some() {
        return State {
            kind: KIND_APPROVAL.into(),
            status: STALE.into(),
            reason: format!("審査の記録はあるが、承認が要る：{}", t.reasons.join("／")),
            ..exam
        };
    }
    approval
}

/// 1 つの確かめ方（審査か承認）の記録について、状態を求める。
pub fn evaluate_record(s: &Spec, bundle: &str, kind: &str, tool_version: &str) -> State {
    let mut out = State { bundle: bundle.into(), kind: kind.into(), ..Default::default() };
    let rec = match load(&s.root, kind, bundle) {
        Ok(r) => r,
        Err(e) => {
            out.status = STALE.into();
            out.reason = e;
            return out;
        }
    };
    let Some(rec) = rec else {
        out.status = MISSING.into();
        return out;
    };
    out.record = Some(rec.clone());
    if let Some(h) = &s.harness {
        let min = &h.value.min_tool_version;
        if !min.is_empty() && version_less(&rec.tool_version, min) {
            out.status = STALE.into();
            out.reason = format!("min_tool_version {min} より古い sdh コマンド（{}）での記録", rec.tool_version);
            return out;
        }
    }
    let _ = tool_version;
    let cur = match snapshot(s, bundle) {
        Ok(c) => c,
        Err(e) => {
            out.status = STALE.into();
            out.reason = e;
            return out;
        }
    };
    let mut recorded: BTreeMap<&str, &str> = BTreeMap::new();
    for f in &rec.files {
        recorded.insert(&f.path, &f.blob);
    }
    let mut now = BTreeSet::new();
    for f in &cur {
        now.insert(f.path.as_str());
        if recorded.get(f.path.as_str()).copied().unwrap_or("") != f.blob {
            out.changed.push(f.path.clone());
        }
    }
    for p in recorded.keys() {
        if !now.contains(p) {
            out.changed.push(p.to_string());
        }
    }
    out.changed.sort();
    if !out.changed.is_empty() {
        out.status = STALE.into();
        out.reason = format!("記録の後に変わったファイルがある：{}", out.changed.join("・"));
        return out;
    }
    let prev = previous_bundle(bundle);
    if !prev.is_empty() {
        let ps = evaluate(s, &prev, tool_version);
        if ps.status != VALID {
            out.status = STALE.into();
            out.reason = format!("前の工程（{prev}）の{}が有効でない", kind_text(&ps.kind));
            return out;
        }
    }
    out.status = VALID.into();
    out
}

/// Go の fmt.Sscanf("%d") のように、先頭の整数を読む（読めなければ 0）。
fn leading_int(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let st = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == st {
        return 0;
    }
    s[..i].parse().unwrap_or(0)
}

fn version_less(a: &str, b: &str) -> bool {
    let pa: Vec<&str> = a.strip_prefix('v').unwrap_or(a).split('.').collect();
    let pb: Vec<&str> = b.strip_prefix('v').unwrap_or(b).split('.').collect();
    for i in 0..3 {
        let x = pa.get(i).map_or(0, |s| leading_int(s));
        let y = pb.get(i).map_or(0, |s| leading_int(s));
        if x != y {
            return x < y;
        }
    }
    false
}

/// 仕様にある工程成果物をすべて返す（工程の順）。
pub fn all_bundles(s: &Spec) -> Vec<String> {
    let mut out: Vec<String> = vec!["field".into(), "strategy".into(), "model".into()];
    if !s.features.is_empty() {
        out.push("feature".into());
        out.push("verify".into());
    }
    for c in &s.changes {
        out.push(format!("change:{}", c.value.id));
    }
    out
}

/// 記録のファイル名から、工程成果物の名前を戻す（change-CHG-0003 → change:CHG-0003）。
/// 機能ごとに確かめていた前の版の記録（feature-FEAT-0012）は feature:FEAT-0012 に戻る（今の工程成果物の名前としては読めない）。
pub fn stem(file: &str) -> String {
    let b = base(file);
    let b = b.strip_suffix(".yaml").unwrap_or(b);
    if let Some((name, id)) = b.split_once('-')
        && stage(name).is_some()
    {
        return format!("{name}:{id}");
    }
    b.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// git と同じブロブ ID になることを確かめる（git があるときだけ）。
    #[test]
    fn blob_id_matches_git() {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let content = "format: sdh/field@1\n日本語\n";
        let Ok(mut child) = Command::new("git").args(["hash-object", "--stdin"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() else {
            eprintln!("git がありません");
            return;
        };
        child.stdin.take().unwrap().write_all(content.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        if !out.status.success() {
            return;
        }
        assert_eq!(blob_id(content.as_bytes()), String::from_utf8_lossy(&out.stdout).trim());
    }

    #[test]
    fn parse_bundles() {
        assert!(parse("feature").is_ok(), "機能全部の feature を受け付けませんでした");
        assert!(parse("feature:FEAT-0001").is_err(), "機能 1 つの feature を受け付けました");
        assert!(parse("change").is_err(), "ID の無い change を受け付けました");
        assert!(parse("field:X").is_err(), "ID の付いた field を受け付けました");
        assert_eq!(previous_bundle("verify"), "feature");
        assert_eq!(previous_bundle("feature"), "model");
        assert_eq!(record_path(KIND_APPROVAL, "feature"), "spec/approvals/feature.yaml");
        assert_eq!(parse("feature:FEAT-0012").unwrap_err(), "工程成果物 feature は、機能全部をまとめて確認します。ID は付けません（feature）");
        assert_eq!(parse("x").unwrap_err(), "工程成果物 \"x\" はありません（field・strategy・model・feature・verify・change:<ID>）");
        assert_eq!(stem("spec/approvals/feature-FEAT-0012.yaml"), "feature:FEAT-0012");
        assert_eq!(stem("spec/approvals/model.yaml"), "model");
    }

    #[test]
    fn versions() {
        assert!(version_less("0.1.0", "0.2.0"));
        assert!(version_less("v0.1.9", "0.1.10"));
        assert!(!version_less("1.0.0", "1.0"));
        assert!(version_less("", "0.0.1"));
    }

    /// 既存の記録のファイルを読み、同じバイト列で書き戻せる。
    #[test]
    fn record_round_trip() {
        let src = "format: sdh/signoff@1\nkind: approval\nbundle: feature:FEAT-0001\nby: reviewer@example.com\nat: \"2026-11-22T15:51:48Z\"\ntool_version: 0.1.0\nfiles:\n    - path: spec/contexts/ordering/model.yaml\n      blob: 879f44962c314d97fb9f5328499a1ac62feb49bf\n    - path: spec/features/FEAT-0001.yaml\n      blob: d24992d61d0fd478b4c339f9830599e062db95d0\n";
        let r: Record = crate::yaml::from_str(src).unwrap();
        assert_eq!(r.files.len(), 2);
        assert_eq!(crate::yaml::emit(&r.to_yaml()), src);
        let empty = Record { format: FORMAT.into(), ..Default::default() };
        assert_eq!(crate::yaml::emit(&empty.to_yaml()), "format: sdh/signoff@1\nkind: \"\"\nbundle: \"\"\nby: \"\"\nat: \"\"\ntool_version: \"\"\nfiles: []\n");
    }
}
