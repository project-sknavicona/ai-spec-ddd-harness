//! 言い換えの辞書：技術用語として一般的な表記（カタカナ・英語）があるのに、無理に和語にした言い方を見つける。
//!
//! 辞書は sdh に組み込み（src/wording.yaml）。案件は .sdh/wording.yaml で語を足したり（words）、
//! 組み込みの語を外したり（allow）できる。見つけるだけで、直さない（文脈で言い換えが変わるため、直すのは AI と人）。
//! 判定には使わない（sdh check の結果は変えない）。

use std::path::Path;

use crate::util::{glob, join};

pub const FORMAT: &str = "sdh/wording@1";
/// 案件の辞書の置き場所。
pub const PROJECT_FILE: &str = ".sdh/wording.yaml";
const BUILTIN: &str = include_str!("wording.yaml");

/// 辞書の 1 語。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Word {
    /// 使わない言い方（活用した形も並べる）
    pub avoid: Vec<String>,
    /// 使う言い方
    pub r#use: String,
    /// 使い分け
    pub note: String,
    /// avoid を含んでいても正しい語
    pub except: Vec<String>,
}
crate::yaml_struct!(Word { avoid: Vec<String> = "avoid", r#use: String = "use", note: String = "note", except: Vec<String> = "except" });

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dictionary {
    pub format: String,
    pub words: Vec<Word>,
    /// 組み込みの辞書から外す語（avoid のどれかと同じなら、その語を外す）
    pub allow: Vec<String>,
}
crate::yaml_struct!(Dictionary { format: String = "format", words: Vec<Word> = "words", allow: Vec<String> = "allow" });

/// 組み込みの辞書。
pub fn builtin() -> Dictionary {
    crate::yaml::from_str(BUILTIN).expect("組み込みの言い換えの辞書")
}

/// 組み込みの辞書に、案件の辞書（あれば）を重ねたもの。
pub fn load(root: &Path) -> Result<Dictionary, String> {
    let mut d = builtin();
    let p = join(root, PROJECT_FILE);
    if let Ok(src) = std::fs::read_to_string(&p) {
        let mine: Dictionary = crate::yaml::from_str(&src).map_err(|e| format!("{PROJECT_FILE} を読めません: {e}"))?;
        if mine.format != FORMAT {
            return Err(format!("{PROJECT_FILE} の format は {FORMAT} です"));
        }
        d.words.retain(|w| !w.avoid.iter().any(|a| mine.allow.contains(a)));
        d.words.extend(mine.words);
    }
    Ok(d)
}

/// 見つけた 1 か所。
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// 行（1 から）
    pub line: usize,
    /// 見つけた言い方
    pub found: String,
    pub r#use: String,
    pub note: String,
}

/// 文の中から、辞書の言い方を探す（同じ位置では、長い言い方を先に当てる。except の語の中のものは除く）。
pub fn scan(d: &Dictionary, text: &str) -> Vec<Hit> {
    let mut forms: Vec<(&str, &Word)> = d.words.iter().flat_map(|w| w.avoid.iter().map(move |a| (a.as_str(), w))).filter(|(a, _)| !a.is_empty()).collect();
    forms.sort_by_key(|(a, _)| std::cmp::Reverse(a.chars().count()));
    let mut out = vec![];
    for (n, line) in text.lines().enumerate() {
        let mut i = 0;
        while i < line.len() {
            let rest = &line[i..];
            let hit = forms.iter().find(|(a, w)| {
                rest.starts_with(*a)
                    && !w.except.iter().any(|e| {
                        // except の語が、この位置を含んで現れているか
                        let lo = i.saturating_sub(e.len());
                        let win = &line[floor(line, lo)..ceil(line, (i + e.len()).min(line.len()))];
                        win.match_indices(e.as_str()).any(|(k, _)| {
                            let at = floor(line, lo) + k;
                            at <= i && i < at + e.len()
                        })
                    })
            });
            match hit {
                Some((a, w)) => {
                    out.push(Hit { line: n + 1, found: a.to_string(), r#use: w.r#use.clone(), note: w.note.clone() });
                    i += a.len();
                }
                None => i += rest.chars().next().map_or(1, char::len_utf8),
            }
        }
    }
    out
}

fn floor(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn ceil(s: &str, mut i: usize) -> usize {
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

/// 見つけた所を、1 行ずつの文にする（file:line: 「言い方」→ 言い換え（使い分け））。
pub fn lines(file: &str, hits: &[Hit]) -> Vec<String> {
    hits.iter().map(|h| format!("{file}:{}: 「{}」→ {}{}", h.line, h.found, h.r#use, if h.note.is_empty() { String::new() } else { format!("（{}）", h.note) })).collect()
}

/// 既定で見るファイル：人が読む文を書くところ（ストーリー・仕様・AI の領域の文・デモの台本・解説の台本）。
pub fn default_targets(root: &Path) -> Vec<String> {
    let mut out = vec![];
    for pat in ["spec/stories/*.yaml", "spec/*.yaml", "spec/*/*.yaml", "spec/*/*/*.yaml", "spec/detail/*.md", "demo/*.yaml", ".sdh/explain/*.yaml"] {
        out.extend(glob(root, pat));
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_loads() {
        let d = builtin();
        assert_eq!(d.format, FORMAT);
        assert!(d.words.len() >= 40, "{}", d.words.len());
        assert!(d.words.iter().all(|w| !w.avoid.is_empty() && !w.r#use.is_empty()));
    }

    // 長い言い方を先に当て、except の語の中のものは除く。行の番号も返す。
    #[test]
    fn scan_finds_forced_wago() {
        let d = builtin();
        let h = scan(&d, "設定ファイルを写した。\n写し漏れが無い。関係の矢印と、版の印。");
        let got: Vec<(usize, &str, &str)> = h.iter().map(|x| (x.line, x.found.as_str(), x.r#use.as_str())).collect();
        assert_eq!(got, vec![(1, "写し", "コピーする"), (2, "写し漏れ", "コピー忘れ"), (2, "版", "バージョン"), (2, "印", "マーカー・フラグ・目印（検査の出すものなら指摘）")]);
        assert!(scan(&d, "足し算と、矢印と、出版").is_empty());
        // yomiyasu・natural-japanese の知見：直訳語の型と翻訳調。定着した言い方は残す
        let found = |t: &str| scan(&d, t).into_iter().map(|h| h.found).collect::<Vec<_>>();
        assert_eq!(found("本流の枝から、再送ジョブが拾う。することができる。"), vec!["本流の枝", "が拾う", "することができる"]);
        assert!(found("テストが通る。キャッシュが効く。第 2 版。回帰テスト。").is_empty(), "{:?}", found("テストが通る。キャッシュが効く。第 2 版。回帰テスト。"));
    }

    // 案件の辞書：語を足し、allow の語を外す。
    #[test]
    fn project_dictionary() {
        let td = crate::check::TempDir::new("sdh-wording-").unwrap();
        std::fs::create_dir_all(td.path().join(".sdh")).unwrap();
        std::fs::write(td.path().join(PROJECT_FILE), "format: sdh/wording@1\nallow: [版]\nwords:\n  - { avoid: [合鍵], use: アクセスキー }\n").unwrap();
        let d = load(td.path()).unwrap();
        let h = scan(&d, "版と合鍵");
        assert_eq!(h.iter().map(|x| x.found.as_str()).collect::<Vec<_>>(), vec!["合鍵"]);
    }
}
