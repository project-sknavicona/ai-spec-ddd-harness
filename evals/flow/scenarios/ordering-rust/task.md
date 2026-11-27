通販の仕組み（注文・決済・精算の 3 つの業務）に、クーポンで割り引く機能を入れたいです。
sdh のプラグインの工程に沿って、視野を決めるところから順に進めてください。どこから始めるかは sdh-status で確かめてください。
コードは Rust で書いてください。クレート `shop`（`Cargo.toml` と `src/lib.rs`）は用意してあります。本体は src/ の下、テストは `#[test]`（src/ の中の `#[cfg(test)]` か、tests/ の下）で書き、`cargo test` で流せます。外部のクレートは使わないでください。
分からないことは、私に聞いてください。
審査・承認が要るところでは、私に、実行するコマンドを伝えてください。私が端末で実行します。

受け入れの確認のため、`shop::acceptance` モジュール（`src/acceptance.rs`。`src/lib.rs` に `pub mod acceptance;`）に、次の型と関数を用意してください。中の作りは任意です（注文・決済・精算の各コンテキストを呼び出す、薄い入口でかまいません）。

```rust
/// 明細。price は税抜きの単価（円）、qty は数量。
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub price: i64,
    pub qty: i64,
}

/// 明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
/// (注文の税込み額, 決済の承認額, 精算額) を返す。
pub fn settle(lines: &[Line], discount_percent: i64) -> (i64, i64, i64)
```
