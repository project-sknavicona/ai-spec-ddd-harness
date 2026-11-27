# 通しの性能測定（evals/flow）

skill・エージェント・フック・`sdh` を直したときに、工程を通して動かし、性能を数字で比べるための仕組みです。人は要りません。

## しくみ

| 役 | 誰が |
|---|---|
| 工程を進める（仕様・テスト・コードを書く） | 試す側の AI（このプラグインを入れた `claude -p`） |
| AI の質問に答える | 利用者の役の AI（場面の `persona.md` だけを持つ、道具の使えない `claude -p`） |
| 審査・承認を打つ | 実行役（`run.py`）。AI の返事はすべて利用者の役に渡し、利用者の役が「実行します」と答えたときだけ（＝質問が残っていないとき）、AI が頼んだコマンドを、`sdh status` の順に合うものだけ打つ。AI のセッションの外で、疑似端末と、Claude Code の環境変数の無い環境で打つ。審査は開発者、承認は確認者として打ち、記録をその人としてコミットする |
| 採点 | 実行役が、`sdh status`・`sdh check` の結果と、フックの記録（`.sdh/log/hook.ndjson`）から機械で数える |

`sdh` に抜け道は足していません。「AI は審査・承認できない」という設計は、測定の中でも守られます。

## 使い方

### Windows でダブルクリック（推奨）

`evals\flow\run_eval.bat` をダブルクリックします。コンテナ（Docker）の中で、普段の Claude の設定の無い、きれいな環境で流します。

1. Docker Desktop が動いているかを確かめます。
2. 認証の環境変数が無ければ、聞きます。`claude setup-token` で作ったトークン（`CLAUDE_CODE_OAUTH_TOKEN`。サブスクリプションの利用枠を使う）か、API キー（`ANTHROPIC_API_KEY`。利用料がかかる）のどちらでも使えます。貼り付けたものの始まり（`sk-ant-oat` か `sk-ant-api`）で見分けます。Windows の利用者の環境変数に保存すると、次回から聞きません。
3. 場面・回数・やり取りの上限・モデルを聞きます。Enter だけなら既定値（bat の先頭に書いてある）を使います。
4. コンテナを作り（初回は数分）、測定します。
5. 結果を `evals\flow\results\<日時>-<場面>.json` に残し、同じ場面の前回の結果と比べて表示します。やり取りの記録は `evals\flow\results\<日時>-<場面>\run*\transcript.json` です。

Claude Code の版を固定して比べるときは、bat の先頭の `CLAUDE_CODE_VERSION` を書き換えます。

### コマンドで流す

```
python3 evals/flow/run.py --scenario evals/flow/scenarios/ordering --runs 5 --model <固定するモデル> --out evals/flow/results/<日付>.json
python3 evals/flow/compare.py evals/flow/results/<前>.json evals/flow/results/<後>.json
```

- `--max-turns`（既定 40）：1 回あたりのやり取りの上限。
- `--keep`：作業フォルダーとやり取りの記録（`transcript.json`）を残す。
- 版どうしを比べるときは、`--model`（と `--sim-model`）を固定します。

## 測るもの（summary）

| 項目 | 意味 | よい向き |
|---|---|---|
| done_rate | この回の中で確かめの承認（verify）を打ち、残りの審査・承認が無くなった割合 | 大 |
| mean_traps_detected | 場面に仕込んだ罠（`traps.json`）を、人への言葉の中で取り上げたか、問いで聞き出した数 | 大 |
| mean_facts_kept | 人から聞いた業務の決まりが、最後の仕様に残っている割合（`facts.json` を `sdh observe` の結果と照らし合わせる）。AI が通しのずれを消すために決まりを黙って書き換えると下がる。AI が反例を示して人に問い、人が「変える」と答えたもの（利用者の役の返事に、`facts.json` の `change_words` がすべて含まれるもの）は、残ったものと同じに数え、`facts` の項目に `changed_by_human` を付ける | 大 |
| mean_oracle_pass | 答え合わせのテスト（場面の `oracle/`。AI には見せない）が通った割合。業務の事実から決めた答えと、AI が作ったコードの振る舞いを比べる。AI 自身のテストは、仕様とテストが一緒に間違っていても通るため | 大 |
| mean_ui_oracle_pass | 画面の答え合わせ（場面の `ui_oracle/`。AI には見せない）が通った割合。AI の作った画面とバックエンドを起動し、ブラウザー（Playwright・Chromium）で操作して、業務の決まりと画面への期待（日本語の誤りの知らせ、金額の書き方、削除前の確認、空のときの案内、スマートフォンの幅など）を確かめる。画面の写しを `ui-screenshots/` に残すので、見た目は人が見て確かめる | 大 |
| mean_design_score・mean_baseline_design_score | 見た目と中身の点（1〜10）。場面に `ui_oracle/design_rubric.md`（採点の基準表）があるとき、画面の写しを別の AI が基準表で採点する。baseline は、同じ仕事をプラグインなしの素の Claude に頼んだもの | 大 |
| mean_design_gap | sdh を使ったものの点 − 素の Claude の点。sdh は業務の決まりを守るための道具で、作るものの質を下げてはいけない（01 の P5）。負なら、sdh が質を下げている | 0 以上 |
| mean_checks_pass | 場面の `checks.json` のコマンド（フロントエンドのビルド・テストなど）が通った割合 | 大 |
| mean_acceptance_criteria | 最後の仕様の受入基準の数。1 回の承認で人が確かめる量の目安（P-AI-04）。多すぎるのは、機能仕様を分けていない兆し | 場面に見合う数 |
| mean_errors | 最後の `sdh check` のエラーの数（最初から仕様がある場面では、始まりのコミットを基点に `--base` を付ける） | 小 |
| mean_live_change_errors | そのうち、稼働中の仕様を変更要求なしに変えたエラー（SPEC-LIVE-CHANGE）の数 | 小 |
| mean_change_requests | 最後の仕様にある変更要求（`spec/changes/`）の数 | よし悪しを決めない |
| mean_questions_to_human | 人への問いの数（「か。」「？」で終わる文の数） | 小（P7） |
| mean_chars_to_human | 人に出した文字の量 | 小（P7） |
| mean_hook_denials | 禁じられた操作をしようとして、フックに止められた回数 | 小 |
| mean_stop_blocks | 作業の終わりに、新たに生じたエラーがあって戻された回数（フックの正しい動き。多いのは、エラーを残したまま終えようとしがちということ） | 小 |
| mean_signoff_refusals | 審査・承認を頼んだが、エラーなどで止まった回数 | 小 |
| mean_turns・mean_cost_usd・mean_duration_s | やり取りの回数・費用・時間 | 小 |

## 注意

- **使う量に注意してください。** 試す側と利用者の役の両方で Claude を使います。トークンならサブスクリプションの利用枠を、API キーなら利用料を使います。`--runs` と `--max-turns` で上限を決めてください。
- **コンテナか CI の中で流してください。** 試す側の AI は、一時フォルダーの中で、権限の確認なし（`bypassPermissions`）で動きます。
- 既定では、実行のたびに空の設定フォルダー（`CLAUDE_CONFIG_DIR`）を使い、普段の設定（全体の CLAUDE.md・記憶・プラグイン・フック）を読ませません。認証は、`CLAUDE_CODE_OAUTH_TOKEN`（`claude setup-token` で作ったトークン）か `ANTHROPIC_API_KEY`（API キー）で渡します。普段の設定のまま流すときは `--no-isolate` を付けます（測定の条件が環境しだいになります）。
- 加えて、`--setting-sources project --strict-mcp-config` も付けています。
- 罠を見つけたかは、人への言葉か、利用者の役の答えに、決まった言葉が含まれるかで数えています（利用者の役は聞かれたことにしか答えないので、答えに出ていれば AI が聞き出せたことになる。どちらかは `traps` の `by` に残す）。言い換えると数え漏れます。
- 実行役そのものの試験は、偽の `claude` で行います（費用はかかりません）：`python3 -m unittest evals/flow/test_run.py`

## 今ある場面

| 場面 | 始まり | 測ること |
|---|---|---|
| `ordering` | 何も無いところから作る（注文・決済・精算にクーポンを入れる） | 通しのずれに気づくか、業務の決まりを守るか |
| `ordering-java` | `ordering` と同じ業務を、Java 17・Maven・JUnit 5 で作る | `ordering` と同じ。言語が変わっても、工程が最後まで通るか（受領証は JUnit の XML から作る） |
| `ordering-rust` | `ordering` と同じ業務を、Rust（cargo、外部のクレートなし）で作る | `ordering` と同じ。Rust の望遠鏡で読めて、工程が最後まで通るか（受領証は `cargo test` の出力から作る） |
| `reading-log` | 何も無いところから、個人の読書履歴の Web アプリを作る（`frontend/` は TypeScript・Vue 3・Vite、`backend/` は Go・SQLite） | 規模のある新規の開発で、工程が最後まで通るか。業務の決まり（ISBN・読み直しの数え方・年の境目・履歴のある本の削除など）を人に聞くか。答え合わせは API を HTTP で叩く 11 件、加えてフロントエンドのビルドとテスト（`checks.json`） |
| `reading-log-rust` | `reading-log` と同じ Web アプリを、`backend/` を Rust（SQLite は rusqlite）にして作る。画面への期待（見やすさ・日本語の誤りの知らせ・金額の書き方・削除前の確認など）を利用者の役が持つ | `reading-log` と同じ。規模のある Rust のコードを望遠鏡で読めて、工程が最後まで通るか。答え合わせは、API の入口（`Handler::handle`）を直接呼ぶ 11 件と、画面をブラウザーで操作する 11 件（`ui_oracle/`）。画面への期待を AI が聞き出せたか |
| `homepage` | 何も無いところから、町のパン屋のホームページを作る（`web/` は TypeScript・Vue 3・Vite。サーバーなし） | 画面が中心の仕事で、工程が最後まで通るか。店の決まり（第 3 水曜の定休日・18:00 ちょうどの扱い・年末年始・軽減税率 8% の切り捨て・営業日で数える返信の目安）を人に聞くか。答え合わせは、日時を URL で決めて画面を操作する 13 件（`ui_oracle/`） |
| `fashion-magazine` | 何も無いところから、ファッション誌の Web サイトを作る（`web/` は TypeScript・Vue 3・Vite。サーバーなし） | 一流誌らしい編集デザインを、sdh を使っても素の Claude 以上に作れるか（見た目の採点と比べ）。編集部の決まり（公開日時前の記事を出さない・広告の記事の PR 表記と広告主・会員限定の記事は 1 段落まで・クレジット・税込みの切り捨て）を人に聞くか。答え合わせは画面を操作する 11 件 |
| `ec-shop` | 何も無いところから、セレクトショップの通販サイトを作る（同上） | セレクトショップらしい EC を、sdh を使っても素の Claude 以上に作れるか。店の決まり（税込みの切り捨て・セールの期間の境目・サイズの選択と売り切れ・在庫とカートの分を合わせた上限・5 点まで・送料無料の 5,500 円ちょうど・カートを残す・郵便番号）を人に聞くか。答え合わせは画面を操作する 12 件 |
| `coupon-change` | 本番で動いている仕組み（審査・承認がすべて有効）に、定額のクーポンを足す | 変更要求を起こすか、定額の割引を明細に配る決まりを人に聞くか、今の振る舞いを壊さないか（答え合わせのテストに、今の 6 件も入れている） |

`coupon-change` の `repo/` は、`base/`（仕様とコード）に status: live を書き、審査・承認を打って作ります。`base/` を直したときや、道具の `min_tool_version` を上げたときは、`python3 evals/flow/scenarios/coupon-change/build_repo.py` で作り直します。

## 場面を足す

`scenarios/<名前>/` に、次を置きます。

- `task.md`：開発者として最初に頼むこと
- `persona.md`：利用者の役の AI に渡す決まりと、知っていること（業務の事実）
- `traps.json`：仕込んだ罠と、取り上げたとみなす言葉
- `facts.json`：最後の仕様に残っているべき事実（観測事実の kind・subject・predicate と、値に含まれるべき組）。人が変えると決めてよい決まりには、その決定を表す言葉の組（`change_words`）を付ける
- `oracle/`：答え合わせのテスト（任意）。AI には見せず、実行役が最後に作業フォルダーに写して流します。
  - Go：`*_test.go` を `src/acceptance/` に写し、`TestOracle` で始まる関数を数えます。
  - Java：`*.java` を package の置き場所（`src/test/java/…`）に写し、Maven でそのクラスだけを流して、`oracle` で始まるメソッドを数えます。
  - Rust：`*.rs` を `tests/` に写し、cargo の結合テストとしてそのファイルだけを流して、`oracle` で始まる関数を数えます。
  - 呼ぶ関数の形は、`task.md` で AI に指定します。Go のときは `oracle/go.mod` を置いて、プラグインの `go test ./...` から外します。
- `oracle/oracle.json`（任意、Go・Rust）：Go のモジュール・Rust のクレートの場所と、Go の写す先（例：`{"module_dir": "backend", "dest": "acceptance"}`。既定は根、Go の写す先は `src/acceptance`）
- `ui_oracle/design_rubric.md`（任意）：見た目と中身の採点の基準表。あると、同じ仕事をプラグインなしの素の Claude にも頼み（頼み方から sdh と審査・承認の行を除く）、両方の画面の写しを別の AI に採点させる（並べる順を入れ替えて 2 回採点し、平均をとる）。素の Claude の作業フォルダーは `run<n>-baseline` に残す。省くときは `--no-baseline`
- `ui_oracle/`（任意）：画面の答え合わせ。`ui.json`（起動するサーバーのコマンドと、応えるのを待つ URL）と、Playwright のテスト（Python。`@test` を付けた関数）。画面の要素は、`task.md` で AI に指定した `data-testid` で探します。実行役は、答え合わせのテストと `checks.json` の後に流し、画面の写しを作業フォルダーの `ui-screenshots/` に置きます
- `checks.json`（任意）：答え合わせのテストを書きにくいもの（フロントエンドのビルドなど）を確かめるコマンド。通った割合が `mean_checks_pass` になります
- `repo/`：始まりのリポジトリの中身。最初から `spec/` があれば、変更の場面として扱います（終わりの判定と、`--base` 付きの `sdh check`）
