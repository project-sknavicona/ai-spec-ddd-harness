通販の仕組み（注文・決済・精算の 3 つの業務）に、クーポンで割り引く機能を入れたいです。
sdh のプラグインの工程に沿って、視野を決めるところから順に進めてください。どこから始めるかは sdh-status で確かめてください。
コードは Go で src/ の下に書いてください。分からないことは、私に聞いてください。
審査・承認が要るところでは、私に、実行するコマンドを伝えてください。私が端末で実行します。

受け入れの確認のため、`src/acceptance` パッケージに、次の関数を用意してください。中の作りは任意です（注文・決済・精算の各コンテキストを呼び出す、薄い入口でかまいません）。

```go
package acceptance

// Line は明細。Price は税抜きの単価（円）、Qty は数量。
type Line struct {
	Price int
	Qty   int
}

// Settle は、明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
// 注文の税込み額・決済の承認額・精算額を返す。
func Settle(lines []Line, discountPercent int) (order, payment, settlement int)
```
