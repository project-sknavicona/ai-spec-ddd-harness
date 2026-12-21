//! Go の flag パッケージと同じ解釈をするオプションの読み手。
//! -name / --name、-name=値 / -name 値、真偽は -name か -name=false。-- で止まる。
//! オプションは位置引数の後ろにも書ける（sdh restart field --reason 理由）。
//! 後ろの引数をそのまま別のコマンドに渡すとき（sdh attest）は stop_at_first_arg で、Go と同じく最初の位置引数で止める。

use std::collections::BTreeMap;
use std::io::Write;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Str,
    Bool,
    Int,
    Multi,
}

struct Def {
    name: &'static str,
    kind: Kind,
    default: String,
    usage: &'static str,
}

pub struct Flags {
    name: String,
    defs: Vec<Def>,
    strs: BTreeMap<&'static str, String>,
    multi: BTreeMap<&'static str, Vec<String>>,
    args: Vec<String>,
    stop_at_arg: bool,
}

impl Flags {
    pub fn new(name: &str) -> Flags {
        Flags { name: name.into(), defs: vec![], strs: BTreeMap::new(), multi: BTreeMap::new(), args: vec![], stop_at_arg: false }
    }

    /// 最初の位置引数でオプションの読み取りを止める（Go の flag と同じ）。後ろの引数を別のコマンドとして渡すときに使う。
    pub fn stop_at_first_arg(&mut self) -> &mut Self {
        self.stop_at_arg = true;
        self
    }

    pub fn string(&mut self, name: &'static str, default: &str, usage: &'static str) -> &mut Self {
        self.defs.push(Def { name, kind: Kind::Str, default: default.into(), usage });
        self.strs.insert(name, default.into());
        self
    }

    pub fn bool(&mut self, name: &'static str, usage: &'static str) -> &mut Self {
        self.defs.push(Def { name, kind: Kind::Bool, default: "false".into(), usage });
        self.strs.insert(name, "false".into());
        self
    }

    pub fn int(&mut self, name: &'static str, default: i64, usage: &'static str) -> &mut Self {
        self.defs.push(Def { name, kind: Kind::Int, default: default.to_string(), usage });
        self.strs.insert(name, default.to_string());
        self
    }

    /// 何度でも書けるオプション。
    pub fn multi(&mut self, name: &'static str, usage: &'static str) -> &mut Self {
        self.defs.push(Def { name, kind: Kind::Multi, default: String::new(), usage });
        self.multi.insert(name, vec![]);
        self
    }

    /// 読む。誤りは stderr に書いて false を返す。
    pub fn parse(&mut self, args: &[String], stderr: &mut dyn Write) -> bool {
        let mut i = 0;
        let mut positional = vec![];
        while i < args.len() {
            let a = &args[i];
            if a.len() < 2 || !a.starts_with('-') {
                if self.stop_at_arg {
                    break;
                }
                positional.push(a.clone());
                i += 1;
                continue;
            }
            let mut body = &a[1..];
            if let Some(b) = body.strip_prefix('-') {
                if b.is_empty() {
                    i += 1; // "--" で止まる
                    break;
                }
                body = b;
            }
            if body.starts_with('-') || body.starts_with('=') {
                let _ = writeln!(stderr, "bad flag syntax: {a}");
                self.usage(stderr);
                return false;
            }
            let (name, value) = match body.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (body, None),
            };
            let Some(def) = self.defs.iter().find(|d| d.name == name) else {
                if name == "help" || name == "h" {
                    self.usage(stderr);
                    return false;
                }
                let _ = writeln!(stderr, "flag provided but not defined: -{name}");
                self.usage(stderr);
                return false;
            };
            let (dname, kind) = (def.name, def.kind);
            i += 1;
            let value = match (kind, value) {
                (Kind::Bool, None) => "true".to_string(),
                (_, Some(v)) => v,
                (_, None) => {
                    if i >= args.len() {
                        let _ = writeln!(stderr, "flag needs an argument: -{name}");
                        self.usage(stderr);
                        return false;
                    }
                    i += 1;
                    args[i - 1].clone()
                }
            };
            match kind {
                Kind::Bool => match value.as_str() {
                    "1" | "t" | "T" | "true" | "TRUE" | "True" => {
                        self.strs.insert(dname, "true".into());
                    }
                    "0" | "f" | "F" | "false" | "FALSE" | "False" => {
                        self.strs.insert(dname, "false".into());
                    }
                    _ => {
                        let _ = writeln!(stderr, "invalid boolean value {} for -{name}: parse error", crate::util::q(&value));
                        self.usage(stderr);
                        return false;
                    }
                },
                Kind::Int => {
                    if value.parse::<i64>().is_err() {
                        let _ = writeln!(stderr, "invalid value {} for flag -{name}: parse error", crate::util::q(&value));
                        self.usage(stderr);
                        return false;
                    }
                    self.strs.insert(dname, value);
                }
                Kind::Str => {
                    self.strs.insert(dname, value);
                }
                Kind::Multi => self.multi.entry(dname).or_default().push(value),
            }
        }
        positional.extend_from_slice(&args[i..]);
        self.args = positional;
        true
    }

    fn usage(&self, w: &mut dyn Write) {
        let _ = writeln!(w, "Usage of {}:", self.name);
        for d in &self.defs {
            let ty = match d.kind {
                Kind::Str => " string",
                Kind::Int => " int",
                Kind::Multi => " value",
                Kind::Bool => "",
            };
            let _ = writeln!(w, "  -{}{ty}", d.name);
            let def = match d.kind {
                Kind::Str if !d.default.is_empty() => format!(" (default {})", crate::util::q(&d.default)),
                Kind::Int if d.default != "0" => format!(" (default {})", d.default),
                _ => String::new(),
            };
            let _ = writeln!(w, "    \t{}{def}", d.usage);
        }
    }

    pub fn str(&self, name: &str) -> String {
        self.strs.get(name).cloned().unwrap_or_default()
    }

    pub fn flag(&self, name: &str) -> bool {
        self.strs.get(name).is_some_and(|v| v == "true")
    }

    pub fn int_value(&self, name: &str) -> i64 {
        self.strs.get(name).and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    pub fn multi_values(&self, name: &str) -> Vec<String> {
        self.multi.get(name).cloned().unwrap_or_default()
    }

    /// オプションの後の引数。
    pub fn args(&self) -> &[String] {
        &self.args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn like_go_flag() {
        let mut f = Flags::new("attest");
        f.string("root", ".", "根").multi("junit", "xml").bool("new-only", "新規").int("n", 10, "数");
        let mut err = vec![];
        assert!(f.parse(&s(&["--root", "x", "-junit=a.xml", "--junit", "b.xml", "-new-only", "--", "go", "test", "-json"]), &mut err));
        assert_eq!(f.str("root"), "x");
        assert_eq!(f.multi_values("junit"), s(&["a.xml", "b.xml"]));
        assert!(f.flag("new-only"));
        assert_eq!(f.int_value("n"), 10);
        assert_eq!(f.args(), &s(&["go", "test", "-json"])[..]);

        let mut g = Flags::new("check");
        g.string("root", ".", "根");
        assert!(!g.parse(&s(&["-x"]), &mut err));
        assert!(String::from_utf8_lossy(&err).contains("flag provided but not defined: -x"));

        let mut h = Flags::new("impact");
        h.string("root", ".", "根").stop_at_first_arg();
        assert!(h.parse(&s(&["CHG-0001", "--root", "y"]), &mut vec![]));
        assert_eq!(h.args(), &s(&["CHG-0001", "--root", "y"])[..]);
    }

    #[test]
    fn flags_after_positional() {
        let mut f = Flags::new("restart");
        f.string("root", ".", "根").string("reason", "", "理由");
        assert!(f.parse(&s(&["field", "--reason", "WSL の判定をやめる"]), &mut vec![]));
        assert_eq!(f.str("reason"), "WSL の判定をやめる");
        assert_eq!(f.args(), &s(&["field"])[..]);

        let mut g = Flags::new("review");
        g.string("from", "", "結果");
        assert!(g.parse(&s(&["model", "-from=f.yaml", "--", "-x"]), &mut vec![]));
        assert_eq!(g.str("from"), "f.yaml");
        assert_eq!(g.args(), &s(&["model", "-x"])[..]);

        let mut h = Flags::new("restart");
        h.string("reason", "", "理由");
        let mut err = vec![];
        assert!(!h.parse(&s(&["field", "--nope"]), &mut err));
        assert!(String::from_utf8_lossy(&err).contains("flag provided but not defined: -nope"));
    }
}
