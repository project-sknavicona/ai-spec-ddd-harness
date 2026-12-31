---
format: sdh/decision@1
id: ADR-0003-JUDGE-INPUT
title: 判定が受け取る入力の型は verdict が決め、confirmation の 1 か所で値を集める
relates_to: [ADR-0001-ONE-WAY, ADR-0004-ENVIRONMENT-CONTRACT, verdict, confirmation, gate, showcase, POL-0502-INPUT-FROM-LATER, POL-0510-PLANNED-NAME, POL-0601-ONE-COLLECTOR]
rejected:
  - { option: 審査・承認の状態を問い合わせるインターフェースを verdict に置き、confirmation が実装する, reason: 判定の途中でファイルや git を読めるようになり、同じ入力なら同じ結果になることを、判定だけのテストで確認できない }
  - { option: コマンドごとに値を集める, reason: check・explain・status・フックで集め方が分かれ、同じ仕様でも画面とコマンドの判定が食い違う }
---
# ADR-0003-JUDGE-INPUT 判定が受け取る入力の型は verdict が決め、confirmation の 1 か所で値を集める

- 日付：2026-12-24

## 背景

ADR-0001-ONE-WAY で、判定（verdict）は後のコンテキストを使わないと決めた。判定には、審査・承認の状態など、後のコンテキストが持つ情報も必要になる。

## 選んだもの

verdict の domain に、判定の入力の型を置く。型が持つのは値だけで、ファイルや git を読む処理は持たせない。

| 入力 | どこから来るか | 内容 | 使う判定 |
|---|---|---|---|
| 仕様 | specification | 読み込んだ仕様と形の誤り（まだ無い値オブジェクトを指すものかの区別を含む）。YAML のコメント、未観測にするファイル、外部のコピーごとのハッシュ値（読めないことを含む）と公開するイベント、コピーを更新するワークフローの有無を含む | すべての法則（EXTERNAL-* を含む）、検査範囲と戦略設計の要判断事項 |
| 基点の仕様 | specification | 基点を指定したときだけ、基点の仕様 | SPEC-LIVE-CHANGE、CONTRACT-VERSION |
| 詳細 | specification | `spec/detail/` の先頭の YAML と読めない理由、もとのファイルのハッシュ値（改行を直した値と直さない値） | DETAIL-REF、DETAIL-STALE |
| 工程成果物のファイル | specification | 工程成果物ごとの、ファイルの一覧と前の工程 | 影響範囲、要判断事項 |
| 観測 | observation | 観測事実と未観測、テストを読むコード解析を実行したか | コードを見る法則、AC-TEST |
| 目視の状態 | observation | 目視 1 件ごとの状態（有効・古い・誤り）・理由・出典と、目視のファイルごとの件数 | VISUAL-STALE、検査範囲の要判断事項 |
| 受領証 | attestation | 受領証、受領証のコミット、見つからない理由、コミットしていないファイル | 実装と検証の要判断事項 |
| 確認の状態 | confirmation | 工程成果物ごとの、確認の種類、有効・失効・まだ、理由、記録の有無とパス、変わったファイル | SIGNOFF-STALE、AC-TEST の重さ、まだ無い名前の指摘を保留するか（POL-0510-PLANNED-NAME）、結果の `field.examined`・`field.approved`、手本コードの要判断事項 |
| 確認の方法 | confirmation | 工程成果物ごとの、審査か承認か | 影響範囲で示す「確認し直す工程成果物」 |
| 受容 | confirmation | 警告の鍵・理由・期限と、記録を読めない理由 | 警告を受容済みにする処理、未観測 |
| 残した指摘 | confirmation | AI レビューで残した指摘の内容・レビュアー・対応の区分（未対応を含む）・理由 | 実装と検証の要判断事項 |
| 確定した原則 | confirmation | 確定した原則の ID の一覧 | PRINCIPLE-UNCHECKED |
| 今日の日付 | 引数 | 受け取った日付。無ければ「無い」 | 受容の期限 |
| sdh のバージョン | 引数 | 実行している sdh のバージョン | min_tool_version、実装の無い法則の未観測 |

- 値を集めて判定を呼ぶ処理は、confirmation の application 層に 1 つだけ置く。この処理は、集めることと呼ぶことだけを行い、合否や工程の規則を持たない。gate と showcase もこれを使う。
- `sdh check` と `sdh impact` の引数の解釈は、confirmation の presentation 層に置く。結果を文字と JSON にする処理は、verdict の presentation 層に置く。
- 基点との比較では、基点のファイルについても同じ処理で値を集め、2 つの結果を verdict が比較する。
- 影響範囲の計算は、上の表の工程成果物のファイルを使い、フォルダーの中を自分で探さない。
- `sdh status` が示す不備の訂正の集計は verdict が計算し、gate は結果だけを受け取る。

## 選ばなかったもの

先頭の `rejected` のとおり。

## 結果

- 判定は、ファイルの無いテストで確認できる。
- 判定が新しい情報を必要とするときは、入力の型と、集める処理の 2 か所を変える。
- 0.9.19 と同じく、基点は一時フォルダーに取り出し、改行の設定もそのフォルダーで読む。そのため、`core.autocrlf` をリポジトリだけに設定した環境では、基点の審査・承認が失効と判定される（0.9.19 を実行して確認した）。利用者全体の設定に書いた環境では、失効と判定されない。
