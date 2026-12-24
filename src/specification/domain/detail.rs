//! 詳細（AI の領域。spec/detail/*.md）の先頭の YAML。どの要素から導いたかと、そのときのファイルのハッシュ値を書く。

use super::content_digest::ContentDigest;
use super::project_files::ProjectFiles;
use super::record_place::DETAIL_DIR;
use super::spec::Spec;
use crate::foundation::domain::digest::lf;
use crate::foundation::domain::yaml_decode::{self, FromNode, TypeError};
use crate::foundation::domain::yaml_node::{self, Kind, Node};

/// 今の sdh が読める、詳細の形式。
const DETAIL_FORMAT: &str = "sdh/detail@1";
/// 型の誤りの文に出す、もとの要素 1 つの型の名前。0.9.19 と同じ文にするため、この形にしている。
const SOURCE_TYPE: &str = r#"struct { ID string "yaml:\"id\""; Blob string "yaml:\"blob\"" }"#;
/// 型の誤りの文に出す、先頭の YAML の型の名前。
const FRONT_TYPE: &str = "law.detailFront";

/// 詳細 1 つを読んだ結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detail {
    pub path: String,
    /// 導いた元の要素。先頭の YAML を読めなければ、その理由
    pub sources: Result<Vec<DetailSource>, String>,
}

/// 詳細を導いた元の要素。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailSource {
    /// 要素の ID か名前
    pub element: String,
    /// 詳細に書いてあるハッシュ値
    pub written: ContentDigest,
    /// 要素のある仕様のファイル。要素が仕様に無ければ None
    pub file: Option<String>,
    /// そのファイルの今のハッシュ値：改行を直した値（git の設定に従う）と、直さない値。読めなければ空
    pub current: Vec<ContentDigest>,
}

impl DetailSource {
    /// 書いてある値が、今のファイルの値のどちらかと合うか。
    pub fn is_current(&self) -> bool {
        self.current.contains(&self.written)
    }
}

#[derive(Debug, Default)]
struct Front {
    format: String,
    derives_from: Vec<Source>,
}

#[derive(Debug, Default)]
struct Source {
    id: String,
    blob: String,
}

/// 値が無ければ既定値、組でなければ誤りにする。
fn not_a_map(n: &Node, shown: &str, errs: &mut Vec<TypeError>) -> bool {
    if n.kind != Kind::Map && !n.is_null() {
        errs.push(TypeError::new(n, shown));
    }
    n.kind != Kind::Map
}

impl FromNode for Source {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        if not_a_map(n, SOURCE_TYPE, errs) {
            return Source::default();
        }
        Source { id: yaml_decode::field(n, "id", errs), blob: yaml_decode::field(n, "blob", errs) }
    }
}

impl FromNode for Front {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        let mut front = Front::default();
        if not_a_map(n, FRONT_TYPE, errs) {
            return front;
        }
        // 誤りは、書いた項目の順に並べる
        for (key, value) in n.pairs() {
            match key.value.as_str() {
                "format" => front.format = String::from_node(value, errs),
                "derives_from" if value.kind == Kind::Seq || value.is_null() => front.derives_from = Vec::from_node(value, errs),
                "derives_from" => {
                    errs.push(TypeError::new(value, &format!("[]{SOURCE_TYPE}")));
                    front.derives_from.clear();
                }
                _ => {}
            }
        }
        front
    }
}

fn parse_front(src: &str) -> Result<Front, String> {
    let Some(top) = yaml_node::parse(src).map_err(|e| format!("yaml: {e}"))? else { return Ok(Front::default()) };
    let mut errs = vec![];
    let front = Front::from_node(&top, &mut errs);
    if errs.is_empty() {
        return Ok(front);
    }
    let messages: Vec<String> = errs.into_iter().map(|e| e.message).collect();
    Err(format!("yaml: unmarshal errors:\n  {}", messages.join("\n  ")))
}

/// 先頭の YAML から、導いた元の要素を読む。読めなければ理由を返す。
fn read_sources(content: &[u8]) -> Result<Vec<Source>, String> {
    let text = String::from_utf8_lossy(&lf(content)).into_owned();
    let rest = text.strip_prefix("---\n").ok_or("先頭に --- で囲んだ YAML（derives_from）が無い")?;
    let end = rest.find("\n---").ok_or("先頭の YAML が --- で閉じていない")?;
    let front = parse_front(&rest[..end]).map_err(|e| format!("先頭の YAML を読めない：{e}"))?;
    if front.format != DETAIL_FORMAT {
        return Err(format!("format は {DETAIL_FORMAT} でなければならない"));
    }
    if front.derives_from.is_empty() {
        return Err("derives_from が無い（どの決定から導いたかが分からない詳細は置かない）".into());
    }
    Ok(front.derives_from)
}

/// すべての詳細を読む（パスの順）。converts_newlines は、git が改行を直して入れる設定か。
pub fn read_details(spec: &Spec, files: &dyn ProjectFiles, converts_newlines: bool) -> Vec<Detail> {
    let resolve = |source: Source| {
        let file = spec.positions.of_element(&source.id).map(|at| at.file.clone());
        let content = file.as_ref().and_then(|file| files.read(file).ok());
        let current = content.map(|c| vec![ContentDigest::of(&c, converts_newlines), ContentDigest::of(&c, false)]).unwrap_or_default();
        DetailSource { element: source.id, written: ContentDigest::written(&source.blob), file, current }
    };
    let read = |path: String| {
        let content = files.read(&path).map_err(|_| "読めない".to_string());
        let sources = content.and_then(|c| read_sources(&c)).map(|list| list.into_iter().map(resolve).collect());
        Detail { path, sources }
    };
    files.matching(&format!("{DETAIL_DIR}/*.md")).into_iter().map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reason(content: &str) -> String {
        read_sources(content.as_bytes()).unwrap_err()
    }

    #[test]
    fn reasons_why_the_front_cannot_be_read() {
        assert_eq!(reason("# 見出し\n"), "先頭に --- で囲んだ YAML（derives_from）が無い");
        assert_eq!(reason("---\nformat: x\n"), "先頭の YAML が --- で閉じていない");
        assert_eq!(reason("---\nformat: x\n---\n"), "format は sdh/detail@1 でなければならない");
        assert!(reason("---\r\nformat: sdh/detail@1\r\n---\r\n").starts_with("derives_from が無い"));
        assert_eq!(
            reason("---\nderives_from: 3\nformat: [a]\n---\n"),
            format!("先頭の YAML を読めない：yaml: unmarshal errors:\n  line 1: cannot unmarshal !!int `3` into []{SOURCE_TYPE}\n  line 2: cannot unmarshal !!seq into string")
        );
    }

    #[test]
    fn source_digests_accept_either_newline_form() {
        use crate::specification::domain::project_files::FilesInMemory;
        let law = "format: sdh/laws@1\r\nlaws:\r\n  - id: LAW-0001\r\n";
        let blob = ContentDigest::of(law.replace("\r\n", "\n").as_bytes(), false);
        let detail = format!("---\nformat: sdh/detail@1\nderives_from:\n  - {{ id: LAW-0001, blob: {blob} }}\n  - {{ id: 無い, blob: x }}\n---\n");
        let files = FilesInMemory::new([("spec/laws.yaml", law), ("spec/detail/a.md", detail.as_str())]);
        let (spec, _) = Spec::read(&files);
        let current = |converts| {
            let details = read_details(&spec, &files, converts);
            let sources = details[0].sources.clone().unwrap();
            assert_eq!((sources[0].file.as_deref(), sources[1].file.as_deref()), (Some("spec/laws.yaml"), None));
            sources[0].is_current()
        };
        assert!(current(true));
        assert!(!current(false));
    }
}
