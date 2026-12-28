//! 仕様のファイル 1 つを読み、形を調べる。誤りがあっても、読めた項目の値は返す（INV-0201-KEEP-READING）。

use super::position::{LAW_SCHEMA, Position, Positions, Problem};
use super::project_files::ProjectFiles;
use super::schema::{Form, FormChecker};
use crate::foundation::domain::yaml_decode::FromNode;
use crate::foundation::domain::yaml_node::{self, Kind, Node};

/// 読み込んだファイル 1 つ。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document<T> {
    /// 案件のルートからの相対パス
    pub path: String,
    /// もとの中身。コメントや、省いた項目と空の項目の区別が要るときに使う
    pub content: Vec<u8>,
    pub value: T,
}

impl<T> Document<T> {
    /// もとの中身を文字列で返す。
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.content).into_owned()
    }

    /// もとの YAML の木。構造体では区別できない、省いた項目と空の項目の違いを調べるときに使う。
    pub fn tree(&self) -> Option<Node> {
        yaml_node::parse(&self.text()).ok().flatten()
    }
}

/// 仕様のファイルを順に読み、形の誤りと、ID・名前の位置を集める。
pub struct DocumentReader<'a> {
    files: &'a dyn ProjectFiles,
    pub problems: Vec<Problem>,
    pub positions: Positions,
}

impl<'a> DocumentReader<'a> {
    pub fn new(files: &'a dyn ProjectFiles) -> DocumentReader<'a> {
        DocumentReader { files, problems: vec![], positions: Positions::default() }
    }

    pub fn add(&mut self, path: &str, line: usize, message: String) {
        self.problems.push(Problem { law: LAW_SCHEMA, at: Position::new(path, line), message, is_missing_value_object: false });
    }

    /// 必ず要るファイルを読む。無ければ誤りにする。
    pub fn required<T: FromNode + Form>(&mut self, path: &str, kind: &str) -> Option<Document<T>> {
        if !self.files.exists(path) {
            self.add(path, 0, format!("{path} がありません"));
            return None;
        }
        self.document(path, kind)
    }

    /// 無くてもよいファイルを読む。
    pub fn optional<T: FromNode + Form>(&mut self, path: &str, kind: &str) -> Option<Document<T>> {
        if self.files.exists(path) { self.document(path, kind) } else { None }
    }

    /// パターンに当てはまるファイルを、パスの順にすべて読む。
    pub fn all<T: FromNode + Form>(&mut self, pattern: &str, kind: &str) -> Vec<Document<T>> {
        self.files.matching(pattern).iter().filter_map(|path| self.document(path, kind)).collect()
    }

    /// 形を後から決めたファイルを読む。format の無いものは、形を決める前に書かれたものなので、読まずに unformatted に入れる。
    pub fn formatted<T: FromNode + Form>(&mut self, path: &str, kind: &str, unformatted: &mut Vec<String>) -> Option<Document<T>> {
        if !self.files.exists(path) {
            return None;
        }
        let top = self.files.read(path).ok().and_then(|b| yaml_node::parse(&String::from_utf8_lossy(&b)).ok().flatten());
        if top.is_some_and(|top| top.kind == Kind::Map && top.get("format").is_some()) {
            return self.document(path, kind);
        }
        unformatted.push(path.to_string());
        None
    }

    fn document<T: FromNode + Form>(&mut self, path: &str, kind: &str) -> Option<Document<T>> {
        let content = match self.files.read(path) {
            Ok(content) => content,
            Err(e) => {
                self.add(path, 0, format!("読めません：{e}"));
                return None;
            }
        };
        match yaml_node::parse(&String::from_utf8_lossy(&content)) {
            Ok(Some(top)) => Some(self.checked(path, kind, &top, content)),
            Ok(None) => {
                self.add(path, 0, "中身が空です".into());
                None
            }
            Err(e) => {
                self.add(path, 0, format!("YAML として読めません：{e}"));
                None
            }
        }
    }

    /// Markdown の先頭の YAML（`---` で囲んだ部分）を読む。先頭に YAML の無いファイルは、対象外として飛ばす。
    /// 値の content は、ファイル全体。
    pub fn front_matter<T: FromNode + Form>(&mut self, path: &str, kind: &str) -> Option<Document<T>> {
        let content = self.files.read(path).ok()?;
        let front = yaml_node::front_matter(&String::from_utf8_lossy(&content))?;
        // 1 行目の --- の分だけ空行を前に置き、YAML の行番号をファイルの行番号に揃える
        match yaml_node::parse(&format!("\n{front}")) {
            Ok(Some(top)) => Some(self.checked(path, kind, &top, content)),
            Ok(None) => {
                self.add(path, 1, "先頭の YAML（--- で囲んだ部分）が空です".into());
                None
            }
            Err(e) => {
                self.add(path, 1, format!("先頭の YAML を読めません：{e}"));
                None
            }
        }
    }

    /// 形を調べてから、値を読み込む。
    fn checked<T: FromNode + Form>(&mut self, path: &str, kind: &str, top: &Node, content: Vec<u8>) -> Document<T> {
        let mut checker = FormChecker::new(path, &mut self.problems, &mut self.positions);
        T::check(top, "", &mut checker);
        checker.check_format(top, kind);
        let mut errors = vec![];
        let value = T::from_node(top, &mut errors);
        for e in errors {
            self.add(path, e.line, format!("値の型が違います：{}", e.message));
        }
        Document { path: path.to_string(), content, value }
    }
}
