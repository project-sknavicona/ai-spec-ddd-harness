//! コマンドの引数の読み取り（`--名前 値`）と、使い方・誤りの表示。
//! どのオプションを受け付けるかは、各コンテキストの presentation 層が決める。
//!
//! ```
//! use sdh::foundation::domain::args::CommandOptions;
//! let options = CommandOptions::new("story list").text("root", ".", "リポジトリの根").integer("depth", 0, "木の深さ");
//! let args = ["tree".to_string(), "--depth=2".to_string()];
//! let mut stderr = vec![];
//! let Some(given) = options.parse(&args, &mut stderr) else { panic!("誤りなら、使い方を表示した後なので、終了コード 2 で終わる") };
//! assert_eq!((given.text("root"), given.integer("depth"), given.positional()), (".", 2, &["tree".to_string()][..]));
//! ```
//!
//! - `-名前` と `--名前` は同じ。値は `=` に続けるか、次の引数に書く。真偽のオプションの値は `=` でだけ書ける。
//! - 位置引数の右にもオプションを書ける。`--` の右は、すべて位置引数になる。`-` だけの引数も位置引数になる。
//! - 同じオプションを 2 回書くと、右の値を使う。[`CommandOptions::repeated`] のものは、すべての値を使う。

use std::io::Write;

use super::text::quote;

/// オプションの値。定義では既定の値、読んだ後は渡された値を持つ。
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Text(String),
    Switch(bool),
    Integer(i64),
    Repeated(Vec<String>),
}

#[derive(Debug, Clone)]
struct Definition {
    name: &'static str,
    default: Value,
    description: &'static str,
}

/// 1 つのコマンドが受け付けるオプションの一覧。使い方には、足した順に出る。
#[derive(Debug, Clone)]
pub struct CommandOptions {
    command: String,
    definitions: Vec<Definition>,
    stop_at_first_positional: bool,
}

impl CommandOptions {
    /// command は、使い方の 1 行目（`Usage of <command>:`）に出る名前。
    pub fn new(command: &str) -> CommandOptions {
        CommandOptions { command: command.into(), definitions: vec![], stop_at_first_positional: false }
    }

    fn with(mut self, name: &'static str, default: Value, description: &'static str) -> Self {
        self.definitions.push(Definition { name, default, description });
        self
    }

    /// 文字列のオプション。
    pub fn text(self, name: &'static str, default: &str, description: &'static str) -> Self {
        self.with(name, Value::Text(default.into()), description)
    }

    /// 真偽のオプション。既定は偽。
    pub fn switch(self, name: &'static str, description: &'static str) -> Self {
        self.with(name, Value::Switch(false), description)
    }

    /// 整数のオプション。
    pub fn integer(self, name: &'static str, default: i64, description: &'static str) -> Self {
        self.with(name, Value::Integer(default), description)
    }

    /// 何回でも書けるオプション。
    pub fn repeated(self, name: &'static str, description: &'static str) -> Self {
        self.with(name, Value::Repeated(vec![]), description)
    }

    /// 最初の位置引数から右を、オプションとして読まずにそのまま残す。右の引数を別のコマンドとして実行するときに使う。
    pub fn stop_at_first_positional(mut self) -> Self {
        self.stop_at_first_positional = true;
        self
    }

    /// 引数を読む。誤りか `-h`・`--help` なら、stderr に理由と使い方を書いて None を返す。
    /// 呼び出し元は、None なら何も実行せずに、終了コード 2 で終わる。
    pub fn parse(&self, args: &[String], stderr: &mut dyn Write) -> Option<ParsedArgs> {
        match self.read(args) {
            Ok(parsed) => Some(parsed),
            Err(reason) => {
                if let Some(reason) = reason {
                    let _ = writeln!(stderr, "{reason}");
                }
                let _ = stderr.write_all(self.usage().as_bytes());
                None
            }
        }
    }

    /// 誤りの文を返す。使い方を求められたときは、文の無い誤り（None）にする。
    fn read(&self, args: &[String]) -> Result<ParsedArgs, Option<String>> {
        let mut values: Vec<(&'static str, Value)> = self.definitions.iter().map(|d| (d.name, d.default.clone())).collect();
        let mut positional = vec![];
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            if arg == "--" {
                break;
            }
            let Some(body) = arg.strip_prefix('-').filter(|b| !b.is_empty()) else {
                positional.push(arg.clone());
                if self.stop_at_first_positional {
                    break;
                }
                continue;
            };
            let body = body.strip_prefix('-').unwrap_or(body);
            if body.starts_with(['-', '=']) {
                return Err(Some(format!("bad flag syntax: {arg}")));
            }
            let (name, attached) = body.split_once('=').map_or((body, None), |(n, v)| (n, Some(v)));
            let Some((_, value)) = values.iter_mut().find(|(n, _)| *n == name) else {
                let help = matches!(name, "h" | "help");
                return Err((!help).then(|| format!("flag provided but not defined: -{name}")));
            };
            let given = match attached {
                Some(v) => v,
                None if matches!(value, Value::Switch(_)) => "true",
                None => rest.next().ok_or_else(|| Some(format!("flag needs an argument: -{name}")))?,
            };
            value.set(name, given).map_err(Some)?;
        }
        positional.extend(rest.cloned());
        Ok(ParsedArgs { values, positional })
    }

    /// 使い方の文。
    fn usage(&self) -> String {
        let mut out = format!("Usage of {}:\n", self.command);
        for d in &self.definitions {
            let (type_name, default) = match &d.default {
                Value::Text(s) if s.is_empty() => (" string", String::new()),
                Value::Text(s) => (" string", format!(" (default {})", quote(s))),
                Value::Integer(0) => (" int", String::new()),
                Value::Integer(i) => (" int", format!(" (default {i})")),
                Value::Repeated(_) => (" value", String::new()),
                Value::Switch(_) => ("", String::new()),
            };
            out.push_str(&format!("  -{}{type_name}\n    \t{}{default}\n", d.name, d.description));
        }
        out
    }
}

impl Value {
    /// 渡された文字列を、型に合わせて入れる。
    fn set(&mut self, name: &str, given: &str) -> Result<(), String> {
        match self {
            Value::Text(s) => *s = given.into(),
            Value::Repeated(all) => all.push(given.into()),
            Value::Integer(i) => *i = given.parse().map_err(|_| format!("invalid value {} for flag -{name}: parse error", quote(given)))?,
            Value::Switch(on) => {
                *on = match given {
                    "1" | "t" | "T" | "true" | "TRUE" | "True" => true,
                    "0" | "f" | "F" | "false" | "FALSE" | "False" => false,
                    _ => return Err(format!("invalid boolean value {} for -{name}: parse error", quote(given))),
                }
            }
        }
        Ok(())
    }
}

/// 読んだ引数。定義していない名前や、定義と違う型で引くのはコードの誤りなので、panic する。
#[derive(Debug, Clone)]
pub struct ParsedArgs {
    values: Vec<(&'static str, Value)>,
    positional: Vec<String>,
}

impl ParsedArgs {
    fn value(&self, name: &str) -> &Value {
        self.values.iter().find(|(n, _)| *n == name).map(|(_, v)| v).unwrap_or_else(|| panic!("定義していないオプションです: {name}"))
    }

    /// 文字列のオプションの値。
    pub fn text(&self, name: &str) -> &str {
        match self.value(name) {
            Value::Text(s) => s,
            other => panic!("文字列のオプションではありません: {name} {other:?}"),
        }
    }

    /// 真偽のオプションが真か。
    pub fn is_on(&self, name: &str) -> bool {
        match self.value(name) {
            Value::Switch(on) => *on,
            other => panic!("真偽のオプションではありません: {name} {other:?}"),
        }
    }

    /// 整数のオプションの値。
    pub fn integer(&self, name: &str) -> i64 {
        match self.value(name) {
            Value::Integer(i) => *i,
            other => panic!("整数のオプションではありません: {name} {other:?}"),
        }
    }

    /// 何回でも書けるオプションの値を、書いた順に返す。
    pub fn values(&self, name: &str) -> &[String] {
        match self.value(name) {
            Value::Repeated(all) => all,
            other => panic!("何回でも書けるオプションではありません: {name} {other:?}"),
        }
    }

    /// 位置引数。
    pub fn positional(&self) -> &[String] {
        &self.positional
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn stops_at_the_command_to_run() {
        let options = CommandOptions::new("attest").text("root", ".", "根").repeated("junit", "xml").stop_at_first_positional();
        for args in [&["--root", "x", "go", "test", "-json", "--", "-x"][..], &["--root", "x", "--", "go", "test", "-json", "--", "-x"]] {
            let given = options.parse(&strings(args), &mut vec![]).unwrap();
            assert_eq!(given.text("root"), "x");
            assert_eq!(given.positional(), strings(&["go", "test", "-json", "--", "-x"]));
        }
    }

    #[test]
    fn a_defined_h_is_not_help() {
        let options = CommandOptions::new("x").switch("h", "高さ");
        assert!(options.parse(&strings(&["-h"]), &mut vec![]).unwrap().is_on("h"));
    }
}
