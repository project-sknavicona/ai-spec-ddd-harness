//! カバレッジ。Go の coverprofile・LCOV・Cobertura・JaCoCo を読み、ファイルごとの数にする。

use std::collections::BTreeMap;

use regex::Regex;

use super::project_paths::ProjectPaths;
use crate::foundation::domain::json::JsonValue;

/// 通った数と全体の数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Covered {
    pub hit: u64,
    pub total: u64,
}

impl Covered {
    fn add(&mut self, other: Covered) {
        self.hit += other.hit;
        self.total += other.total;
    }

    /// 通った割合（%）。全体が 0 なら 0。
    pub fn percent(self) -> f64 {
        if self.total == 0 { 0.0 } else { self.hit as f64 * 100.0 / self.total as f64 }
    }
}

/// ファイル（案件のルートからの相対パス）ごとのカバレッジ。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Coverage {
    /// 読んだ形式（go-coverprofile・lcov・cobertura・jacoco）。複数なら + で連結する
    pub format: String,
    /// 数える単位（statements・lines）
    pub unit: String,
    pub files: BTreeMap<String, Covered>,
}

impl Coverage {
    /// ファイルの中身から形式を決めて読む。
    pub fn read(paths: &ProjectPaths, text: &str) -> Result<Coverage, String> {
        let start = text.trim_start();
        let (format, unit, files) = if start.starts_with("mode:") {
            ("go-coverprofile", "statements", go_coverprofile(paths, text))
        } else if text.lines().any(|line| line.starts_with("SF:")) {
            ("lcov", "lines", lcov(paths, text))
        } else if start.contains("<coverage") && start.contains("line-rate") {
            ("cobertura", "lines", cobertura(paths, text))
        } else if start.contains("<report") && start.contains("<counter") {
            ("jacoco", "lines", jacoco(text))
        } else {
            return Err("カバレッジの形が分かりません（Go の coverprofile・LCOV・Cobertura の XML・JaCoCo の XML を読めます）".into());
        };
        Ok(Coverage { format: format.into(), unit: unit.into(), files })
    }

    /// すべてのファイルの合計。
    pub fn total(&self) -> Covered {
        let mut total = Covered::default();
        self.files.values().for_each(|covered| total.add(*covered));
        total
    }

    /// 別のカバレッジを加える。もうある形式の名前は連結しない。単位は、それまでに連結した文字列の全体と同じときだけ、連結しない。
    pub fn merge(&mut self, other: Coverage) {
        if self.format.is_empty() {
            (self.format, self.unit) = (other.format, other.unit);
        } else if !self.format.split('+').any(|format| format == other.format) {
            self.format = format!("{}+{}", self.format, other.format);
            if self.unit != other.unit {
                self.unit = format!("{}+{}", self.unit, other.unit);
            }
        }
        for (file, covered) in other.files {
            self.files.entry(file).or_default().add(covered);
        }
    }

    /// 受領証の coverage の項目。
    pub fn to_json(&self) -> JsonValue {
        let numbers = |c: &Covered| JsonValue::Array(vec![JsonValue::Int(c.hit as i64), JsonValue::Int(c.total as i64)]);
        JsonValue::object([
            ("format", JsonValue::str(&self.format)),
            ("unit", JsonValue::str(&self.unit)),
            ("files", JsonValue::object(self.files.iter().map(|(file, c)| (file.as_str(), numbers(c))))),
        ])
    }

    /// 受領証の coverage の項目を読む。format が無ければ、カバレッジは無いものとする。
    pub fn from_json(value: &JsonValue) -> Option<Coverage> {
        let numbers = |v: &JsonValue| {
            let number = |at: usize| Some(v.as_array()?.get(at)?.as_f64()? as u64);
            Some(Covered { hit: number(0)?, total: number(1)? })
        };
        let files = match value.get("files") {
            Some(JsonValue::Object(items)) => items.iter().filter_map(|(file, v)| Some((file.clone(), numbers(v)?))).collect(),
            _ => BTreeMap::new(),
        };
        let unit = value.get("unit").and_then(JsonValue::as_str).unwrap_or("");
        Some(Coverage { format: value.get("format")?.as_str()?.to_string(), unit: unit.to_string(), files })
    }
}

/// 1 行に「<ファイル>:<区間> <文の数> <回数>」がある。-coverpkg では同じ区間が複数回出るので、1 回だけ数える。
fn go_coverprofile(paths: &ProjectPaths, text: &str) -> BTreeMap<String, Covered> {
    let mut blocks: BTreeMap<&str, Covered> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let mut parts = line.rsplitn(3, ' ');
        let mut number = || parts.next().and_then(|n| n.parse::<u64>().ok());
        let (Some(count), Some(statements)) = (number(), number()) else { continue };
        let Some(block) = parts.next() else { continue };
        let covered = blocks.entry(block).or_insert(Covered { hit: 0, total: statements });
        if count > 0 {
            covered.hit = covered.total;
        }
    }
    let mut files: BTreeMap<String, Covered> = BTreeMap::new();
    for (block, covered) in blocks {
        files.entry(paths.relative_go(block.split(':').next().unwrap_or(block))).or_default().add(covered);
    }
    files
}

fn lcov(paths: &ProjectPaths, text: &str) -> BTreeMap<String, Covered> {
    let mut files: BTreeMap<String, Covered> = BTreeMap::new();
    let (mut file, mut covered) = (String::new(), Covered::default());
    let number = |n: &str| n.trim().parse().unwrap_or(0);
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("SF:") {
            (file, covered) = (paths.relative(path.trim()), Covered::default());
        } else if let Some(n) = line.strip_prefix("LF:") {
            covered.total = number(n);
        } else if let Some(n) = line.strip_prefix("LH:") {
            covered.hit = number(n);
        } else if line.trim() == "end_of_record" && !file.is_empty() {
            files.entry(file.clone()).or_default().add(covered);
        }
    }
    files
}

fn cobertura(paths: &ProjectPaths, text: &str) -> BTreeMap<String, Covered> {
    let class = pattern(r#"(?s)<class\b[^>]*\bfilename="([^"]+)"[^>]*>(.*?)</class>"#);
    let line = pattern(r#"<line\b[^>]*\bhits="([0-9]+)""#);
    let mut files: BTreeMap<String, Covered> = BTreeMap::new();
    for found in class.captures_iter(text) {
        let covered = files.entry(paths.relative(&found[1])).or_default();
        for hits in line.captures_iter(&found[2]) {
            covered.add(Covered { hit: u64::from(hits[1].parse::<u64>().unwrap_or(0) > 0), total: 1 });
        }
    }
    files
}

fn jacoco(text: &str) -> BTreeMap<String, Covered> {
    let package = pattern(r#"(?s)<package\b[^>]*\bname="([^"]*)"[^>]*>(.*?)</package>"#);
    let source = pattern(r#"(?s)<sourcefile\b[^>]*\bname="([^"]+)"[^>]*>(.*?)</sourcefile>"#);
    let counter = pattern(r#"<counter\b[^>]*\btype="LINE"[^>]*\bmissed="([0-9]+)"[^>]*\bcovered="([0-9]+)""#);
    let mut files = BTreeMap::new();
    for package in package.captures_iter(text) {
        for source in source.captures_iter(&package[2]) {
            let Some(lines) = counter.captures(&source[2]) else { continue };
            let (missed, hit): (u64, u64) = (lines[1].parse().unwrap_or(0), lines[2].parse().unwrap_or(0));
            let file = format!("{}/{}", &package[1], &source[1]).trim_start_matches('/').to_string();
            files.insert(file, Covered { hit, total: missed + hit });
        }
    }
    files
}

fn pattern(p: &str) -> Regex {
    Regex::new(p).expect("カバレッジの正規表現は正しい")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_is_compared_with_all_units_so_far() {
        let of = |format: &str, unit: &str| Coverage { format: format.into(), unit: unit.into(), ..Coverage::default() };
        let mut merged = of("a", "statements");
        for next in [of("b", "statements"), of("c", "lines"), of("d", "lines")] {
            merged.merge(next);
        }
        assert_eq!((merged.format.as_str(), merged.unit.as_str()), ("a+b+c+d", "statements+lines+lines"));
    }
}
