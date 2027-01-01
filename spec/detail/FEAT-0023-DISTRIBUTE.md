---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0023-DISTRIBUTE, blob: a13860bbf0b64b0b2e4168f94cd942256e5912da }
---
# FEAT-0023-DISTRIBUTE の詳細

## 0.9.19 と同じ動きにするために必要な細部

- **uname の読み方**：CPU は x86_64・amd64 を x86_64、arm64・aarch64 を aarch64 とする。Windows は、MINGW・MSYS・CYGWIN・CLANG・UCRT で始まる名前。Windows では target/release/sdh.exe を見る。
- **選ぶ条件**：target/release/sdh は実行できるファイルであること、libexec/ はファイルがあることを条件にする。SDH_BIN のファイルがあるかは調べない。
- **取得の順**：SHA256SUMS、実行ファイルの順。curl があれば curl（再試行 2 回）、無ければ wget を使う。sha256sum が無ければ shasum -a 256 を使う。SHA256SUMS のファイル名の先頭に `*` があってもよい。
- **一時ファイル**：`libexec/sdh-<ターゲット>.download.<プロセスの番号>` に取得し、確認が済んだら名前を変えて置く。
- **端末用の sdh**：内容が同じなら書き直さない。Windows の sdh.exe は、コピー元の場所と更新時刻を `.sdh.exe.from` に残して比較する。実行中で上書きできなければ、次に bin/sdh が呼ばれたときにコピーする。
- **ソースの同一性**：`git ls-tree HEAD src Cargo.toml Cargo.lock` の結果を `git hash-object --stdin` に渡した値を、BUILD-INFO の source に書く。
- **ビルドの環境**：zig のキャッシュは SDH_ZIG_CACHE か、一時フォルダーに置く。aarch64-pc-windows-gnullvm は libunwind のリンクを指定する。
- **build-dist が動く条件**：src/・Cargo.toml・Cargo.lock・.claude-plugin/plugin.json・scripts/build-dist.sh・build-dist.yml の変更の push と、手動の実行。

## AI が決めたこと

- ワークフローの判定は、build-dist.yml の `run` の内容を取り出し、gh をまねるコマンドを PATH の先頭に置いて実行するテストで確認する。
- 外部への接続はテストで行わない。SDH_RELEASE_URL にローカルの取得元を指定する。GitHub リリースからの実際の取得は、リリースを作った時点で確認する。
- **0.9.19 から変える点**：templates/github/ の sdh.yml と sdh-external.yml と sdh-environment.yml がインストールする sdh のタグを、配布するバージョン（plugin.json の version）に合わせる（AC-0023-32-TEMPLATE-TAG）。0.9.19 のひな型は v0.1.0 と v0.7.1 を指していて、v0.1.0 のタグはリポジトリに無い（2026-12-24 に git ls-remote で確認した）。
- **バージョンを上げるときに変える場所**：.claude-plugin/plugin.json・Cargo.toml・Cargo.lock・templates/github/sdh.yml・templates/github/sdh-external.yml・templates/github/sdh-environment.yml の 6 つのファイル。CLAUDE.md の手順は 3 か所のままなので、実装の工程で直す。
