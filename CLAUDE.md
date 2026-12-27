# ai-spec-ddd-harness の規約

## 版を上げる（プラグインに届く変更のたび）

マーケットプレイスから入れた人には、`.claude-plugin/plugin.json` の `version` を上げないと更新が届かない。そのため、配るもの（`skills/`・`agents/`・`hooks/`・`templates/`・`bin/`・`libexec/`・`src/` など）を変える PR を作るときは、**同じ PR で版を上げる**。docs・テスト・evals だけの変更なら上げなくてよい。

1. 次の 6 か所の版をそろえて上げる。
   - `.claude-plugin/plugin.json` の `version`
   - `Cargo.toml` の `[package]` の `version`
   - `Cargo.lock` の `name = "sdh"` の `version`
   - `templates/github/` の `sdh.yml`・`sdh-external.yml`・`sdh-environment.yml` の、sdh のタグ（`v<版>`）
2. 1 をコミットして push する。ブランチでは、GitHub Actions（`.github/workflows/build-dist.yml`）が 6 つのターゲットを作れることを確かめる。その版のリリースが既にあってソースが違えば失敗する（版の上げ忘れ）。
3. main に入ると、Actions が 6 つのターゲットを作り直し、GitHub リリース（タグ `v<版>`）に実行ファイル・`SHA256SUMS`・`BUILD-INFO` を置く（Cargo.toml が変わるので、skill だけの変更でも作り直しになる）。プラグインの `bin/sdh` は、初めて動くときにここから取ってくる。配る実行ファイル（`libexec/`）はコミットしない（`.gitignore` で外している）。版を上げるたびに数十 MiB ずつ履歴が太るため。Actions が使えないときだけ、手元で `dohyo scripts/build-dist.sh` を実行し、最後に出る `gh release create` でリリースを作る。
4. PR の説明に、上げた版を書く。
