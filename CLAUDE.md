# ai-spec-ddd-harness の規約

## 版を上げる（プラグインに届く変更のたび）

マーケットプレイスから入れた人には、`.claude-plugin/plugin.json` の `version` を上げないと更新が届かない。そのため、配るもの（`skills/`・`agents/`・`hooks/`・`templates/`・`bin/`・`libexec/`・`src/` など）を変える PR を作るときは、**同じ PR で版を上げる**。docs・テスト・evals だけの変更なら上げなくてよい。

1. 次の 3 か所の版をそろえて上げる。
   - `.claude-plugin/plugin.json` の `version`
   - `Cargo.toml` の `[package]` の `version`
   - `Cargo.lock` の `name = "sdh"` の `version`
2. 1 をコミットしてから、配る実行ファイルを作り直す：`dohyo scripts/build-dist.sh`（Cargo.toml が変わるので、skill だけの変更でも作り直しが要る）。`scripts/build-dist.sh --check` で確かめ、`libexec/` をコミットする。
3. PR の説明に、上げた版を書く。
