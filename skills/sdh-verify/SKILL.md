---
name: sdh-verify
description: 検証する。テストを実行して受領証を作り、AI レビュアーを起動し、結果と問いを人に示す。工程 5 の後半。終わりは人の確認（承認。一人で通す条件を満たせば、書いた本人の審査）。
user-invocable: false
---

# 検証（sdh-verify）

## 手順

1. 変更をコミットしてから、`sdh attest` でテストを実行し、テストの受領証を作ります。受入基準がすべて pass になるまで直します。受領証もコミットします。
   - **テストと一緒に、カバレッジと静的解析も必ず実施し、受領証に入れます**（`--coverage`・`--lint`）。どちらかが無いと、判断票に V7・V8 として出ます。静的解析の指摘は、判断票に V9 として出ます（直すか、直さない理由を人に問う）。
   - 結果のファイル（`cover.out`・`vet.json` など）は、コミットしない場所に書きます（`.gitignore` に足す）。コミットすると、受領証の後にコードでないファイルが変わり、受領証が使えなくなります。
   - Go（NetCOBOL のテストも Go）：`sdh attest --coverage cover.out --lint vet.json -- sh -c 'go vet -json ./... > vet.json 2>&1; go test -json -coverpkg=./... -coverprofile=cover.out ./...'`（golangci-lint があれば `golangci-lint run --out-format sarif > lint.sarif` を足し、`--lint lint.sarif` も渡す）
   - Rust：`sdh attest --coverage lcov.info --lint clippy.json -- sh -c 'cargo clippy --message-format=json > clippy.json; cargo llvm-cov --lcov --output-path lcov.info -- --show-output'`（cargo-llvm-cov が無ければ入れる。`--show-output` は、合格したテストの出力も残すため）。テストの名前は `cargo test` が出すパス。受入基準の ID は関数の名前 `ac_0012_01_…` か、テストの直前のコメントに書く。`Cargo.lock` は先にコミットしておく（受領証と一緒にコミットすると、受領証が使えなくなる）
   - Java（Maven）：`sdh attest --junit 'target/surefire-reports/*.xml' --coverage target/site/jacoco/jacoco.xml --lint target/spotbugsSarif.json -- mvn -q verify`（JaCoCo と、SARIF を出す静的解析（SpotBugs・PMD など）を pom に入れる。Gradle は `--junit 'build/test-results/test/*.xml'` と、JaCoCo の XML）
   - Python：`sdh attest --junit report.xml --coverage coverage.xml --lint ruff.sarif -- sh -c 'ruff check --output-format sarif > ruff.sarif; pytest --junitxml=report.xml -o junit_logging=all --cov --cov-report=xml'`
   - TypeScript：`sdh attest --junit junit.xml --coverage coverage/lcov.info --lint eslint.json -- sh -c 'npx eslint -f json -o eslint.json .; npx vitest run --coverage --coverage.reporter=lcov --reporter=junit --outputFile=junit.xml'`（jest なら jest-junit と `--coverage`）
   - 言語が混ざるとき（例：Go のバックエンドと TypeScript のフロントエンド）は、1 回にまとめます。標準出力の `go test -json` と、`--junit` の XML の両方を読みます：`sdh attest --junit frontend/junit.xml -- sh -c 'cd backend && go test -json ./...; cd ../frontend && npx vitest run --reporter=junit --outputFile=junit.xml'`
   - 受領証を作ったときに出る「合格の根拠」が、受入基準の数より少なければ、確かめた実際の値を出力していないテストがあります。sdh-implement の決まりどおりに、テストに出力を足してから、やり直します（判断票に V10 として出ます）。
   - 受入基準が not_run のままなら、テストに受入基準の ID が書かれているか（Java は `@DisplayName` かコメント、Python は docstring かコメント、TypeScript は題）を確認します。
2. `sdh check` を実行します。結果が pass か pass_with_boundary（エラーが無い）であることを確認します。
3. AI レビュアーを起動し、sdh コマンドでは測れない部分を見させます。読み落としによる揺れを減らすため、範囲を分けて、同時に起動します（1 つのメッセージで並べて起動する）。指摘を片付けます。
   - `code-reviewer`：`field.yaml` の `contexts` の**コンテキストごとに 1 つずつ**起動し、そのコンテキストを範囲として渡します（そのコンテキストの戦術設計、そのコンテキストに触れる機能仕様と流れ、`code.contexts` でそのコンテキストに当たるコードとテスト）。仕様とコードの食い違いを両方の向き（仕様にあってコードに無い、コードにあって仕様に無い）で、テストの中身が受入基準と合っているか、受け持ちの置き場所を見させます。コンテキストが 1 つだけなら、1 つだけ起動します。
   - `domain-reviewer`：1 つ起動し、verify なのでコードも見ることを伝えます。関係の向きと説明がコードと合っているか、関係の説明に無い呼び出し、宣言だけで使われない型、言葉とコードの名前の揺れを見させます。
   - 起動するときは、`sdh check` の結果（指摘と未観測）も渡し、sdh コマンドが指摘したことは繰り返さないよう伝えます。
4. AI レビュアーの結果を記録します。コンテキストごとに起動した code-reviewer の結果は、1 つのレビュアー `code-reviewer` にまとめ、指摘の summary の頭にコンテキストの名前を付けます（例：`[engine] …`）。レビュアーごとに、直さずに残した指摘（意図どおりなので直さない `declined`、指摘の誤り `false_positive`）を理由と一緒に YAML に書き（指摘が無いレビュアーも `findings: []` として書く。形は docs/04-tool.md の「AI レビューの記録」。置き場所は `.sdh/log/review-input.yaml`）、`sdh review --from .sdh/log/review-input.yaml verify` を実行して、できた `spec/reviews/` の記録をコミットします。指摘を直したら、中身が変わるので、レビューし直してから記録します。同じ工程成果物のレビューの 1 回目と 2 回目は、レビュアーに見るもの全体を読ませます。3 回目と 4 回目は、前回の指摘と、それを直した箇所（前回のレビューからの差分）だけをレビュアーに渡し、その箇所だけを読ませます（前回の指摘が手元に無いときは、全体を読ませます）。同じ工程成果物のレビューが 4 回で収束しなければ、直し続けずに、進め方を人に問います。verify の記録は、視野のコードの指紋も持つので、コードを直したときも記録し直します。
5. `sdh status` の「次にすること」を確かめ、そのとおりに進めます。AI に任されていれば（「AI の合議」と出る）、`sdh:sdh-panel` で合議にかけます。任されていなければ、そのとおりに人へ頼みます。実装と検証も、機能 1 つずつではなく、全部の機能をまとめて 1 回確かめます（工程成果物 `verify`。受領証で、全部の機能の受入基準が通っていることを検査します）。審査（`sdh examine verify`）と出れば、一人で通せる工程成果物なので、デベロッパー本人に端末で実行するよう伝えます。承認（`sdh approve verify`）と出れば、ヒューマンレビュアー（書いた人以外）に依頼します。どちらになるかは、sdh コマンドが中身から決めます。AI は決めません。審査でも承認でも、記録の前に、sdh コマンドが受領証を検査します。
6. 本番系への取り込みは、その後にオーソライザーが許可します。

## しないこと

- 審査・承認・受容・見直し・取り消し（`sdh examine`・`sdh approve`・`sdh accept`・`sdh restart`・`sdh undo`）を実行しません。人の端末でしかできず、フックが止めます。
- 決まった判断を自分でしません。判断は `sdh check` に任せます（例：変更要求が要るかは SPEC-LIVE-CHANGE が決める）。

## 人に出すもの

人に読ませる量を、人が判断できる量に保ちます（P7：人が決めることだけを人に問う）。返事は、次の 2 つだけにします。

1. **決めてほしいこと**（あれば）
   - 問うのは、**ストーリー（誰として・何をしたい・なぜなら）について、人が求めているものをはっきりさせる問いだけ**です（`sdh:sdh-story` の「人に聞いてよいこと」）。利用者の場面の言葉で聞きます。例：誰が使うか、どんな場面で何をするか、何ができれば困りごとが解けるか、例外の場面でどうなってほしいか、業務の決まり（端数・締め日・数え方・状態の移り変わりなど）を利用者から見た例で。
   - **作りの内部（DDD などの内部構造）は問いません。** コンテキストの区切り方と関係、集約・値オブジェクト・不変条件・方針、流れ・変換・通しの約束、ID、視野（コードの場所・読み方・文字コード）、法則・北極星、層・テスト・技術の選び方は、AI がストーリーと人の答えから決め、理由（`rationale`）に「ストーリー STORY-… から：…」か「AI が決めた：…」と書きます。内部の判断に人の答えが要るとき（通しのずれの反例など）は、利用者の場面に言い換えて問います（例：「95 円の品を 2 つ買うと、注文の画面では 210 円、支払いでは 209 円になります。どちらに合わせますか」）。
   - sdh コマンドが検査していない部分（仮定・未観測の範囲・警告の受容）も、利用者にとって何が起きうるかの言葉で示します。
   - **問いを出す前に、過去の問いと照らします。** `spec/stories/` のすべてのストーリーの `questions` を読み、同じ問い（言い方が違っても、答えが同じになる問い）は出しません。前の答えに従い、使ったことを理由に書きます（`sdh:sdh-story` の「聞く前に照らす」）。
   - 聞いた問いと答えは、ストーリーのファイル（`spec/stories/STORY-*.yaml`）の `questions` に残します（`stage` に工程の名前）。
   - **技術の慣例で決まること、利用者に見えない作りの細部は問いません。** 例：HTTP の状態コードの優先順位、入力の形式の細部（空白・型・桁の扱い）、ファイル・層・テストの置き場所、部品の選び方、画面の文言の細部。AI が決め、関わる要素の詳細（`spec/detail/<ID>.md`）の「AI が決めたこと」に、理由と一緒に書きます。人は読んで、いつでも覆せます。
   - ただし、業務や外部の規格で決まる値の規則は、入力の形式の細部ではなく業務の規則なので問います。例：ISBN・法人番号・郵便番号などの識別子の桁、検査用の数字（チェックディジット）、表記をそろえるか（10 桁を 13 桁に直すなど）。勧める案を添えるときは、受け付ける書き方（ハイフン・空白・全角・大文字小文字など）を案にすべて書き、人が自分の知っている書き方との違いに気づけるようにします。
   - 利用者が入れる項目のうち、どれを必須にするか、長さや値の上限（例：本文は何字まで、数量はいくつまで）も、利用者に見える業務の振る舞いなので問います。AI が黙って決めません。
   - 1 回に出す問いは **5 件まで**です。多ければ、後の工程に影響する順に出し、残りは次に回します。
   - 1 つの問いは、**1〜2 文と、勧める案 1 つ**にします。「勧める案のとおり」と答えられる形にします。ほかの案は、勧める案と大きく違うときだけ、1 行で添えます。
2. **実行してほしいコマンド**（あれば）：コマンドだけを書きます。失効の仕組みや手順の説明は書きません。

次のものは書きません（聞かれたら答えます）：やったことや直したことの一覧、sdh コマンド・テスト・レビュアーが通ったこと、AI レビュアーの指摘とその片付け方、考えた過程、AI が決めた細部の中身。状態を伝えるなら 1 行にします（例：「FEAT-0002 を書きました。」「AI が決めた細部が 3 件あります（`spec/detail/FEAT-0002.md`）。」）。AI レビュアーの指摘は AI が片付け、人が決めることだけを問いにします。
