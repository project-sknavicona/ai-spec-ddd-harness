//! 動く図。マウスを載せると、図の横に説明が出る。番号のボタンで、表示する範囲を切り替える。
//!
//! | 図 | 使うもの |
//! |---|---|
//! | 検査するフォルダー | [`scope`] |
//! | コンテキストと関係 | [`contexts`] |
//! | 流れの帯と、再生 | [`flows`] |
//! | 流れの値の書き方（オブジェクト図） | [`object`] |
//! | 戦術設計（コンテキストごとの数、ドメインモデル図） | [`models`] |
//! | 集約の状態 | [`states`] |
//! | 機能（濃淡図、ユースケース図） | [`features`] |
//! | システム関連図と、全体像 | [`system`] |
//! | テストの合否と、品質の指標 | [`tested`] |
//! | 図の横に出す説明 | [`explained`] |
//! | 説明の読み上げ | [`spoken`] |

pub mod contexts;
pub mod explained;
pub mod features;
pub mod flows;
pub mod models;
pub mod object;
pub mod scope;
pub mod spoken;
pub mod states;
pub mod system;
pub mod tested;

use super::escape::esc;
use crate::showcase::domain::figure_speech::CREDIT;

/// 図の見た目。
pub const FIGURE_CSS: &str = include_str!("figure.css");
/// 図の動き。
pub const FIGURE_JS: &str = include_str!("figure.js");

const HINT: &str = "図の中の箱や矢印に<b>マウスを載せる</b>と、ここに説明が出ます。<b>押す</b>と説明を止め、もう一度押すと外れます。";

/// 動く図の中身。どれも HTML で受け取る。
#[derive(Default)]
pub struct MovingFigure {
    /// 範囲のボタンの名前と、範囲の説明。空なら、ボタンを出さない
    pub layers: Vec<(String, String)>,
    /// 図の上に足すボタンなど
    pub bar: String,
    /// 図そのもの
    pub stage: String,
    /// 何にも触れていないときに、説明の枠に出す文。空なら、どの図にも共通の文
    pub hint: String,
    /// 図の要素のキーと、その説明
    pub notes: Vec<(String, String)>,
    /// 図の動きのデータ
    pub tail: String,
    pub caption: String,
    /// figure に足す属性
    pub attrs: String,
}

impl MovingFigure {
    pub fn html(&self) -> String {
        let notes: String = self.notes.iter().map(|(key, note)| format!("<template data-k=\"{}\">{note}</template>", esc(key))).collect();
        let hint = if self.hint.is_empty() { HINT } else { &self.hint };
        let MovingFigure { stage, tail, caption, attrs, .. } = self;
        format!(
            "<figure class=\"pfig ifig\"{attrs}><div class=\"ibar\">{}</div>{}<div class=\"istage\"><div class=\"ishow\">{stage}</div><aside class=\"ipanel\" aria-live=\"polite\">{hint}</aside></div>{tail}{notes}<figcaption>{caption}</figcaption></figure>",
            self.buttons(),
            self.layer_captions()
        )
    }

    fn buttons(&self) -> String {
        let mut bar = String::new();
        if !self.layers.is_empty() {
            bar.push_str("<span class=\"ibar-l\">表示する範囲：</span><button type=\"button\" class=\"ilay\" data-go=\"0\" aria-pressed=\"true\">すべて</button>");
        }
        for (i, (name, _)) in self.layers.iter().enumerate() {
            let n = i + 1;
            bar.push_str(&format!("<button type=\"button\" class=\"ilay\" data-go=\"{n}\" aria-pressed=\"false\"><b>{n}</b> {}</button>", esc(name)));
        }
        if self.layers.len() > 1 {
            bar.push_str("<button type=\"button\" class=\"itour\">▶ 順に見せる</button>");
        }
        format!(
            "{bar}{}<span class=\"ictl\"><span class=\"icredit\" hidden>音声：{CREDIT}</span><button type=\"button\" class=\"isnd\" aria-pressed=\"true\" title=\"操作したときに短い音を鳴らす\">♪ 音</button><button type=\"button\" class=\"ispk\" aria-pressed=\"false\" title=\"説明を VOICEVOX の声（{CREDIT}）で読み上げる\">◉ 読み上げ</button></span>",
            self.bar
        )
    }

    fn layer_captions(&self) -> String {
        if self.layers.is_empty() {
            return String::new();
        }
        let names: Vec<String> = self.layers.iter().map(|(name, _)| esc(name)).collect();
        let each = self.layers.iter().enumerate().map(|(i, (_, about))| format!("<p class=\"icap\" data-cap=\"{}\" hidden>{about}</p>", i + 1));
        format!(
            "<p class=\"icap\" data-cap=\"0\">{} つの内容を、すべて表示しています（{}）。番号を押すと、その番号までを表示します。</p>{}",
            names.len(),
            names.join("・"),
            each.collect::<String>()
        )
    }
}

/// 動かない図。
pub fn still_figure(content: &str, caption: &str) -> String {
    format!("<figure class=\"pfig\">{content}<figcaption>{caption}</figcaption></figure>")
}
