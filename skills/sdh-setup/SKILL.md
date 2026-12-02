---
name: sdh-setup
description: 人が端末で sdh を打てるよう、シェルの設定ファイルに PATH を足す。審査・承認（sdh examine・sdh approve）は人の端末でしか打てないので、プラグインを入れた後に 1 回行う。足す行を示し、了承を得てから書く。
---

# 端末で sdh を打てるようにする（sdh-setup）

審査・承認（`sdh examine`・`sdh approve`）は、人が自分の端末で打つコマンドです。Claude Code のセッションの中ではプラグインの `bin/` が PATH に入りますが、人の端末には入りません。そこで、プラグインが置く `sdh`（`~/.local/share/sdh/bin/sdh`。プラグインを更新すると、新しい版を指すように書き直される）の場所を、シェルの設定ファイルで PATH に足します。

## 手順

1. `sdh --version` を実行します。これで、端末用の `sdh` が置かれます。続けて、置かれたことを確かめます。

   ```sh
   ls "${XDG_DATA_HOME:-$HOME/.local/share}/sdh/bin/sdh"
   ```

2. `basename "$SHELL"` と `uname -s` で、シェルと OS を調べ、下の表から書く先を決めます。

   | シェル | OS | 書く先 | 足す行 |
   |---|---|---|---|
   | bash | Linux（WSL を含む）・Windows（Git Bash。`uname -s` が MINGW・MSYS・CYGWIN で始まる） | `~/.bashrc` | `export PATH="<場所>:$PATH"` |
   | bash | macOS（Darwin） | `~/.bash_profile` | `export PATH="<場所>:$PATH"` |
   | zsh | どれでも | `~/.zshrc` | `export PATH="<場所>:$PATH"` |
   | fish | どれでも | `~/.config/fish/config.fish` | `fish_add_path "<場所>"` |

   `<場所>` は、`${XDG_DATA_HOME:-$HOME/.local/share}/sdh/bin` を展開したものです。先頭が `$HOME` と同じなら、その部分は `$HOME` と書きます（例：`$HOME/.local/share/sdh/bin`）。表に無いシェル（PowerShell・コマンドプロンプトなど）では書きません。その場合は、`<場所>` を利用者の PATH に足してほしいことと、`<場所>` そのものを伝えて終わります。

3. 書く先に、印の行 `# sdh（ai-spec-ddd-harness）：端末で sdh を打つため` がすでにあれば、足してあるので書きません。「足してあります」とだけ伝え、手順 6 へ進みます。

4. 書く先と、足す 2 行（印の行と、表の行）を示し、足してよいかを聞きます。答えを待ちます。

   ```
   # sdh（ai-spec-ddd-harness）：端末で sdh を打つため
   export PATH="$HOME/.local/share/sdh/bin:$PATH"
   ```

5. 了承を得たら、書く先の末尾に 2 行を足します（ファイルが無ければ作ります）。末尾が改行で終わっていなければ、先に改行を 1 つ入れます。ほかの行には触れません。

6. 「新しい端末を開いて `sdh --version` を打つと、版が出ます」と伝えて終わります。

## しないこと

- 了承を得ずに、設定ファイルに書きません。
- 設定ファイルの既存の行を、直したり消したりしません。足すだけです。
- Windows のユーザーの環境変数（レジストリ）や、PowerShell のプロファイルは書き換えません。
