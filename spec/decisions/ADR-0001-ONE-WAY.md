---
format: sdh/decision@1
id: ADR-0001-ONE-WAY
title: コンテキストの依存を一方向にし、循環を作らない
relates_to: [CONTEXT-BOUNDARY, foundation, specification, observation, attestation, verdict, confirmation, gate, showcase, procedure]
rejected:
  - { option: 判定と審査・承認を両方向の関係で結ぶ, reason: 両方向の関係は、どちら向きの依存も境界の検査で違反にならない。書き直す前と同じ循環が、違反として出ないまま残る }
  - { option: 判定と審査・承認を 1 つのコンテキストにまとめる, reason: 検査の規則と、確認の手続きは変わる理由が違う。まとめると、合議のルールを変えたときに検査のコードまで影響を調べることになる }
  - { option: 今のモジュールを変えずに、フォルダーだけを分ける, reason: 循環が残るので、ストーリーの困りごとが解けない }
---
# ADR-0001-ONE-WAY コンテキストの依存を一方向にし、循環を作らない

- 日付：2026-12-24

## 背景

書き直す前の 0.9.19 では、check・decision・fact・law・published・signoff・spec・telescope・visual の 9 モジュールと、cli・serve・show・voice の 4 モジュールが、それぞれ循環して互いに依存していた。ストーリー STORY-0001 の「変更すると別の所が壊れる」の原因の 1 つと考えた。

## 選んだもの

コンテキストを次の順に並べ、後のものだけが前のものに依存する。procedure は foundation だけに依存する。

foundation → specification → observation → attestation → verdict → confirmation → showcase → gate

前のものが後のものの情報を必要とするときは、前のコンテキストが受け取る形（入力の型かインターフェース）を決め、後のコンテキストがその形に合わせて渡す。対象は、判定が使う次の情報。値を集めて判定を呼ぶ処理は、confirmation の application 層に 1 つだけ置く。

- 審査・承認の状態（有効・失効・まだ）と、前回の確認から変わったファイル
- 工程成果物ごとの確認の方法（審査か承認か）
- 警告の受容
- AI レビューで直さずに残した指摘

次のものは書式の一部なので、specification に置く。後のコンテキストは、これを読むだけにする。

- 組み込みの法則の ID の一覧。判定は、一覧の ID ごとに実装があることをテストで確認する。
- 工程成果物の一覧・入るファイル・前の工程。
- 審査・承認・受容・対処・委任・合議・AI レビュー・見直しの記録と、受領証・資料・デモの保存先。
- 案件のルートフォルダーを探す方法と、外部の仕様書のコピーを更新するワークフローがあるかの確認。

`src/entry/` は、コマンドの引数の振り分けと、コンテキストどうしを接続することだけを行う。

confirmation の結果を資料（showcase）とフック（gate）の形に直す処理は、`src/entry/` ではなく、受け取る側の application 層に置く。`src/entry/` は境界の検査の対象ではなく、そこに置くと依存が検査に出ないため。

- `src/lib.rs` にはモジュールの宣言だけを書き、別名での再公開（`pub use`）をしない。再公開すると、コンテキストをまたぐ依存が境界の検査に出ない。公開するマクロ（`#[macro_export]`）も同じ理由で、foundation のものだけにする。
- どのコンテキストからも `src/entry/` を使わない。
- procedure が使うコマンドの一覧は、引数で受け取る。`src/entry/` の一覧は、テストが渡す。
- 再公開が無いこと、`src/entry/` が使われていないことと、検査範囲から漏れたファイルが無いことを、テストで確認する。

foundation には、業務の規則を置かない。置くのは、YAML・JSON・ハッシュ値・git・ファイル操作（パスの照合と一時フォルダーを含む）・GitHub に固有の処理と、コマンドの引数の読み取り（`--名前 値` の書き方と、誤りの表示）だけで、ほかのコンテキストには依存しない。どのオプションを受け付けるかは、各コンテキストの presentation 層が決める。

基点のファイルは、confirmation の application 層にある、値を集める処理が、判定を呼ぶ前に foundation の git の処理で取り出す。verdict に infrastructure 層は置かない。判定そのもの（verdict の domain 層と application 層）は、git もファイルも読まない。

## 選ばなかったもの

先頭の `rejected` のとおり。

## 結果

- 影響範囲は、関係を下流へたどれば分かる。
- 判定と審査・承認の間に、情報を渡すための型が増える。
