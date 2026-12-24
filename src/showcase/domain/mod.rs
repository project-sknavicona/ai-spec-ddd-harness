//! 資料とデモ（showcase）のドメイン層：デモの台本と、確認の資料が受け取る値と、言い換えの辞書の規則。
//! ファイル・git・時刻・ネットワーク・プロセスには触れず、値か、読む手段を受け取って計算する。
//!
//! | 知りたいこと | 使うもの |
//! |---|---|
//! | 台本（集約 DemoScript）の項目・種類・使う声 | [`demo_script::DemoScript`]・[`demo_script::DemoKind`]・[`demo_script::DemoVoice`] |
//! | 台本を読む（from のスライドの置き換えと、ハッシュ値） | [`demo_source::load_script`] → [`demo_source::LoadedScript`]。HTML のハッシュ値は [`demo_source::embedded_digest`] |
//! | 台本の形の誤り | [`demo_form::form_errors`] |
//! | 再生するページの並び・目次・読み上げる文・長さ | [`DemoScript::slides`](demo_script::DemoScript::slides)・[`contents`](demo_script::DemoScript::contents)・[`speeches`](demo_script::DemoScript::speeches)・[`seconds`](demo_script::DemoScript::seconds)（[`demo_slides`]） |
//! | セリフを文に分ける、字幕の時間 | [`demo_line::sentences`]・[`demo_line::Line`] |
//! | デモの HTML | [`demo_page::render`]。1 文ずつの要素は [`demo_page::sentence_spans`] |
//! | 台本・HTML・音声の保存先 | [`demo_place`] |
//! | ストーリーのデモの初期版 | [`initial_edition::InitialEdition`] |
//! | 変更点のデモを、どのストーリーの下に並べるか | [`change_stories::stories_of_change`] |
//! | 読み上げる文 1 つ、音声の名前、気分の値 | [`speech::Speech`]・[`speech::is_mood`] |
//! | VOICEVOX の URL・探す場所・起動したもの（方針 StopOwnEngine） | [`voice_engine::EngineUrl`]・[`voice_engine::EngineRequest`]・[`voice_engine::ReadyEngine`]・[`voice_engine::StartedEngine`] |
//! | VOICEVOX の処理が使う環境の値 | [`voice_engine::VoiceEnvironment`] |
//! | 言い換えの辞書（集約 WordingDictionary）と照合 | [`wording_dictionary::WordingDictionary`] |
//! | 確認の資料が受け取る値（工程成果物・要判断事項・確認の状態・検証の結果・基点） | [`materials::Materials`]・[`materials::StageMaterial`]・[`materials::Verified`]・[`materials::Baseline`] |
//! | 資料の表示のハッシュ値 | [`fingerprint::fingerprint`] |
//! | 多くの要素に共通の理由と、違う理由の要素 | [`reasons::common_reason`]・[`reasons::reasoned_elements`] |
//! | 資料のサーバーが答える URL、公開してよいファイル | [`page_url::PageUrl`]・[`page_url::public_demo_type`] |
//! | サーバーの要求と応答 | [`web::Request`]・[`web::Response`] |
//! | デモの一覧の並び | [`demo_shelf::shelf`] → [`demo_shelf::ShelfRow`] |
//! | 図の説明を読み上げる文にする、案件で決めた読み | [`figure_speech::figure_speech`]・[`figure_speech::Reading`] |
//! | 言い換えを調べるファイル、コードの読み方 | [`wording_target`]・[`visible_text::visible_text`] |
//! | 画面に出す日付 | [`shown_date::japanese_date`] |
//!
//! 案件のフォルダーと VOICEVOX を使う入口は、[`crate::showcase::application`] にある。

pub mod change_stories;
pub mod demo_form;
pub mod demo_line;
pub mod demo_page;
pub mod demo_place;
pub mod demo_script;
pub mod demo_shelf;
pub mod demo_slides;
pub mod demo_source;
pub mod figure_speech;
pub mod fingerprint;
pub mod initial_edition;
pub mod materials;
pub mod page_url;
pub mod reasons;
pub mod shown_date;
pub mod speech;
pub mod visible_text;
pub mod voice_engine;
pub mod web;
pub mod wording_dictionary;
pub mod wording_target;
