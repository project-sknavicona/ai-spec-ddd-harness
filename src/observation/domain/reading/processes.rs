//! プロセスを起動する書き方の読み取り（Go は、os/exec の imports_external で表す）。
//!
//! 起動に使う名前は、詳細 FEAT-0003-OBSERVE の一覧にあるものだけを返す。
//! import・完全な名前・組み込みの型から、一覧のものを指すと分かるときだけ数え、import しただけでは数えない。

use std::collections::{BTreeMap, BTreeSet};

use super::rust_items::{PathUse, RustFile};
use super::token::{Token, TokenKind, code_at, dotted_name, is_identifier_at, text_at};

/// 起動に使っている所。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessStart {
    /// 起動に使う名前（例：`subprocess.run`）。import の別名は、元の名前に直す
    pub name: String,
    pub line: usize,
}

impl ProcessStart {
    fn new(name: impl Into<String>, line: usize) -> ProcessStart {
        ProcessStart { name: name.into(), line }
    }
}

const PROCESS_BUILDER: &str = "java.lang.ProcessBuilder";
const RUNTIME: &str = "java.lang.Runtime";

/// Java の ProcessBuilder と Runtime.exec。has_own は、同じパッケージで宣言した型か。
pub fn java(code: &[Token], has_own: impl Fn(&str) -> bool) -> Vec<ProcessStart> {
    let imports = java_imports(code);
    let is_standard = |full: &str| {
        let simple = full.rsplit('.').next().unwrap_or(full);
        let is_hidden = imports.iter().any(|(_, name)| name != full && name.rsplit('.').next() == Some(simple));
        !is_hidden && !has_own(simple)
    };
    let (builder, runtime) = (is_standard(PROCESS_BUILDER), is_standard(RUNTIME));
    let variables = if runtime { runtime_variables(code) } else { BTreeSet::new() };
    let mut out = vec![];
    for (i, t) in code.iter().enumerate().filter(|(_, t)| t.is_identifier()) {
        if imports.iter().any(|(range, _)| range.contains(&i)) {
            continue;
        }
        if t.text == "ProcessBuilder" && names_type(code, i, builder) {
            out.push(ProcessStart::new(PROCESS_BUILDER, t.line));
        }
        if t.text == "exec" && code_at(code, i + 1) == "(" && i >= 2 && code[i - 1].is_symbol(".") {
            let is_chained = i >= 6
                && ["getRuntime", "(", ")"].iter().enumerate().all(|(n, text)| code_at(code, i - 4 + n) == *text)
                && code_at(code, i - 5) == "."
                && code_at(code, i - 6) == "Runtime"
                && names_type(code, i - 6, runtime);
            let owner = &code[i - 2];
            let is_variable = owner.is_identifier()
                && variables.contains(owner.text.as_str())
                && (i < 3 || !code[i - 3].is_symbol(".") || (i >= 4 && code_at(code, i - 4) == "this"));
            if is_chained || is_variable {
                out.push(ProcessStart::new(format!("{RUNTIME}.exec"), t.line));
            }
        }
    }
    out
}

/// at の型の名前が java.lang の型か。単純な名前なら simple、完全な名前なら `java.lang` に続くときだけ。
fn names_type(code: &[Token], at: usize, simple: bool) -> bool {
    if at == 0 || !code[at - 1].is_symbol(".") {
        return simple;
    }
    at >= 4 && code_at(code, at - 2) == "lang" && code_at(code, at - 3) == "." && code_at(code, at - 4) == "java"
}

/// import の文の範囲と、読み込む名前。
fn java_imports(code: &[Token]) -> Vec<(std::ops::Range<usize>, String)> {
    let starts = |i: usize| code_at(code, i) == "import" && (i == 0 || code_at(code, i - 1) != ".");
    (0..code.len())
        .filter(|&i| starts(i))
        .map(|i| {
            let is_static = code_at(code, i + 1) == "static";
            let (name, end) = dotted_name(code, i + 1 + usize::from(is_static));
            (i..end, if is_static { String::new() } else { name })
        })
        .collect()
}

/// 型が Runtime の変数・引数・項目と、`var x = Runtime.getRuntime()` の変数。
fn runtime_variables(code: &[Token]) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    for i in 0..code.len() {
        if code_at(code, i) != "Runtime" {
            continue;
        }
        if is_identifier_at(code, i + 1) && matches!(code_at(code, i + 2), "=" | ";" | "," | ")" | ":") {
            out.insert(text_at(code, i + 1));
        }
        // 完全な名前なら、その前を見る
        let start = if i >= 4 && code_at(code, i - 2) == "lang" && code_at(code, i - 4) == "java" { i - 4 } else { i };
        if code_at(code, i + 2) == "getRuntime" && start >= 2 && code_at(code, start - 1) == "=" && is_identifier_at(code, start - 2) {
            let is_whole = code_at(code, i + 5) != ".";
            if is_whole {
                out.insert(text_at(code, start - 2));
            }
        }
    }
    out
}

const NODE_NAMES: [&str; 7] = ["exec", "execFile", "execFileSync", "execSync", "fork", "spawn", "spawnSync"];
const NODE: &str = "child_process";
/// 組み込みの名前から使うもの。
const TS_BUILT_IN: [(&str, &str); 4] = [("Bun", "spawn"), ("Bun", "spawnSync"), ("Deno", "Command"), ("Deno", "run")];

/// TypeScript の child_process・Bun・Deno。
pub fn typescript(code: &[Token]) -> Vec<ProcessStart> {
    let mut out = vec![];
    let mut bound = Bindings::default();
    let own = own_names(code);
    for (i, t) in code.iter().enumerate() {
        if t.kind == TokenKind::String && t.text.strip_prefix("node:").unwrap_or(&t.text) == NODE {
            node_import(code, i, &mut bound, &mut out);
        }
    }
    for (i, t) in code.iter().enumerate().filter(|(i, t)| t.is_identifier() && !bound.is_declaration(*i)) {
        // 続きの名前・宣言・オブジェクトのキーは、読み込んだ名前ではない
        let before = i.checked_sub(1).map_or("", |b| code_at(code, b));
        let is_key = matches!(before, "{" | ",") && code_at(code, i + 1) == ":";
        if matches!(before, "." | "function" | "class") || is_key {
            continue;
        }
        let member = if code_at(code, i + 1) == "." { code_at(code, i + 2) } else { "" };
        match bound.names.get(&t.text) {
            Some(full) if full == NODE => {
                if NODE_NAMES.contains(&member) {
                    out.push(ProcessStart::new(format!("{NODE}.{member}"), t.line));
                }
            }
            Some(full) => out.push(ProcessStart::new(full, t.line)),
            None if TS_BUILT_IN.contains(&(t.text.as_str(), member)) && !own.contains(t.text.as_str()) => out.push(ProcessStart::new(format!("{}.{member}", t.text), t.line)),
            None => {}
        }
    }
    in_line_order(out)
}

/// このファイルが import か宣言をしている名前。型だけの `declare` は、組み込みのものを指すので除く。
fn own_names(code: &[Token]) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    for i in 0..code.len() {
        if i > 0 && matches!(code_at(code, i - 1), "." | "declare") {
            continue;
        }
        // 名前の並びの終わりと、別名を付ける語
        let (end, renames) = match code_at(code, i) {
            // `import.meta` は、import の文ではない
            "import" if code_at(code, i + 1) == "." => continue,
            "import" => ((i + 1..code.len()).find(|&n| code[n].kind == TokenKind::String || matches!(code_at(code, n), "from" | "(" | "=")), "as"),
            "const" | "let" | "var" if code_at(code, i + 1) == "{" => ((i + 1..code.len()).find(|&n| code_at(code, n) == "}"), ":"),
            "const" | "let" | "var" | "class" | "function" => (Some(i + 2), ""),
            _ => continue,
        };
        let names = i + 1..end.unwrap_or(i + 1).min(code.len());
        out.extend(names.filter(|&n| is_identifier_at(code, n) && (renames.is_empty() || code_at(code, n + 1) != renames)).map(|n| text_at(code, n)));
    }
    out
}

/// at の `'child_process'` を読み込む文から、このファイルでの名前を集める。
fn node_import(code: &[Token], at: usize, bound: &mut Bindings, out: &mut Vec<ProcessStart>) {
    let before = |n: usize| at.checked_sub(n).map_or("", |i| code_at(code, i));
    if before(1) == "from" {
        let Some(start) = (0..at).rev().find(|&i| matches!(code_at(code, i), "import" | "export")) else { return };
        if code_at(code, start) == "import" && code_at(code, start + 1) != "type" {
            bound.clause(code, start + 1..at - 1, "as");
        }
        return;
    }
    if before(1) != "(" || !matches!(before(2), "require" | "import") {
        return;
    }
    // `require('child_process').exec(…)`
    let member = if code_at(code, at + 2) == "." { code_at(code, at + 3) } else { "" };
    if !member.is_empty() {
        if NODE_NAMES.contains(&member) {
            out.push(ProcessStart::new(format!("{NODE}.{member}"), code[at + 3].line));
        }
        return;
    }
    let mut equal = at - 2;
    while equal > 0 && code_at(code, equal - 1) == "await" {
        equal -= 1;
    }
    if equal < 2 || code_at(code, equal - 1) != "=" {
        // `import cp = require(…)` も、= の左が名前になる。ほかの形は、名前に入らない
        return;
    }
    let end = equal - 1;
    let start = match code_at(code, end - 1) {
        "}" => (0..end).rev().find(|&i| code_at(code, i) == "{").unwrap_or(end),
        _ => end - 1,
    };
    bound.clause(code, start..end, ":");
}

/// このファイルでの名前と、それが指すもの。
#[derive(Default)]
struct Bindings {
    names: BTreeMap<String, String>,
    /// 名前を決めている所。使っている所ではない
    declared: Vec<std::ops::Range<usize>>,
}

impl Bindings {
    fn is_declaration(&self, at: usize) -> bool {
        self.declared.iter().any(|range| range.contains(&at))
    }

    /// `x`・`* as x`・`{ a, b as c }`（分割代入なら `{ a, b: c }`）の並び。
    fn clause(&mut self, code: &[Token], range: std::ops::Range<usize>, renames: &str) {
        let mut in_braces = false;
        let mut i = range.start;
        while i < range.end {
            match code_at(code, i) {
                "{" => in_braces = true,
                "}" => in_braces = false,
                "type" if in_braces && is_identifier_at(code, i + 1) && text_at(code, i + 1) != "as" => {
                    // `type X` は型だけの読み込み
                    i += 1;
                }
                name if is_identifier_at(code, i) => {
                    let is_renamed = in_braces && code_at(code, i + 1) == renames && is_identifier_at(code, i + 2);
                    let local = if is_renamed { text_at(code, i + 2) } else { name };
                    if !in_braces || name == "default" {
                        if local != "as" {
                            self.names.insert(local.to_string(), NODE.to_string());
                        }
                    } else if NODE_NAMES.contains(&name) {
                        self.names.insert(local.to_string(), format!("{NODE}.{name}"));
                    }
                    if is_renamed {
                        i += 2;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        self.declared.push(range);
    }
}

/// Python のモジュールと、起動に使う名前。
const PYTHON: [(&str, &[&str]); 4] = [
    ("asyncio", &["create_subprocess_exec", "create_subprocess_shell"]),
    (
        "os",
        &[
            "execl", "execle", "execlp", "execlpe", "execv", "execve", "execvp", "execvpe", "popen", "posix_spawn", "posix_spawnp", "spawnl",
            "spawnle", "spawnlp", "spawnlpe", "spawnv", "spawnve", "spawnvp", "spawnvpe", "startfile", "system",
        ],
    ),
    ("pty", &["spawn"]),
    ("subprocess", &["Popen", "call", "check_call", "check_output", "getoutput", "getstatusoutput", "run"]),
];

/// Python の subprocess・os・asyncio・pty。is_own は、検査範囲の中のモジュールか。
pub fn python(code: &[Token], is_own: impl Fn(&str) -> bool) -> Vec<ProcessStart> {
    let known = |module: &str| PYTHON.iter().find(|(name, _)| *name == module && !is_own(module));
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut statements = vec![];
    for i in 0..code.len() {
        let starts_statement = i == 0 || code[i - 1].kind == TokenKind::Newline || matches!(code_at(code, i - 1), ":" | ";");
        if !starts_statement || !matches!(code_at(code, i), "import" | "from") {
            continue;
        }
        let end = (i..code.len()).find(|&n| code[n].kind == TokenKind::Newline || code[n].is_symbol(";")).unwrap_or(code.len());
        statements.push(i..end);
        if code_at(code, i) == "import" {
            for part in code[i + 1..end].split(|t| t.is_symbol(",")) {
                let (name, next) = dotted_name(part, 0);
                // `import os.path` は、os という名前にする。`import os.path as p` は、os ではない
                let first = name.split('.').next().unwrap_or("");
                let (local, module) = if code_at(part, next) == "as" { (code_at(part, next + 1), name.as_str()) } else { (first, first) };
                if known(module).is_some() {
                    names.insert(local.to_string(), module.to_string());
                }
            }
            continue;
        }
        let (module, next) = dotted_name(code, i + 1);
        let Some((_, functions)) = known(&module).filter(|_| code_at(code, next) == "import") else { continue };
        for n in next + 1..end {
            let name = code_at(code, n);
            if name == "*" {
                names.extend(functions.iter().map(|f| (f.to_string(), format!("{module}.{f}"))));
            } else if functions.contains(&name) && code_at(code, n - 1) != "as" {
                let local = if code_at(code, n + 1) == "as" { code_at(code, n + 2) } else { name };
                names.insert(local.to_string(), format!("{module}.{name}"));
            }
        }
    }
    let mut out = vec![];
    for (i, t) in code.iter().enumerate().filter(|(_, t)| t.is_identifier()) {
        let before = i.checked_sub(1).map_or("", |b| code_at(code, b));
        // 続きの名前・宣言・名前付きの引数と代入の左は、読み込んだ名前ではない
        let is_assigned = code_at(code, i + 1) == "=" && code_at(code, i + 2) != "=";
        if matches!(before, "." | "def" | "class") || is_assigned || statements.iter().any(|s| s.contains(&i)) {
            continue;
        }
        let Some(full) = names.get(&t.text) else { continue };
        if full.contains('.') {
            out.push(ProcessStart::new(full, t.line));
        } else if code_at(code, i + 1) == "."
            && let Some((_, functions)) = known(full)
            && functions.contains(&code_at(code, i + 2))
        {
            out.push(ProcessStart::new(format!("{full}.{}", code_at(code, i + 2)), t.line));
        }
    }
    out
}

/// NetCOBOL が CALL で呼ぶ、C のライブラリーと Windows の API の名前。
const COBOL: [&str; 17] = [
    "CREATEPROCESSA", "CREATEPROCESSW", "EXECL", "EXECLE", "EXECLP", "EXECV", "EXECVE", "EXECVP", "POPEN", "POSIX_SPAWN", "POSIX_SPAWNP",
    "SHELLEXECUTEA", "SHELLEXECUTEEXA", "SHELLEXECUTEEXW", "SHELLEXECUTEW", "SYSTEM", "WINEXEC",
];

/// NetCOBOL の、定数で書いた CALL の名前。大文字にして比べる。
pub fn cobol(program: &str, line: usize) -> Option<ProcessStart> {
    let name = program.to_ascii_uppercase();
    COBOL.contains(&name.as_str()).then(|| ProcessStart::new(name, line))
}

const RUST: [&str; 2] = ["std", "tokio"];

/// Rust の std::process::Command と tokio::process::Command。関数の中の use は、同じモジュールの use として扱う。
/// is_external は、モジュールとパスから、検査範囲の外のものか。
pub fn rust(items: &RustFile, is_external: impl Fn(&[String], &[String]) -> bool) -> Vec<ProcessStart> {
    let uses: Vec<&PathUse> = items.local_uses.iter().chain(items.paths.iter().filter(|p| p.via == "use")).collect();
    let plain = |segments: &[String]| segments.iter().skip_while(|s| *s == "::").cloned().collect::<Vec<String>>();
    let mut out = vec![];
    for path in items.paths.iter().filter(|p| !p.is_in_use && !p.is_test) {
        let written = plain(&path.segments);
        let Some(first) = written.first() else { continue };
        let mut candidates = vec![];
        // 先頭が `::` のパスは、use した名前ではない
        let is_absolute = path.segments.first().is_some_and(|s| s == "::");
        for import in uses.iter().filter(|u| u.module == path.module && !is_absolute) {
            let mut full = plain(&import.segments);
            if import.is_glob {
                candidates.push([&full[..], &written[..]].concat());
                continue;
            }
            if full.last().is_some_and(|last| last == "self") {
                full.pop();
            }
            if import.alias.as_ref().or(full.last()) == Some(first) {
                candidates = vec![[&full[..], &written[1..]].concat()];
                break;
            }
        }
        candidates.push(written);
        let starts = |full: &&Vec<String>| full.len() >= 3 && RUST.contains(&full[0].as_str()) && full[1] == "process" && full[2] == "Command";
        if let Some(full) = candidates.iter().find(starts).filter(|full| is_external(&path.module, full)) {
            out.push(ProcessStart::new(full[..3].join("::"), path.line));
        }
    }
    out
}

fn in_line_order(mut starts: Vec<ProcessStart>) -> Vec<ProcessStart> {
    starts.sort_by_key(|s| s.line);
    starts
}
