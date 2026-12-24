---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0024-COMPAT, blob: 760e12d41c46ad05c2161a75d9b3e926edd37afd }
  - { id: ADR-0001-ONE-WAY, blob: 91e96958022678c1efdb925f865caa59bcbdfa0e }
---
# 0.9.19 との互換の詳細

## AI が決めたこと

- 0.9.19 の実行ファイルの出力は、あらかじめ記録して `conformance/testdata/baseline/` に置く。テストのたびに実行ファイルを取得すると、ネットワークに接続できない環境で比較できないため。
- 記録に使う実行ファイルは、0.9.19 の `sdh-x86_64-unknown-linux-musl`（SHA-256 は `fc077859ad8758a41b8d93d99e0047c7426aa2672346972d395122d3f7f2a3f7`）にする。
- 適合テストの入力は、一時フォルダーにコピーし、git のリポジトリでない状態で実行する。リポジトリの中で実行すると、このリポジトリの履歴が結果に入るため。
- 0.9.19 で記録した案件（AC-0024-24・AC-0024-25 の入力）は、git のリポジトリごと 1 つのファイルにまとめて置く（`git bundle`）。人の端末でしか記録できない審査・承認は、0.9.19 のコードを使うテストから作る。
- 出力の記録と比較のテストは、環境変数 `VOICEVOX_URL` を設定していない状態で実行する。この変数があると、`demo -h` と `explain -h` の `--url` の説明に「 (default "<URL>")」が付き、環境で出力が変わるため。
- 環境の一覧は `tests/environments.yaml` に置き、`target`・`check`（test か build-only）・`reason` を書く。
- 0.9.19 の動きを変えると決めたときは、変更要求を書き、その違いを「置き換え」の表に理由と一緒に加える。

## 比較するコマンド

| コマンド | 対象 |
|---|---|
| `check --format text`・`json`・`sarif` | 25 の入力すべて。today のある例は `--today` を付ける |
| `observe` | 25 の入力すべて |
| `why --law <法則>` | 25 の入力の expected.json に出る法則ごと |
| `impact <ID>`（text と json） | 25 の入力にある関係・流れ・機能仕様・変更要求の ID ごと |
| `impact --basis <参照先>`（text と json） | 25 の入力にある根拠の `ref` ごとと、どの根拠にも無い「個人情報保護法」 |
| `contract <ファイル>`（text と json） | 25 の入力の `src/` のファイルごと |
| `story`・`story tree`・`story tree --format mermaid` | 25 の入力すべて |
| `external list`（text と json） | 25 の入力すべて |
| `visual verify`・`visual plan`（text と json） | 25 の入力すべて |
| `migrate --dry-run`・`status` | 25 の入力すべて |
| `wording`・`wording --list` | 25 の入力すべて |
| `demo --check --no-voice` | 25 の入力すべてと、製品のデモの台本と 0.9.19 が作った HTML を置いた案件 1 つ |
| `check --base HEAD`・`check --new-only`（text と json） | AC-0024-25 の案件（変更をコミットしていない状態） |
| 引数なしの `new`・`why`・`contract`・`impact`・`external`・`visual`・`hook`・`ci`・`attest`・`panel`・`review`・`resolve`・`accept`・`examine`・`approve`・`restart` | 空のフォルダーで 1 回ずつ（使い方を標準エラーに出し、終了コード 2 になる） |
| `help`・`version`・オプションを読むコマンドの `-h` | 1 回ずつ |

次のコマンドの実行は、この表に入れない。それぞれの機能の受入基準で確認する。

- 審査・承認・受容など、記録を書くコマンドと `delegate`：人の端末でしか実行できないか、記録のファイルを書く。
- `demo`（HTML と音声の作成）・`explain`：ファイルを書くか、サーバーを起動する。
- `attest`・`recheck`：案件のテストを実行するので、結果が実行環境で変わる。
- `ci signoffs`：GitHub Actions のイベントの用意が要る。FEAT-0016-CIRECORD で確認する。
- `init`・引数のある `new`：できたファイルを AC-0024-22 で比較する。

## 置き換え

| 出力の部分 | 置き換える値 | 理由 |
|---|---|---|
| `sdh <バージョン>`、観測者の `@<バージョン>`、記録の `tool_version`、SARIF のツールのバージョン、文の中の sdh のバージョン | `<VERSION>` | 書き直した sdh はバージョンが変わるため |
| 一時フォルダーの絶対パス | `<ROOT>` | 実行するたびに変わるため |
| 時刻（RFC 3339）と、ADR のひな型の日付 | `<TIME>` | 実行した日で変わるため |

## オプションの読み方

- `-名前` と `--名前` は同じ意味になる。値は `=` に続けて書くか、次の引数に書く。真偽のオプションは、名前だけなら真で、値は `=` でだけ書ける（1・t・T・true・TRUE・True・0・f・F・false・FALSE・False）。
- 位置引数の右にもオプションを書ける。`--` の右はすべて位置引数になる。`attest` だけは、最初の位置引数から右を、実行するコマンドとしてそのまま渡す。
- `-` だけの引数は位置引数になる。同じオプションを 2 回書くと、右の値を使う（何回でも書けるオプションは、すべての値を使う）。
- `-h` と `--help` は、そのコマンドの使い方を標準エラーに出し、終了コード 2 になる。
