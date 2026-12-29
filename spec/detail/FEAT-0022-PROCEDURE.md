---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0022-PROCEDURE, blob: 7cf2b35ed02a1f7b1d99762827b1dd4d55c481d6 }
---
# FEAT-0022-PROCEDURE の詳細

## AI が決めたこと

- **検査のしかた**：文書の検査は procedure の domain 層に置き、`tests/acceptance/` から呼び出す。利用者向けのコマンドは増やさない。検査対象は README.md・docs/ の .md・skills/ の SKILL.md・agents/ の .md の 41 件（0.9.19 にあった 40 件と、後で追加した skills/sdh-migrate/SKILL.md）。
- **コマンドの読み取り**：インラインコードとコードブロックの中で、行の先頭か `;`・`&&`・`|`・`(` の右にある `sdh` を探し、続く語をコマンドの名前とする。`<` で始まる語、数字で始まる語、引用符の中の文字列は読まない。`sdh --version` は version として扱う。サブコマンドは story・visual・external・env・ci・hook・new の次の語。
- **オプションの読み取り**：コマンドから行の終わりか区切りの記号までの、`-` で始まる語を読む。使い方の表記の `[`・`]` は除く。`--名前=値` は名前だけを比較する。`--` より右と `$( )` の中は読まない。`-h`・`--help` は、どのコマンドも受け付けるので調べない。
- **コマンドの一覧の確認**：値を渡して実行すると、explain はサーバーを起動したまま終わらず、init・new・attest はファイルを作る。そのため、一覧は `-h` の出力と比較する。examine・approve・accept・restart・undo・delegate・complete も、`-h` は人の端末かどうかを調べる処理より先に終わる。
- **ファイルの読み取り**：Markdown の相対リンクは、その文書のあるフォルダーから調べる。インラインコードは docs/・skills/・agents/・hooks/・templates/・bin/・scripts/・.claude-plugin/ で始まるものだけをプラグインのルートから調べる。バッククォートを付けずに書いた `docs/….md` も同じように調べる。`docs/04` のような番号だけの書き方は、その番号で始まる文書が 1 つあればよい。src/・spec/・demo/・.sdh/・.github/ は案件の例にも使うので、フォルダーの構成を示すコードブロックの中だけで調べる。見出しへのリンクは GitHub と同じ変換で比較する。
- **エージェントの呼び方**：skill からエージェントを呼ぶ箇所は `sdh:<名前>` と書く。0.9.19 の sdh-visual は接頭辞の無い `visual-observer` と書いていて、名前の検査の対象にならないため。
- **書き直しの確認**：下のブロブ ID との比較は、書き直しから漏れたファイルを見つけるためのもの。1 文字の変更でも合格するので、内容が書き直されたことの証明にはならない。内容は、下の目安でレビューする。

## 文章の目安（受入基準ではない）

AI レビュアーと人が読んで確認する。合否の条件にはしない。

- 結論を先に書き、上から順に読んで分かるようにする。用語・略語・記号は、初めて使う箇所で説明する。
- skill は、手順を番号順に書き、1 つの手順に 1 つの動作を書く。作業を停止する条件、人に聞くこと、しないことを分けて書く。
- 同じ規則を複数の文書に書かず、詳しい説明を 1 か所に置いてほかからリンクする。
- 比喩と、技術用語を無理に和語にした言い方を使わない。`sdh wording` の指摘を、文脈を読んで 1 件ずつ確認する。
- 用語は spec/strategic/glossary.yaml に合わせる。
- 手順として働くかは、evals.zip の AI 評価で、0.9.19 の skill を使った場合と比較する。

## 0.9.19 のブロブ ID

タグ v0.9.19 の値。0.9.19 に無かった skills/sdh-migrate/SKILL.md は、比較しない。

| パス | ブロブ ID |
|---|---|
| `README.md` | `280971d3382792befe39fb2e4e9685140a9898c5` |
| `agents/code-reviewer.md` | `bb659694cc81834782aa49dae6587a3ce56b4363` |
| `agents/domain-reviewer.md` | `e530d079e167d7869e9c96a7c8be88b304f25860` |
| `agents/flow-reviewer.md` | `bf6767d4b1612c3b4978016ae9c94d11c030f352` |
| `agents/panel-advocate.md` | `a9439807440cb61c848421ed508c65e0db1fede3` |
| `agents/panel-neutral.md` | `f967067e3929d44fbb12c308603fa84fa9d4e8d9` |
| `agents/panel-skeptic.md` | `31723e0a3efb278666385edbc03c8961f8895b69` |
| `agents/repair-proposer.md` | `1a6b6f3ac3a68322ab6d7c76f24873d655f6379e` |
| `agents/spec-reviewer.md` | `1687edcd8201172df16f62efc89303137ff7a6a8` |
| `agents/ui-reviewer.md` | `124141545870894b6d166e8c4fc48e28bcf154a7` |
| `agents/visual-observer.md` | `5856e36eb9bc33877148635e9986044f6a8a0d9d` |
| `agents/wording-fixer.md` | `b3c2baaec71537c7588a363ef07d2acd17db970f` |
| `docs/00-terms.md` | `a97d325cd2db3c8443cc1bcd4a97902dc1f0ce5f` |
| `docs/01-method.md` | `6b2a7a08ed0ff91fd60fa75e84e1c1c642482137` |
| `docs/02-spec-format.md` | `fbd22935c5af9bc630ea0d7e2ec1bcad07ae8581` |
| `docs/03-facts-and-laws.md` | `861a9378fadd61c6badddfd989860f4d2c1f965c` |
| `docs/04-tool.md` | `94b9de0099ffa2a9a5c8562135dce7e3caaf5d72` |
| `docs/05-plugin.md` | `26e1f5e331196bb30b320ee812816bbf1e89eaa6` |
| `docs/06-open-questions.md` | `ff62bd4c3405ef95007119978e124d38202a2ce6` |
| `docs/07-wording.md` | `ba67e499b885b42af89b9e2925d1ed007bb9e23a` |
| `docs/references/aat-sft.md` | `ed8f88f5b762f2269ab536c5c4ad070439ded088` |
| `docs/references/spec-ddd-kit.md` | `e2a38ad63e180376b5a4b380d315d91cfd597320` |
| `skills/sdh-change/SKILL.md` | `9ac5cb8403035855712613bc5dd534f3c23fa4db` |
| `skills/sdh-demo/SKILL.md` | `c6e2e18be814fb1a592b49ad533256165d25e734` |
| `skills/sdh-explain/SKILL.md` | `69348242ce026ce464a2a789179b58ae4e7a48bf` |
| `skills/sdh-feature/SKILL.md` | `6eba014134f5b2d2e9a565348be3cea69b2e25bb` |
| `skills/sdh-field/SKILL.md` | `aed61fe08cb9d1be85273412903ca4cd79f8f70c` |
| `skills/sdh-implement/SKILL.md` | `d0f99240acb3761275181d280a2f05001c3e5ab8` |
| `skills/sdh-issue/SKILL.md` | `c09e76d16596040633c8fd49666c6037caa88529` |
| `skills/sdh-model/SKILL.md` | `da4ec756ff238c2db73f29fee6ba49091cd01c7f` |
| `skills/sdh-observe/SKILL.md` | `05b2c146c87c82bfa103679692b9c221b2ff1172` |
| `skills/sdh-panel/SKILL.md` | `db15a95ddb9e93d51ac7dc9f2317249fa0d8003d` |
| `skills/sdh-repair/SKILL.md` | `334c2b3bd380d8b588b6691b8cc8d44a1c0b52c7` |
| `skills/sdh-run/SKILL.md` | `f8517b3026dd7ee18989ef139910c9b82a35b5fa` |
| `skills/sdh-setup/SKILL.md` | `05a3ccac05eec408d05b175315eb8082d292e46a` |
| `skills/sdh-status/SKILL.md` | `bd83847336107fb57e53720d620b717c4ea908d1` |
| `skills/sdh-story/SKILL.md` | `42742d3aad5c6b1c5cfe78f151caaf4387318f4a` |
| `skills/sdh-strategy/SKILL.md` | `46cae3f5421ff36e138dcf57f2b6308ac7e0d1b6` |
| `skills/sdh-verify/SKILL.md` | `caaad9e0f361134afdb2c2d12c87467aabfbb2a4` |
| `skills/sdh-visual/SKILL.md` | `37f45dcf8de648bbbabd99b475d8543016931d9e` |
