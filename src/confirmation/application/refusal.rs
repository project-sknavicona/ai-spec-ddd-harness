//! 確認を受け付けない理由。どこに出すかと終了コードは、理由の種類で決まる。

/// 理由の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusalKind {
    /// 使い方の誤りか、実行できない状態。標準エラーに出し、終了コード 2
    Unusable,
    /// 決まりによって、この人・この工程では確認できない。標準エラーに出し、終了コード 1
    NotAllowed,
    /// 確認の前に直すことが残っている。標準出力に出し、終了コード 1
    NotReady,
}

/// 確認を受け付けない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub kind: RefusalKind,
    /// 画面に出す文。最後の改行は含まない
    pub text: String,
}

impl Refusal {
    pub fn unusable(text: impl Into<String>) -> Refusal {
        Refusal { kind: RefusalKind::Unusable, text: text.into() }
    }

    pub fn not_allowed(text: impl Into<String>) -> Refusal {
        Refusal { kind: RefusalKind::NotAllowed, text: text.into() }
    }

    pub fn not_ready(text: impl Into<String>) -> Refusal {
        Refusal { kind: RefusalKind::NotReady, text: text.into() }
    }

    /// 見出しの行の下に、項目を `  - ` で並べる。
    pub fn with_items(self, items: &[String]) -> Refusal {
        let lines: String = items.iter().map(|item| format!("\n  - {item}")).collect();
        Refusal { text: self.text + &lines, ..self }
    }
}
