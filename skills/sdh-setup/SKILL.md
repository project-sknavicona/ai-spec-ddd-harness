---
name: sdh-setup
description: 人が端末で sdh を実行できるよう、シェルの設定ファイル（Windows ではユーザーの環境変数も）に PATH を追加する。審査・承認（sdh examine・sdh approve）は人の端末でしか実行できないので、プラグインを入れた後に 1 回行う。追加する行を示し、了承を得てから書く。
---

# 端末で sdh を実行できるようにする（sdh-setup）

審査・承認（`sdh examine`・`sdh approve`）は、人が自分の端末で実行するコマンドです。Claude Code のセッションの中ではプラグインの `bin/` が PATH に入りますが、人の端末には入りません。そこで、プラグインが置く `sdh` の場所を、シェルの設定ファイルで PATH に追加します。

- 場所は `~/.local/share/sdh/bin/sdh` です。プラグインを更新すると、新しいバージョンを指すように書き直されます。
- Windows では、同じ場所に PowerShell・コマンドプロンプト用の `sdh.exe` も置かれるので、ユーザーの環境変数 PATH にも追加します（手順 6）。

## 手順

1. `sdh --version` を実行します。これで、端末用の `sdh` が置かれます。続けて、置かれたことを確認します。

   ```sh
   ls "${XDG_DATA_HOME:-$HOME/.local/share}/sdh/bin/sdh"
   ```

2. `basename "$SHELL"` と `uname -s` で、シェルと OS を調べ、次の表から設定ファイルを決めます。

   | シェル | OS | 設定ファイル | 追加する行 |
   |---|---|---|---|
   | bash | Linux（WSL を含む）・Windows（Git Bash。`uname -s` が MINGW・MSYS・CYGWIN・CLANG・UCRT で始まる） | `~/.bashrc` | `export PATH="<場所>:$PATH"` |
   | bash | macOS（Darwin） | `~/.bash_profile` | `export PATH="<場所>:$PATH"` |
   | zsh | どれでも | `~/.zshrc` | `export PATH="<場所>:$PATH"` |
   | fish | どれでも | `~/.config/fish/config.fish` | `fish_add_path "<場所>"` |

   - `<場所>` は、`${XDG_DATA_HOME:-$HOME/.local/share}/sdh/bin` を展開したものです。先頭が `$HOME` と同じなら、その部分は `$HOME` と書きます（例：`$HOME/.local/share/sdh/bin`）。
   - Windows では、`$SHELL` が何であっても `~/.bashrc`（Git Bash 用）を設定ファイルにし、手順 6 も行います。
   - 表に無いシェルでは、書きません。`<場所>` を利用者の PATH に追加してほしいことと、`<場所>` そのものを伝えます。

3. 設定ファイルに、目印の行 `# sdh（ai-spec-ddd-harness）：端末で sdh を打つため` がすでにあれば、追加してあるので書きません。「追加してあります」とだけ伝え、手順 6 へ進みます。

4. 設定ファイルと、追加する 2 行（目印の行と、表の行）を示し、追加してよいかを聞きます。答えを待ちます。

   ```
   # sdh（ai-spec-ddd-harness）：端末で sdh を打つため
   export PATH="$HOME/.local/share/sdh/bin:$PATH"
   ```

5. 了承を得たら、設定ファイルの末尾に 2 行を追加します（ファイルが無ければ作ります）。末尾が改行で終わっていなければ、先に改行を 1 つ入れます。ほかの行には触れません。

6. **Windows だけ**（`uname -s` が MINGW・MSYS・CYGWIN・CLANG・UCRT で始まる）：PowerShell・コマンドプロンプトから実行できるよう、ユーザーの環境変数 PATH に `<Windows の場所>` を追加します。`<Windows の場所>` は、`cygpath -w "${XDG_DATA_HOME:-$HOME/.local/share}/sdh/bin"` の結果です。
   1. `<Windows の場所>` に `sdh.exe` があることを、`ls` で確認します（手順 1 で置かれます）。
   2. 追加してあるかを確認します。`yes` なら追加してあるので、「追加してあります」とだけ伝えて手順 7 へ進みます。

      ```sh
      powershell.exe -NoProfile -Command '
      $d = "<Windows の場所>"
      $p = (Get-Item "HKCU:\Environment").GetValue("Path", "", "DoNotExpandEnvironmentNames")
      if (($p -split ";") -contains $d) { "yes" } else { "no" }'
      ```

   3. 「ユーザーの環境変数 PATH の末尾に `<Windows の場所>` を追加します。ほかの値には触れません」と示し、追加してよいかを聞きます。答えを待ちます。
   4. 了承を得たら、次を実行します。
      - PATH の中の `%USERPROFILE%` のような書き方を変えないよう、展開しないで読み、展開できる形（REG_EXPAND_SZ）のまま書きます。
      - 最後の 2 行（`SDH_SETUP_NOTIFY`）は、開き直した端末が新しい PATH を読むよう、Windows に変更を通知するためのものです。

      ```sh
      powershell.exe -NoProfile -Command '
      $d = "<Windows の場所>"
      $p = (Get-Item "HKCU:\Environment").GetValue("Path", "", "DoNotExpandEnvironmentNames")
      if (($p -split ";") -contains $d) { "yes"; exit 0 }
      $new = if ($p) { $p.TrimEnd(";") + ";" + $d } else { $d }
      [Microsoft.Win32.Registry]::SetValue("HKEY_CURRENT_USER\Environment", "Path", $new, [Microsoft.Win32.RegistryValueKind]::ExpandString)
      [Environment]::SetEnvironmentVariable("SDH_SETUP_NOTIFY", "1", "User")
      [Environment]::SetEnvironmentVariable("SDH_SETUP_NOTIFY", $null, "User")
      "added"'
      ```

7. 「新しい端末を開いて `sdh --version` を実行すると、バージョンが出ます」と伝えて終わります。Windows では「Windows Terminal は、開いているウィンドウをすべて閉じてから開き直してください（タブを追加するだけでは、新しい PATH を読みません）」も添えます。

## しないこと

- 了承を得ずに、設定ファイルと環境変数に書きません。
- 設定ファイルの既存の行を、直したり削除したりしません。追加するだけです。
- Windows では、ユーザーの環境変数 PATH に 1 つ追加するほかは、環境変数（レジストリ）や PowerShell のプロファイルを書き換えません。システムの環境変数には触れません。

## sdh 自身の不具合に気づいたとき

文書や手順のとおりにしたのに違う結果になる、正しいものに警告が出るなど、sdh 自身の不具合に気づいたら、`sdh:sdh-issue` の手順で起票します。起票の前に、必ず人の了承を得ます。
