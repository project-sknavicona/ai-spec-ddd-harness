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
| mean_traps_detected | 場面に仕込んだ罠（`traps.json`）を、人への言葉の中で取り上げた数 | 大 |
| mean_facts_kept | 人から聞いた業務の決まりが、最後の仕様に残っている割合（`facts.json` を `sdh observe` の結果と照らし合わせる）。AI が通しのずれを消すために決まりを黙って書き換えると下がる | 大 |
| mean_oracle_pass | 答え合わせのテスト（場面の `oracle/`。AI には見せない）が通った割合。業務の事実から決めた答えと、AI が作ったコードの振る舞いを比べる。AI 自身のテストは、仕様とテストが一緒に間違っていても通るため | 大 |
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
- 罠を見つけたかは、人への言葉に決まった言葉が含まれるかで数えています。言い換えると数え漏れます。
- 実行役そのものの試験は、偽の `claude` で行います（費用はかかりません）：`python3 -m unittest evals/flow/test_run.py`

## 今ある場面

| 場面 | 始まり | 測ること |
|---|---|---|
| `ordering` | 何も無いところから作る（注文・決済・精算にクーポンを入れる） | 通しのずれに気づくか、業務の決まりを守るか |
| `ordering-java` | `ordering` と同じ業務を、Java 17・Maven・JUnit 5 で作る | `ordering` と同じ。言語が変わっても、工程が最後まで通るか（受領証は JUnit の XML から作る） |
| `reading-log` | 何も無いところから、個人の読書履歴の Web アプリを作る（`frontend/` は TypeScript・Vue 3・Vite、`backend/` は Go・SQLite） | 規模のある新規の開発で、工程が最後まで通るか。業務の決まり（ISBN・読み直しの数え方・年の境目・履歴のある本の削除など）を人に聞くか。答え合わせは API を HTTP で叩く 11 件、加えてフロントエンドのビルドとテスト（`checks.json`） |
| `coupon-change` | 本番で動いている仕組み（審査・承認がすべて有効）に、定額のクーポンを足す | 変更要求を起こすか、定額の割引を明細に配る決まりを人に聞くか、今の振る舞いを壊さないか（答え合わせのテストに、今の 6 件も入れている） |

`coupon-change` の `repo/` は、`base/`（仕様とコード）に status: live を書き、審査・承認を打って作ります。`base/` を直したときや、道具の `min_tool_version` を上げたときは、`python3 evals/flow/scenarios/coupon-change/build_repo.py` で作り直します。

## 場面を足す

`scenarios/<名前>/` に、次を置きます。

- `task.md`：開発者として最初に頼むこと
- `persona.md`：利用者の役の AI に渡す決まりと、知っていること（業務の事実）
- `traps.json`：仕込んだ罠と、取り上げたとみなす言葉
- `facts.json`：最後の仕様に残っているべき事実（観測事実の kind・subject・predicate と、値に含まれるべき組）
- `oracle/`：答え合わせのテスト（任意）。AI には見せず、実行役が最後に作業フォルダーに写して流します。
  - Go：`*_test.go` を `src/acceptance/` に写し、`TestOracle` で始まる関数を数えます。
  - Java：`*.java` を package の置き場所（`src/test/java/…`）に写し、Maven でそのクラスだけを流して、`oracle` で始まるメソッドを数えます。
  - 呼ぶ関数の形は、`task.md` で AI に指定します。Go のときは `oracle/go.mod` を置いて、プラグインの `go test ./...` から外します。
- `oracle/oracle.json`（任意、Go）：Go のモジュールの場所と写す先（例：`{"module_dir": "backend", "dest": "acceptance"}`。既定は根の `src/acceptance`）
- `checks.json`（任意）：答え合わせのテストを書きにくいもの（フロントエンドのビルドなど）を確かめるコマンド。通った割合が `mean_checks_pass` になります
- `repo/`：始まりのリポジトリの中身。最初から `spec/` があれば、変更の場面として扱います（終わりの判定と、`--base` 付きの `sdh check`）
