//! NetCOBOL のコード解析。モジュールはプログラムのファイル。
//! PROGRAM-ID・CALL・COPY（登録集）と、埋め込み SQL の表の名前と操作を読む。

use std::collections::BTreeMap;

use super::cobol_text::{CobolWord, lines, replace_all, replacements, upper, words};
use super::collector::{FactCollector, SourceFile};
use super::{CodeReading, ReadingInput, join_path, processes};
use crate::foundation::domain::json::JsonValue;
use crate::json_map;
use crate::observation::domain::fact::FactKind;
use crate::observation::domain::source_digest::SourceDigest;

/// 登録集の中の COPY をたどる深さの上限。
const MAX_COPY_DEPTH: usize = 10;
/// 登録集の名前に補う拡張子。
const COPYBOOK_EXTENSIONS: [&str; 7] = ["", ".cpy", ".CPY", ".cbl", ".CBL", ".cob", ".COB"];

struct Program {
    file: SourceFile,
    words: Vec<CobolWord>,
    /// PROGRAM-ID の名前
    names: Vec<CobolWord>,
}

/// 検査範囲の NetCOBOL のファイルを読む。
pub fn read(input: &ReadingInput) -> CodeReading {
    let mut cobol = CobolReading { input: *input, out: FactCollector::new(input, "netcobol"), files_by_name: BTreeMap::new() };
    let mut programs = vec![];
    for path in cobol.out.paths_with(&[".cbl", ".cob", ".cobol"]) {
        let Some((file, bytes)) = cobol.out.read_bytes(path) else { continue };
        let Some(words) = cobol.words(path, &bytes, |text| text) else { continue };
        let names = program_names(&words);
        cobol.files_by_name.extend(names.iter().map(|n| (upper(&n.text), path.to_string())));
        programs.push(Program { file, words, names });
    }
    for program in &programs {
        cobol.program(program);
    }
    cobol.out.finish("netcobol")
}

fn program_names(words: &[CobolWord]) -> Vec<CobolWord> {
    words.windows(3).filter(|w| w[0].is("PROGRAM-ID") && w[1].text == ".").map(|w| w[2].clone()).collect()
}

struct CobolReading<'a> {
    input: ReadingInput<'a>,
    out: FactCollector<'a>,
    /// PROGRAM-ID（大文字）→ ファイル
    files_by_name: BTreeMap<String, String>,
}

impl CobolReading<'_> {
    /// ソースを語に分ける。文字コードを読めなければ、未観測にして None。
    fn words(&mut self, path: &str, bytes: &[u8], edit: impl Fn(String) -> String) -> Option<Vec<CobolWord>> {
        let reader = self.input.reader;
        match lines(bytes, &reader.encoding, reader.format == "free") {
            Ok(mut lines) => {
                for line in &mut lines {
                    line.text = edit(std::mem::take(&mut line.text));
                }
                Some(words(&lines))
            }
            Err(reason) => {
                self.out.undecodable(path, &reason);
                None
            }
        }
    }

    fn program(&mut self, program: &Program) {
        let path = &program.file.path;
        let Some(place) = self.input.scope.place_of(path) else { return self.out.count_unmapped(path) };
        let name = program.names.first().map_or("", |n| &n.text);
        if !self.out.module(path, &place, name, &program.file) {
            return;
        }
        for name in &program.names {
            self.out.program_declared(path, &place, &program.file, &name.text, name.line);
        }
        self.statements(&program.words, path, &program.file, 0);
    }

    /// CALL・COPY・EXEC SQL を読む。source は語の出どころで、module のプログラムか、その登録集。
    fn statements(&mut self, words: &[CobolWord], module: &str, source: &SourceFile, depth: usize) {
        let mut i = 0;
        while i + 1 < words.len() {
            let (word, next) = (&words[i], &words[i + 1]);
            if word.is("CALL") {
                self.call(word, next, module, source);
            } else if word.is("COPY") {
                let end = position(words, i + 1, |w| w.text == ".");
                if end > i + 1 {
                    self.copy(&words[i + 1..end], word.line, module, source, depth);
                }
                i = end;
            } else if word.is("EXEC") && next.is("SQL") {
                let end = position(words, i + 2, |w| w.is("END-EXEC"));
                self.sql(&words[i + 2..end], word.line, module, source);
                i = end;
            }
            i += 1;
        }
    }

    fn call(&mut self, word: &CobolWord, target: &CobolWord, module: &str, source: &SourceFile) {
        if !target.is_literal {
            let what = format!("{}:{} の CALL {}", source.path, word.line, target.text);
            self.out.unobserved(what, "呼び出す先を変数で渡していて、ソースから決まらない");
        } else if let Some(file) = self.files_by_name.get(&upper(&target.text)) {
            let extra = vec![("via", JsonValue::str("call")), ("program", JsonValue::str(&target.text))];
            self.out.depends_on(module, file, source, word.line, extra);
        } else {
            let start = processes::cobol(&target.text, word.line);
            self.out.runs_processes(module, source, start.into_iter().collect());
        }
    }

    /// 登録集を探して依存にし、置き換えを当てた中身を、続けて読む。
    fn copy(&mut self, arguments: &[CobolWord], line: usize, module: &str, source: &SourceFile, depth: usize) {
        let name = &arguments[0].text;
        let what = format!("{}:{line} の COPY {name}", source.path);
        if depth > MAX_COPY_DEPTH {
            return self.out.unobserved(what, "COPY の入れ子が深すぎる");
        }
        let Some((path, bytes)) = self.copybook(name) else {
            return self.out.unobserved(what, "登録集が copybook_paths に見つからない");
        };
        self.out.depends_on(module, &path, source, line, vec![("via", JsonValue::str("copy"))]);
        let replacements = replacements(arguments);
        if let Some(words) = self.words(&path, &bytes, |text| replace_all(&text, &replacements)) {
            let copybook = SourceFile { digest: SourceDigest::of(&bytes), path };
            self.statements(&words, module, &copybook, depth + 1);
        }
    }

    fn copybook(&self, name: &str) -> Option<(String, Vec<u8>)> {
        let folders = self.input.reader.copybook_paths.iter();
        let mut candidates = folders.flat_map(|folder| COPYBOOK_EXTENSIONS.map(|x| join_path(&[folder, &format!("{name}{x}")])));
        candidates.find_map(|path| self.input.sources.read(&path).map(|bytes| (path, bytes)))
    }

    /// 埋め込み SQL の、初めの操作と表の名前。
    fn sql(&mut self, words: &[CobolWord], line: usize, module: &str, source: &SourceFile) {
        const OPERATIONS: [(&str, &str); 4] = [("SELECT", "FROM"), ("INSERT", "INTO"), ("UPDATE", "UPDATE"), ("DELETE", "FROM")];
        let operation = |(i, w): (usize, &CobolWord)| {
            let (operation, before_table) = OPERATIONS.into_iter().find(|(operation, _)| w.is(operation))?;
            // 表の名前の無い UPDATE（最後の語）は、操作とみなさない
            (operation != "UPDATE" || i + 1 < words.len()).then_some((operation, before_table, i))
        };
        let Some((operation, before_table, at)) = words.iter().enumerate().find_map(operation) else { return };
        let table = words[at..].windows(2).find(|w| w[0].is(before_table)).map_or("", |w| w[1].text.as_str());
        // 名前に続くカンマを除く。UPDATE だけは除かない
        let table = upper(if operation == "UPDATE" { table } else { table.trim_end_matches(',') });
        if !table.is_empty() {
            let evidence = self.out.evidence(source, line);
            self.out.add((FactKind::Effect, "data"), module, "sql", json_map! {"op" => operation, "table" => table}, evidence);
        }
    }
}

/// from からあとの、条件に合う語の位置。無ければ終わり。
fn position(words: &[CobolWord], from: usize, condition: impl Fn(&CobolWord) -> bool) -> usize {
    words.iter().skip(from).position(condition).map_or(words.len(), |n| from + n)
}
