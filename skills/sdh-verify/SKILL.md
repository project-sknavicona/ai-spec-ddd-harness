---
name: sdh-verify
description: 検証する。テストを実行して受領証を作り、AI レビュアーを起動し、結果と問いを人に示す。工程 5 の後半。終わりはヒューマンレビュアーの承認。
---

# 検証（sdh-verify）

## 手順

1. 変更をコミットしてから、`sdh attest` でテストを実行し、テストの受領証を作ります。受入基準がすべて pass になるまで直します。受領証もコミットします。
   - Go（NetCOBOL のテストも Go）：`sdh attest -- go test -json ./...`
   - Rust：`sdh attest -- cargo test`（テストの名前は `cargo test` が出すパス。受入基準の ID は関数の名前 `ac_0012_01_…` か、テストの直前のコメントに書く）。`Cargo.lock` は先にコミットしておく（受領証と一緒にコミットすると、受領証が使えなくなる）
   - Java（Maven）：`sdh attest --junit 'target/surefire-reports/*.xml' -- mvn -q test`（Gradle は `--junit 'build/test-results/test/*.xml' -- gradle test`）
   - Python：`sdh attest --junit report.xml -- pytest --junitxml=report.xml`
   - TypeScript：`sdh attest --junit junit.xml -- npx vitest run --reporter=junit --outputFile=junit.xml`（jest なら jest-junit）
   - 言語が混ざるとき（例：Go のバックエンドと TypeScript のフロントエンド）は、1 回にまとめます。標準出力の `go test -json` と、`--junit` の XML の両方を読みます：`sdh attest --junit frontend/junit.xml -- sh -c 'cd backend && go test -json ./...; cd ../frontend && npx vitest run --reporter=junit --outputFile=junit.xml'`
   - 受入基準が not_run のままなら、テストに受入基準の ID が書かれているか（Java は `@DisplayName` かコメント、Python は docstring かコメント、TypeScript は題）を確かめます。
2. `sdh check` を実行します。結果が pass か pass_with_boundary（エラーが無い）であることを確かめます。
3. `code-reviewer` エージェントを起動し、仕様とコードの食い違い、テストの中身が受入基準と合っているかを見させます（道具では測れない部分）。指摘を片付けます。
4. ヒューマンレビュアーに、`sdh approve verify:<ID>` を端末で実行するよう依頼します。承認の前に、道具が受領証を確かめます。
5. 本番系への取り込みは、その後にオーソライザーが許可します。

## しないこと

- 審査・承認・受容（`sdh examine`・`sdh approve`・`sdh accept`）を実行しません。人の端末でしかできず、フックが止めます。
- 決まった判断を自分でしません。判断は `sdh check` に任せます（例：変更要求が要るかは SPEC-LIVE-CHANGE が決める）。

## 人に出すもの

人に読ませる量を、人が判断できる量に保ちます（P7：人が決めることだけを人に問う）。返事は、次の 2 つだけにします。

1. **決めてほしいこと**（あれば）
   - 問うのは、次のどれかに当たるものだけです。
     - 正解が仕様とコードの外にある：業務の意図、顧客や他社との約束、法令・契約の解釈、業務の決まり（端数・締め日・数え方など）
     - 利用者に見える業務の振る舞いで、正しい案が複数ある：コンテキストの区切り方、集約の切り方、業務の例外の扱い
     - 道具が確かめていないことを引き受ける：仮定、未観測の範囲、警告の受容
     - 物差しを変える：法則・北極星・通しの約束の追加や変更
   - **技術の慣例で決まること、利用者に見えない作りの細部は問いません。** 例：HTTP の状態コードの優先順位、入力の形式の細部（空白・型・桁の扱い）、ファイル・層・テストの置き場所、部品の選び方、画面の文言の細部。AI が決め、関わる要素の詳細（`spec/detail/<ID>.md`）の「AI が決めたこと」に、理由と一緒に書きます。人は読んで、いつでも覆せます。
   - 1 回に出す問いは **5 件まで**です。多ければ、後の工程に響く順に出し、残りは次に回します。
   - 1 つの問いは、**1〜2 文と、勧める案 1 つ**にします。「勧める案のとおり」と答えられる形にします。ほかの案は、勧める案と大きく違うときだけ、1 行で添えます。
2. **実行してほしいコマンド**（あれば）：コマンドだけを書きます。失効の仕組みや手順の説明は書きません。

次のものは書きません（聞かれたら答えます）：やったことや直したことの一覧、道具・テスト・レビュアーが通ったこと、AI レビュアーの指摘とその片付け方、考えた過程、AI が決めた細部の中身。状態を伝えるなら 1 行にします（例：「FEAT-0002 を書きました。」「AI が決めた細部が 3 件あります（`spec/detail/FEAT-0002.md`）。」）。AI レビュアーの指摘は AI が片付け、人が決めることだけを問いにします。
