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

/// コードとして読むファイルの拡張子（文字列とコメントの書き方で 3 つに分ける）。
const C_LIKE: &[&str] = &["go", "rs", "js", "mjs", "cjs", "ts", "jsx", "tsx", "java", "kt", "kts", "cs", "swift", "c", "h", "cc", "cpp", "hpp", "php", "dart", "scala", "vue", "svelte"];
const HASH: &[&str] = &["py", "rb", "sh", "bash", "ps1"];
const MARKUP: &[&str] = &["html", "htm"];

fn ext(rel: &str) -> &str {
    rel.rsplit_once('.').map_or("", |(_, e)| e)
}

/// コードのファイルか（拡張子で決める）。
pub fn is_code(rel: &str) -> bool {
    let e = ext(rel);
    C_LIKE.contains(&e) || HASH.contains(&e) || MARKUP.contains(&e)
}

/// テストのファイルか（テストの中の文は、直した文言に合わせて AI が直すので、探す先に入れない）。
fn is_test(rel: &str) -> bool {
    let name = crate::util::base(rel);
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    stem.ends_with("_test") || stem.ends_with(".test") || stem.ends_with(".spec") || stem.starts_with("test_") || stem.ends_with("Test") || stem.ends_with("Tests")
        || rel.split('/').any(|d| matches!(d, "test" | "tests" | "testdata" | "__tests__" | "spec"))
}

/// 既定で見るコード：利用者に見える文（文字列）を書くところ。テスト・依存・作ったもの・sdh の置き場は見ない。
pub fn code_targets(root: &Path) -> Vec<String> {
    let skip = |d: &str| {
        let name = d.rsplit('/').next().unwrap_or(d);
        name.starts_with('.') || matches!(name, "node_modules" | "vendor" | "target" | "dist" | "build" | "out" | "bin" | "obj" | "demo" | "docs" | "testdata" | "__pycache__")
    };
    let mut all = vec![];
    crate::util::walk_files(root, &skip, &mut all);
    all.into_iter().filter(|r| is_code(r) && !is_test(r)).collect()
}

/// コードから、文字列（HTML なら本文）だけを残し、ほかを空白にした文を返す（行の数は変えない）。
/// コメントは開発者向けなので見ない。簡単な字句の読み方で、言語の細かい書き方（Rust の生文字列など）は近似する。
pub fn code_strings(rel: &str, text: &str) -> String {
    let e = ext(rel);
    let mut out = String::with_capacity(text.len());
    let blank = |c: char, out: &mut String| out.push(if c == '\n' { '\n' } else { ' ' });
    let cs: Vec<char> = text.chars().collect();
    let mut i = 0;
    if MARKUP.contains(&e) {
        // タグ・script・style の中は空白にし、本文だけを残す
        let mut skip_until: Option<&str> = None;
        while i < cs.len() {
            if let Some(end) = skip_until {
                let rest: String = cs[i..(i + end.len()).min(cs.len())].iter().collect();
                if rest.eq_ignore_ascii_case(end) {
                    skip_until = None;
                }
                blank(cs[i], &mut out);
                i += 1;
                continue;
            }
            if cs[i] == '<' {
                let head: String = cs[i..(i + 7).min(cs.len())].iter().collect::<String>().to_ascii_lowercase();
                if head.starts_with("<script") {
                    skip_until = Some("</script>");
                } else if head.starts_with("<style") {
                    skip_until = Some("</style>");
                }
                while i < cs.len() && cs[i] != '>' {
                    blank(cs[i], &mut out);
                    i += 1;
                }
                if i < cs.len() {
                    out.push(' ');
                    i += 1;
                }
                continue;
            }
            out.push(cs[i]);
            i += 1;
        }
        return out;
    }
    let hash = HASH.contains(&e);
    let rust = e == "rs";
    while i < cs.len() {
        let c = cs[i];
        let next = cs.get(i + 1).copied();
        // コメント
        if (!hash && c == '/' && next == Some('/')) || (hash && c == '#') {
            while i < cs.len() && cs[i] != '\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        if !hash && c == '/' && next == Some('*') {
            while i < cs.len() && !(cs[i] == '*' && cs.get(i + 1) == Some(&'/')) {
                blank(cs[i], &mut out);
                i += 1;
            }
            for _ in 0..2.min(cs.len() - i) {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        // Rust の文字リテラル（'"'・'\''・'\n' など）と、ライフタイム（'a）：文字列の始まりと取り違えないよう、そのまま空白にする
        if rust && c == '\'' {
            let len = if next == Some('\\') { cs[i + 2..].iter().take(10).position(|&x| x == '\'').map(|p| p + 3) } else if cs.get(i + 2) == Some(&'\'') { Some(3) } else { None };
            let n = len.unwrap_or(1);
            for k in 0..n.min(cs.len() - i) {
                blank(cs[i + k], &mut out);
            }
            i += n;
            continue;
        }
        // 文字列
        let quote = c == '"' || c == '`' || (c == '\'' && !rust);
        if quote {
            out.push(' ');
            i += 1;
            while i < cs.len() && cs[i] != c {
                if cs[i] == '\\' && c != '`' && i + 1 < cs.len() {
                    // \n などのエスケープは、文の区切りとして空白にする（行は変えない）
                    out.push(' ');
                    blank(cs[i + 1], &mut out);
                    i += 2;
                    continue;
                }
                out.push(cs[i]);
                i += 1;
            }
            if i < cs.len() {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        blank(c, &mut out);
        i += 1;
    }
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

    // 比喩は見つけ、文字どおりの語・定着した用語は残す
    #[test]
    fn scan_finds_metaphors() {
        let d = builtin();
        let found = |t: &str| scan(&d, t).into_iter().map(|h| h.found).collect::<Vec<_>>();
        assert_eq!(found("業務の境界が溶ける。言葉が揺れる。用語の揺れ。仕様がピンぼけ。"), vec!["溶け", "揺れる", "の揺れ", "ピンぼけ"]);
        assert!(found("腐敗防止層。地震の揺れ。").is_empty(), "{:?}", found("腐敗防止層。地震の揺れ。"));
    }

    // sdh の文書・skill・エージェント・プログラムの文に、やめた比喩の用語が戻っていないこと（辞書とその説明は除く）
    #[test]
    fn no_retired_metaphors() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = vec!["README.md".to_string()];
        for d in ["docs", "skills", "agents", "src", "templates"] {
            let mut v = vec![];
            crate::util::walk_files(&root.join(d), &|_| false, &mut v);
            files.extend(v.into_iter().map(|f| format!("{d}/{f}")));
        }
        assert!(files.len() > 50, "{}", files.len());
        for f in files.iter().filter(|f| !["docs/07-wording.md", "src/wording.yaml", "src/wording.rs"].contains(&f.as_str())) {
            let Ok(s) = std::fs::read_to_string(root.join(f)) else { continue };
            // 使わない言い方の例を挙げる行は除く
            let s: String = s.lines().filter(|l| !l.starts_with("- 比喩は使わず、")).collect::<Vec<_>>().join("\n");
            for w in ["溶け", "揺れ", "揺ら", "ピンぼけ", "北極星", "望遠鏡", "視野", "物差し", "土台", "指紋", "楽な道"] {
                assert!(!s.contains(w), "{f} に比喩の「{w}」があります");
            }
        }
    }

    // コードは、文字列（HTML なら本文）だけを見る。コメント・テストのファイルは見ない。行の番号は変えない。
    #[test]
    fn code_strings_only() {
        let d = builtin();
        let go = "package a\n// 写すのはコメント\nfunc f() string {\n\treturn \"ほかの PC へ写しました\" + `版を入れ替えます`\n}\n/* 届く */\nvar r = '写した'\n";
        let got: Vec<(usize, String)> = scan(&d, &code_strings("a.go", go)).into_iter().map(|h| (h.line, h.found)).collect();
        assert_eq!(got.iter().map(|(l, _)| *l).collect::<Vec<_>>(), vec![4, 4, 4, 7], "{got:?}");
        assert!(got.iter().all(|(_, f)| f != "届く"), "{got:?}");
        let rs = "let a = 'x; // 版\nlet b = \"中身を足す\";\nlet q = '\"'; // 写す\nlet e = '\\''; let s = \"版\";\n";
        assert_eq!(scan(&d, &code_strings("a.rs", rs)).into_iter().map(|h| h.line).collect::<Vec<_>>(), vec![2, 2, 4]);
        let py = "# 写す\nprint('版を足した')\n";
        assert_eq!(scan(&d, &code_strings("a.py", py)).len(), 2);
        let html = "<p title=\"写す\">版を入れ替える</p><script>var x='写す'</script>";
        assert_eq!(scan(&d, &code_strings("a.html", html)).into_iter().map(|h| h.found).collect::<Vec<_>>(), vec!["版", "入れ替"]);
        assert!(is_test("internal/a/b_test.go") && is_test("src/x.spec.ts") && is_test("tests/t.py") && !is_test("internal/a/b.go"));
        assert!(is_code("a/b.go") && !is_code("a/b.yaml"));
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
