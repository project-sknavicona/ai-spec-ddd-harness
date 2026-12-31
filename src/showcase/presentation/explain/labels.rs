//! 画面に出す言葉：工程・状態・種類の表示名と、短い説明。

use std::collections::BTreeMap;

use super::escape::{code, esc};
use crate::showcase::domain::materials::{ANSWER_OPEN, Materials};
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::vocabulary;
use crate::verdict::domain::confirmed::{SignoffKind, SignoffStatus};
use crate::verdict::domain::decision_point::DecisionKind;

pub fn reader_by(by: &str) -> &str {
    match by {
        "telescope" => "sdh コマンドが構文を解析する（コード解析）",
        "visual" => "AI が読み、結果をファイルに残す（目視）",
        _ => by,
    }
}

pub fn pattern_text(p: &str) -> &str {
    match p {
        "customer-supplier" => "顧客と供給者",
        "conformist" => "上流にそのまま従う",
        "anticorruption-layer" => "腐敗防止層（変換の層を挟む）",
        "open-host-service" => "公開したサービス",
        "published-language" => "公表した言語",
        "shared-kernel" => "共有の核",
        "partnership" => "協力関係",
        "separate-ways" => "別々の道",
        _ => "",
    }
}

pub fn source_text(s: &str) -> &str {
    match s {
        "raw" => "端数処理の前の値から計算し直す",
        "upstream" => "上流で丸めた値を受け取る",
        _ => "",
    }
}

pub fn status_text(s: &str) -> String {
    match s {
        "" => "書いていない（まだ本番で動いていない）".into(),
        "live" => "live（本番で稼働中）".into(),
        "deprecated" => "deprecated（廃止）".into(),
        x => esc(x),
    }
}

/// 検査範囲の法則と流れの書き方の意味（`builtin/*` など）。
pub fn pattern_meaning(p: &str) -> String {
    match p.split_once('/') {
        Some(("builtin", "*")) => "sdh に組み込みの法則すべて".into(),
        Some(("builtin", x)) => format!("sdh に組み込みの法則 {x}"),
        Some(("project", "*")) => "この案件の法則（spec/laws.yaml）すべて".into(),
        Some(("project", x)) => format!("この案件の法則 {x}"),
        _ if p == "FLOW-*" => "戦略設計に書いたすべての流れ".into(),
        _ if p.ends_with('*') => format!("{} で始まるもの", p.trim_end_matches('*')),
        _ => String::new(),
    }
}

/// 層の呼び名に、名前を添える。
pub fn layer_label(layer: &str) -> String {
    let word = layer_word(layer);
    if word == layer { layer.to_string() } else { format!("{word}（{layer}）") }
}

/// 組み込みの法則のうち、コードを検査する主なもの（docs/03 の意味を短くしたもの）。
pub const CODE_LAWS: &[(&str, &str)] = &[
    ("LAYER-DIRECTION", "層の依存の向き（業務の規則の層は、ほかの層に依存しない）"),
    ("CONTEXT-BOUNDARY", "コンテキストの境界（関係を宣言していないコンテキストに依存しない。依存は、関係の受け取る側から渡す側へだけ）"),
    ("CARRIES-TYPE", "別のコンテキストのドメイン層の型は、関係の運ぶ値（carries）にあるものだけを使う"),
    ("MODEL-CODE-NAME", "仕様の集約・値オブジェクトの名前と、コードの型の名前が合う"),
    ("GLOSSARY-CODE-NAME", "用語集の code_name と、コードの型の名前が合う"),
    ("AC-TEST", "受入基準ごとに、それを名前に持つテストがある"),
    ("STATE-UNREACHABLE", "集約の状態の遷移に、到達できない状態や、遷移先の無い状態が無い"),
    ("FLOW-THROUGH", "流れに沿って値をやり取りしても、通しの約束が成り立つ"),
    ("POLESTAR-CLEAN", "手本コードが、これらの法則に違反していない"),
];

/// 集約などのコードの名前に、業務の用語（その名前をコードの名前に持つ言葉）を添える。
pub fn term_of(given: &Materials, name: &str) -> String {
    let t = given.spec.glossary.as_ref().and_then(|g| g.value.terms.iter().find(|t| t.code_name == name)).map(|t| t.term.clone());
    match t {
        Some(t) => format!("{}（{}）", esc(&t), esc(name)),
        None => esc(name),
    }
}

/// 関係が渡す値の名前（業務の用語の表に、その名前をコードの名前に持つ言葉があれば添える）。
pub fn carries_text(given: &Materials, carries: &[String]) -> String {
    let names: BTreeMap<&str, &str> = given.spec.glossary.as_ref().map(|g| g.value.terms.iter().filter(|t| !t.code_name.is_empty()).map(|t| (t.code_name.as_str(), t.term.as_str())).collect()).unwrap_or_default();
    if carries.is_empty() {
        return "―".into();
    }
    // 要判断事項の一覧では業務の用語だけを並べ、多いときは先頭の 5 個のほかを畳む（コードの名前は詳細の表にある）
    let all: Vec<String> = carries.iter().map(|c| match names.get(c.as_str()) { Some(t) => esc(t), None => code(c) }).collect();
    if all.len() <= 5 {
        return all.join("、");
    }
    format!("{}<details class=\"more\"><summary>ほか {} 個</summary>{}</details>", all[..5].join("、"), all.len() - 5, all[5..].join("、"))
}

/// 工程成果物に何が書いてあるか。
pub fn purpose(stage: Stage) -> &'static str {
    match stage {
        Stage::Field => "sdh コマンドが検査するものと、検査の対象外と明記するもの",
        Stage::Strategy => "業務をどのコンテキストに分けるかと、コンテキストどうしの関係",
        Stage::Model => "コンテキストごとの規則",
        Stage::Feature => "機能ごとの要求と、合格の条件",
        Stage::Verify => "機能仕様のとおりに実装して、テストが通ったか",
        Stage::Change => "稼働中の仕様の、何を・なぜ変えるか",
        Stage::Principles => "複数の要望に共通して、何があっても守ること",
    }
}

/// 工程の日本語名。
pub fn stage_title(stage: Stage) -> &'static str {
    match stage {
        Stage::Field => "検査範囲",
        Stage::Strategy => "戦略設計",
        Stage::Model => "戦術設計",
        Stage::Feature => "機能仕様",
        Stage::Verify => "実装と検証",
        Stage::Change => "変更要求",
        Stage::Principles => "原則",
    }
}

/// 工程成果物の日本語名。変更要求は、後ろに ID を付ける。
pub fn bundle_title(name: &BundleName) -> String {
    let title = stage_title(name.stage());
    if name.change().is_empty() { title.to_string() } else { format!("{title} {}", name.change()) }
}

/// 工程のもとからの、確認の種類。一人で通すときの審査は含まない。
pub fn usual_signoff(stage: Stage) -> SignoffKind {
    match stage {
        Stage::Field | Stage::Strategy | Stage::Principles => SignoffKind::Examination,
        Stage::Model | Stage::Feature | Stage::Verify | Stage::Change => SignoffKind::Approval,
    }
}

/// 名前の後ろに「の」を付ける。名前が ID で終わる（例「機能仕様 FEAT-0001」）ときだけ、ID と「の」の間を空ける。
pub fn with_no(name: &str) -> String {
    let sep = if name.chars().last().is_some_and(|c| c.is_ascii_alphanumeric()) { " " } else { "" };
    format!("{name}{sep}の")
}

/// 目視の記録の「何を」を、人が読む言葉にする（英語の軸と述語のままでは意味が取れないため）。
pub fn visual_what(axis: &str, pred: &str) -> String {
    let a = match axis {
        "effect" => "働き",
        "dependency" => "依存",
        "contract" => "約束",
        "structure" => "作り",
        "data" => "データ",
        _ => axis,
    };
    let p = match pred {
        "calls" => "呼ぶ",
        "depends_on" => "依存する",
        "requires" => "求める",
        "provides" => "用意する",
        "reads" => "読む",
        "writes" => "書く",
        "sets" => "設定する",
        "runs" => "動かす",
        "copies" => "コピーする",
        "installs" => "入れる",
        _ => pred,
    };
    format!("{a}：{p}（{axis} {pred}）")
}

/// 規則が見つけたことを、決めずに放っておくと何が起きるか（要判断事項の一覧に出す。人が、なぜそれを決めるのかをつかめるように）。
pub fn if_undecided(rule: &str) -> &'static str {
    match rule {
        "F1" => "そのフォルダーのコードは検査されません。違反があっても、sdh コマンドは何も報告しません。",
        "F2" => "そのコンテキストのコードは検査されないか、検査の結果に出てきません。",
        "F3" => "意図と違うコンテキスト・層のコードとして検査され、違反を見逃すか、違反でないものが違反と出ます。",
        "F4" => "AI の読み取りに誤りがあっても、sdh コマンドでは見つかりません。",
        "F5" => "sdh に組み込みの法則（層の向きなど）での検査が行われません。",
        "F6" => "これらに問題があっても、sdh コマンドは何も報告しません。代わりの確認方法が無ければ、誰も確認しません。",
        "F7" => "検査対象外の欄に書いたルールは、仕様のルールとして検索できず、変えたときにも sdh コマンドは通知しません。",
        "S1" | "S2" => "コンテキストをまたぐ値のずれを、sdh コマンドが検査できません。",
        "S3" => "値の書き方が変わる所で、端数や単位のずれが起きても、その理由が正しいかを誰も確認していません。",
        "S4" => "約束が業務の事情と違っていても、その約束どおりに作られ、テストも通ってしまいます。",
        "S5" => "またがない値のルールが流れとして書かれ、コンテキストの中のルール（不変条件・方針）として探せません。",
        "S6" => "同じ用語を違う意味で使っていることに気付かず、コンテキストの間で取り違えます。",
        "M1" | "R1" => "理由が無いので、後で変えてよいかを判断できません。",
        "M2" | "R4" => "共通の理由では説明できないルールが、理由を確認しないまま残ります。",
        "M3" => "これから書くコードが、意図しない手本と同じになってしまいます。",
        "M4" | "R6" => "共通の理由が誤っていると、それで決めた要素が、まとめて誤ったまま残ります。",
        "F8" => "外部の API が変わったときに、このシステムのどこが動かなくなるかを調べられません。",
        "F9" => "外部の契約が変わったときに、どのコンテキストのコードを直すかを調べられません。",
        "F10" => "OS やコマンドの挙動が変わって動かなくなっても、何を前提にしていたかが分からず、気づけません。",
        "F11" => "前提が今も成り立っているかを確認できず、崩れても気づけません。",
        "R11" => "前提が崩れたときに、どの機能が影響を受けるかを、sdh impact でたどれません。",
        "R10" => "外部の契約が変わったときに、どの機能が影響を受けるかを、sdh impact でたどれません。",
        "S9" => "公開しているものと知らずに変えて、使っている人やプログラムを止めてしまうおそれがあります。",
        "S8" | "R9" => "何のために作ったかが残らないので、あとで機能を追加する・変える・やめるときに、判断の根拠がありません。目的と合わなくなった機能が残り続け、仕様が陳腐化します。",
        "S7" => "コンテキストの分け方や関係の向きが業務と合っていないと、用語の意味が混ざったまま、それに合わせたコードが検査を通ります。",
        "M5" | "R8" => "共通の理由でまとめて決めた要素の補足に書かれた別の決定は、1 件ずつ確認しないと、誰も確認しないまま承認されます。",
        "R7" => "広い権限や秘密の扱いを含む要求が、まとめて決めた要求の中にあるため、1 件ずつ確認しないと、誰も見ないまま承認されます。",
        "V6" => "合否が、どのコードで、いつ、どこで作られた結果かを確認できません。",
        "R2" => "その要求はテストで確認できず、実装が要求どおりかが分からないまま残ります。",
        "R3" => "その流れは、機能仕様の承認で確認し直されません。機能が関わっているなら、書き漏れです。",
        "R5" => "あとで仕様を変えたときに、この要求が影響を受けるかを、sdh impact でたどれません。",
        "V1" => "テストが通ったかを確認できません。",
        "V2" | "V5" => "どのコードでテストしたかが定まらず、合否を信用できません。",
        "V3" => "合格していない受入基準の振る舞いは、要求どおりかが分かりません。",
        "V4" => "直さない理由が誤っていると、仕様とコードの食い違いが残ります。",
        "V7" => "テストでコードのどこが実行され、どこが実行されていないかが分からないので、テストの足りない所を見つけられません。",
        "V8" => "コードを読めば分かる誤り（使っていない値・確認していないエラー・危うい書き方）が、誰も見ないまま残ります。",
        "V9" => "指摘された書き方が、そのまま本番のコードに残ります。",
        "V10" => "何を確認して合格としたかが残らないので、テストが受入基準どおりに確認しているかを、人が確認できません。",
        "C1" => "これまでの合否が変わります。見直す工程を確認しないと、古い前提が残ります。",
        "C2" => "影響が無いとは言えない部分が、確認しないまま残ります。",
        "C3" => "いま使っている利用者やほかのシステムが、動かなくなるおそれがあります。",
        "C4" => "なぜ変えるのかが分類されず、仕様を決める方法を見直すための情報が残りません。",
        _ => "",
    }
}

/// 人が決める理由の種類の、画面での呼び名。
pub fn kind_label(kind: DecisionKind) -> &'static str {
    match kind {
        DecisionKind::Outside => "正解が仕様とコードの外にある",
        DecisionKind::Choice => "正しい案が複数あって、選ぶ",
        DecisionKind::Unobserved => "sdh コマンドが検査していない部分を、人が判断する",
        DecisionKind::Criterion => "合否の判定基準を決める・変える",
    }
}

/// 受入基準の結果の読み方。
pub fn result_label(r: &str) -> &'static str {
    match r {
        "pass" => "合格",
        "fail" => "不合格",
        "not_run" => "未実行",
        "skip" => "飛ばした",
        _ => "結果なし",
    }
}

/// AI レビューの指摘への対応の読み方。
pub fn answer_label(r: &str) -> &str {
    match r {
        ANSWER_OPEN => "まだ対処していない",
        "declined" => "意図どおりなので直さない",
        "false_positive" => "指摘の誤り",
        x => x,
    }
}

/// 原因の種類の、人が読む形（閉じた語彙に無い値は、そのまま出す）。
pub fn cause_label(cause: &str) -> String {
    match cause {
        vocabulary::CAUSE_ENVIRONMENT => "environment（環境の変化）".into(),
        vocabulary::CAUSE_LEARNING => "learning（学習）".into(),
        vocabulary::CAUSE_CORRECTION => "correction（初期の要求定義の不備の訂正）".into(),
        x => x.to_string(),
    }
}

/// 「ずれ」と「許容差」の説明（通しの約束の表の前に置く）。
pub const DRIFT_NOTE: &str = "<b>ずれ</b>とは、流れの始めのコンテキストが渡した値と、終わりのコンテキストが受け取った値の違いです。たとえば、始めに 1,000 円だった金額が、途中の端数処理のせいで終わりに 999 円になっていれば、ずれは 1 円です。<b>許容差</b>は、このずれをどこまで認めるかの上限です。0 は、始めと終わりの値が必ず一致しなければならないという意味です。";

/// 層の、役割での呼び名。よく使う名前だけで、ほかは名前のまま。
pub fn layer_word(layer: &str) -> &str {
    match layer {
        "domain" => "業務の規則",
        "application" => "手順",
        "infrastructure" => "外とのやり取り",
        "presentation" => "表示・エントリーポイント",
        _ => layer,
    }
}

/// 確認の状態の札。色だけでなく、記号と文でも分かるようにする。
pub fn signoff_tag(signoff: SignoffKind, status: SignoffStatus) -> String {
    let how = signoff.text();
    let (class, word, about) = match status {
        SignoffStatus::Valid => ("valid", format!("✓ {how}済み"), "記録した後に、内容は変わっていません（有効）"),
        SignoffStatus::Stale => ("stale", format!("！ 再{how}が必要"), "記録した後に内容が変わったか、前の工程の確認が済んでいません（失効）"),
        SignoffStatus::Missing => ("none", format!("○ 未{how}"), "まだ記録がありません"),
    };
    format!("<span class=\"sg {class}\" title=\"{about}\">{word}</span>")
}
