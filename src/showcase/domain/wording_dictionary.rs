//! 集約 WordingDictionary：使わない言い方と、言い換えの候補の辞書。候補を示すだけで、文は書き換えない（INV-0805-SUGGEST-ONLY）。

use std::cmp::Reverse;

use crate::foundation::domain::yaml_decode::from_str;
use crate::yaml_fields;

/// 案件の辞書のパス。
pub const PROJECT_DICTIONARY: &str = ".sdh/wording.yaml";
const FORMAT: &str = "sdh/wording@1";
const BUILTIN: &str = include_str!("wording.yaml");

/// 辞書の全体。組み込みの辞書と案件の辞書は、同じ形で書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WordingDictionary {
    pub format: String,
    pub words: Vec<WordGroup>,
    /// 組み込みの辞書から除外する語。語群のどれか 1 語を書けば、その語群をすべて除外する
    pub allow: Vec<String>,
}

// 誤りの文に出る名前は、0.9.19 と同じにする
yaml_fields!(WordingDictionary as "Dictionary" { format: "format", words: "words", allow: "allow" });

/// 同じ言い換えになる語のまとまり。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WordGroup {
    /// 使わない言い方。活用した形も並べる
    pub avoid: Vec<String>,
    /// 言い換え
    pub replacement: String,
    /// 使い分け。無ければ空
    pub note: String,
    /// avoid を含んでいても正しい語
    pub except: Vec<String>,
}

yaml_fields!(WordGroup as "Word" { avoid: "avoid", replacement: "use", note: "note", except: "except" });

/// 見つけた 1 か所。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// 行番号（1 から）
    pub line: usize,
    pub found: String,
    /// 言い換えと使い分け
    pub advice: String,
}

impl WordingDictionary {
    /// 組み込みの辞書。
    pub fn builtin() -> WordingDictionary {
        from_str(BUILTIN).expect("組み込みの言い換えの辞書")
    }

    /// 案件の辞書を読んで重ねる。allow は組み込みの語群だけを除外し、words は後ろに加える。
    pub fn with_project(mut self, yaml: &str) -> Result<WordingDictionary, String> {
        let project: WordingDictionary = from_str(yaml).map_err(|e| format!("{PROJECT_DICTIONARY} を読めません: {e}"))?;
        if project.format != FORMAT {
            return Err(format!("{PROJECT_DICTIONARY} の format は {FORMAT} です"));
        }
        self.words.retain(|group| !group.avoid.iter().any(|word| project.allow.contains(word)));
        self.words.extend(project.words);
        Ok(self)
    }

    /// 文を照合する。同じ位置では長い語を選び、見つけた語の中は重ねて調べない。
    pub fn suggestions(&self, text: &str) -> Vec<Suggestion> {
        let mut words: Vec<(&str, &WordGroup)> =
            self.words.iter().flat_map(|group| group.avoid.iter().map(move |word| (word.as_str(), group))).collect();
        words.retain(|(word, _)| !word.is_empty());
        words.sort_by_key(|(word, _)| Reverse(word.chars().count()));
        let mut out = vec![];
        for (index, line) in text.lines().enumerate() {
            let mut at = 0;
            while let Some(c) = line[at..].chars().next() {
                let found = words.iter().find(|(word, group)| line[at..].starts_with(word) && !group.is_exception(line, at));
                if let Some((word, group)) = found {
                    out.push(Suggestion { line: index + 1, found: word.to_string(), advice: group.advice() });
                }
                at += found.map_or(c.len_utf8(), |(word, _)| word.len());
            }
        }
        out
    }
}

impl WordGroup {
    /// 言い換えに、使い分けがあれば括弧で付ける。
    fn advice(&self) -> String {
        if self.note.is_empty() { self.replacement.clone() } else { format!("{}（{}）", self.replacement, self.note) }
    }

    /// 行の at バイト目が、except の語の中にあるか。
    fn is_exception(&self, line: &str, at: usize) -> bool {
        self.except.iter().any(|word| {
            let start = line.floor_char_boundary(at.saturating_sub(word.len()));
            let end = line.ceil_char_boundary(at + word.len());
            line[start..end].match_indices(word.as_str()).any(|(found, _)| (start + found..start + found + word.len()).contains(&at))
        })
    }

    /// 辞書の一覧に出す行。
    pub fn to_line(&self) -> String {
        format!("{} → {}", self.avoid.join("・"), self.advice())
    }
}

impl Suggestion {
    /// 候補の行。file は、見つけたファイルのパス。
    pub fn to_line(&self, file: &str) -> String {
        format!("{file}:{}: 「{}」→ {}", self.line, self.found, self.advice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dictionary(yaml: &str) -> WordingDictionary {
        WordingDictionary::default().with_project(&format!("format: sdh/wording@1\n{yaml}")).unwrap()
    }

    #[test]
    fn builtin_groups_are_complete() {
        let builtin = WordingDictionary::builtin();
        assert_eq!(builtin.format, FORMAT);
        assert!(builtin.words.iter().all(|group| !group.avoid.is_empty() && !group.replacement.is_empty()));
    }

    #[test]
    fn exception_covers_only_its_own_letters() {
        let d = dictionary("words: [{ avoid: [b, bcd], use: x, except: [abc, 日b] }]\n");
        let found = |text: &str| d.suggestions(text).into_iter().map(|s| s.found).collect::<Vec<_>>();
        assert_eq!(found("abc b abcd bcd"), ["b", "bcd"]);
        assert_eq!(found("日b本b"), ["b"]);
    }

    #[test]
    fn allow_does_not_remove_project_words() {
        let base = dictionary("words: [{ avoid: [a, b], use: x }]\n");
        let both = base.with_project("format: sdh/wording@1\nallow: [a]\nwords: [{ avoid: [a], use: y, note: n }]\n").unwrap();
        assert_eq!(both.words.iter().map(WordGroup::to_line).collect::<Vec<_>>(), ["a → y（n）"]);
        assert_eq!(both.suggestions("\nab")[0].to_line("f"), "f:2: 「a」→ y（n）");
    }
}
