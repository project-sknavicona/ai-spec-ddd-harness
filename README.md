# ai-spec-ddd-harness（sdh コマンド）設計

このリポジトリは、仕様駆動とドメイン駆動を組み合わせた開発ハーネスの設計文書です。ハーネスとは、AI と人が開発するときに、手順・検査・人の確認（審査と承認）で作業を一定の型にはめる仕組みのことです。設計文書（`docs/`）のほかに、sdh コマンドの実装（`src/`）と、Claude Code のプラグイン（`skills/`・`agents/`・`hooks/`）も、このリポジトリにあります。

用語は、constitution の Stellar System Architecture（以下 SSA。業務の中心を「恒星」、周辺のサービスを「衛星」と見るアーキテクチャの思想）にならい、誰でも分かる天文の語を使います。用語の一覧は [docs/00-terms.md](docs/00-terms.md) にあります。

## 結論

- **作るもの**：Claude Code のプラグイン 1 つと、それが呼ぶ検査用の sdh コマンド（Rust で書く 1 つの実行ファイル、名前は `sdh`）です。SSA でいう**グレートフィルター**（設計と実装が思想から逸れていないかを監視し、問い返す仕組み）を、仕様とコードに対して実装するものです。
- **中心の考え**：仕様もコードも、いったん**観測事実**（構造についての最小の事実。「注文は決済に依存する」のような 1 文）に分けてから検査します。仕様の観測事実と、コードを観測して得た観測事実を同じ形で並べ、法則（判定の規則）で判定します。
- **既存の考え方（spec-ddd-kit）との違い**：次の 4 点を追加します。
  1. **通しのずれの検査**。部品ごとには正しいのに、つなぐと合わない失敗（例：注文・決済・精算で端数の処理が 3 通りあり、1 円ずれる）を、2 者ずつではなく業務の流れの端から端まで通して検査します。
  2. **AI の読み取り（目視）を、出典付きのファイルに固定する**。sdh コマンドは AI を呼ばず、固定したファイルを読んで判定するだけです。同じ入力なら同じ結果になります。
  3. **仕様のピンぼけを警告する**。仕様の書き方が曖昧で実装の選択肢が広く開いているとき、それを警告します。良い実装が選ばれやすくするためです。
  4. **主張の強さを 3 段に分ける**。sdh コマンドが検査したこと、仮定の下で言えること、AI の目視にすぎないこと、を区別して出します。
- **人の役割**：各工程の成果物を確認して次へ進めることと、結果を読むことです。操作は AI が行います。確認の方法は 2 通りです。**審査**は書いた本人でもでき、視野（どこを検査するか）と戦略設計で使います。**承認**は書いた人以外しかできず、それ以降の工程で使います。ただし、案件が決めた条件（変更の中身で決まる）を満たす成果物は、それ以降の工程でも、書いた本人の審査で進められます（一人で通す。AI レビューの記録が要ります）。

## 出発点

設計のもとにした資料は次の 3 つです。

| 資料 | 中身 |
|---|---|
| [docs/references/spec-ddd-kit.md](docs/references/spec-ddd-kit.md) | 仕様駆動＋ドメイン駆動の道具（kit）の骨子（K1〜K5）。仕様が正本、書く・確かめる・承認するの分離、道具での強制、長く保つための決まり、言いすぎない。 |
| [docs/references/aat-sft.md](docs/references/aat-sft.md) | 構造の理論 AAT と、変化の理論 SFT の骨子（A1〜A5、S1〜S4、C1〜C4）。考え方だけを取り入れ、用語は引き継ぎません。 |
| constitution（project-sknavicona/constitution） | 開発の原則（`principles/`）と、SSA の参考資料（`references/stellar-system-architecture.md`）。原則は、この設計より優先します。 |

骨子と原則の各項目を、この設計のどこで実現するかは [docs/01-method.md](docs/01-method.md) の対応表にまとめました。

## 文書の地図

上から順に読むことを前提にしています。後の文書は、前の文書で説明した言葉を使います。

| # | 文書 | 内容 |
|---|---|---|
| 0 | [docs/00-terms.md](docs/00-terms.md) | 用語の一覧 |
| 1 | [docs/01-method.md](docs/01-method.md) | 方法論。なぜこの形にするか、原則、骨子と原則との対応 |
| 2 | [docs/02-spec-format.md](docs/02-spec-format.md) | 仕様の形式。ファイルの置き方と各ファイルの書き方 |
| 3 | [docs/03-facts-and-laws.md](docs/03-facts-and-laws.md) | 観測事実と法則。事実の集め方、法則、通しのずれの検査、判定の出し方 |
| 4 | [docs/04-tool.md](docs/04-tool.md) | sdh コマンド（Rust）の設計。コマンド、審査と承認、出力 |
| 5 | [docs/05-plugin.md](docs/05-plugin.md) | Claude Code プラグインの設計。工程、skill、サブエージェント、フック |
| 6 | [docs/06-open-questions.md](docs/06-open-questions.md) | 未決の事項と、作る順番の案 |

## 導入

マーケットプレイスから入れます。sdh コマンドの実行ファイルはプラグインに入っているので、Rust などの準備は要りません。対応している環境は、Linux（WSL を含む）・Windows・macOS の、それぞれ x86_64 と ARM64（macOS は Intel と Apple シリコン）です。

1. Claude Code で、次の 2 行を実行します。リポジトリは private なので、GitHub でこのリポジトリを読める権限（git の認証）が要ります。

   ```
   /plugin marketplace add project-sknavicona/ai-spec-ddd-harness
   /plugin install sdh@ai-spec-ddd-harness
   ```

2. Claude Code を起動し直します。
3. 審査・承認（`sdh examine`・`sdh approve`）は、人が自分の端末で打つコマンドです。端末で `sdh` を打てるよう、Claude Code で `/sdh:sdh-setup` を 1 回実行します。シェルの設定ファイル（`~/.bashrc`・`~/.zshrc` など）に PATH を追加する 1 行を示すので、了承すると書き込まれます。Windows では、PowerShell・コマンドプロンプトからも打てるよう、ユーザーの環境変数 PATH にも追加します（こちらも了承を得てから）。新しい端末で `sdh --version` と打って、版が出れば済みです。PATH に追加するのは `~/.local/share/sdh/bin` で、ここにある `sdh` はプラグインを更新すると新しい版を指すように書き直されるので、追加し直す必要はありません。
4. 案件のリポジトリで Claude Code を起動し、初めての案件では `/sdh:sdh-field`（工程 1。`sdh init` で `spec/` のひな型を作ってから視野を決める）を、作業の途中の案件では `/sdh:sdh-status`（工程の位置と次にすることを示す）を実行します。

審査・承認の前に中身を読むときは、端末で `sdh explain` を打ちます。サーバーが立ってブラウザーが開き、最初のページ「仕様の全体像」の一覧から全体解説を選ぶと、YAML の中身を図・表に起こした本文と、本文を指しながら音声で読み上げる解説を見られます。解説の台本は、AI に `/sdh:sdh-explain` で頼むと書きます。音声は VOICEVOX で作ります。VOICEVOX が動いていなければ、podman・docker・nerdctl のどれかで公式のコンテナを起動します。それもできなければ、公式の VOICEVOX ENGINE（約 2 GB）をこの PC にダウンロードして動かします（出典と利用規約は [NOTICE.md](NOTICE.md)）。持ち出して読むときは `sdh explain --export`（AI に頼むときは `/sdh:sdh-explain` に「zip にして」）で、全部の解説を音声ごと 1 つの zip に書き出せます。展開して index.html を開けば、サーバーも VOICEVOX も無しで読めます。一覧では、部分集合ごとに、全体解説と、審査・承認で人が決めること（要チェック項目）を別々に開けます。

更新は `/plugin update sdh@ai-spec-ddd-harness` の後、Claude Code を起動し直します。

CI で使うときは、[templates/github/sdh.yml](templates/github/sdh.yml) を案件のリポジトリの `.github/workflows/sdh.yml` に写します。

### sdh コマンドを直す人へ（版の上げ方）

プラグインの `bin/sdh` は、OS と CPU に合う実行ファイルを `libexec/` から選んで動かす入口です。`libexec/` の実行ファイルは、手元でまとめて作ってコミットします（CI は使いません）。

1. `src/` などの変更をコミットし、`Cargo.toml` と `.claude-plugin/plugin.json` の `version` をそろえて上げます。
2. `scripts/build-dist.sh` で、6 つの実行ファイル（Linux・Windows・macOS の、それぞれ x86_64 と ARM64）を 1 台の Linux（WSL を含む）から作ります。要るのは Rust・[cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild)（`cargo install --locked cargo-zigbuild`）・zig（`pip install ziglang` など）です。Mac は要りません。
3. `libexec/` をコミットして push します。`scripts/build-dist.sh --check` で、`libexec/` が今のソースから作ったものかを検査できます。

開発中にこのリポジトリを直接読み込むときは、`cargo build --release` の後、`claude --plugin-dir <このリポジトリのパス>` で起動します。`bin/sdh` は、`target/release/sdh` があればそちらを優先して動かします。
