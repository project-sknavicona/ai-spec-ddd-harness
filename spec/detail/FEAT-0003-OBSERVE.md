---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0003-OBSERVE, blob: 9b1d2446515b127c55ea0efa96ae47d0a027e2cb }
---
# FEAT-0003-OBSERVE の詳細

## 0.9.19 と同じ出力にするために必要な細部

- **ID の計算に使う文字列**：< > & は、\u003c \u003e \u0026 の形にしてから計算する。sdh observe の出力では、この形にしない。
- **一覧が空のとき**：関係の carries、操作の emits、方針の order の before と after は、YAML に [] と書けば []、項目を書いていなければ null にする。変換の from と to は、{} と書けば {}、書いていなければ null にする。is_event の fields と carries_through の steps は、書いていなくても [] にする。ID が変わるので、同じ扱いにしない。
- **依存のまとめ方**：Go は、ファイルごと・行き先ごとに 1 件を出す。Go 以外の言語は、依存元と依存先のモジュールの組ごとに、初めに読んだ 1 件だけを出す。Go 以外の言語では、自分自身への依存を出さない。
- **Go の declares_type と uses_type の値**：lang を入れない。ほかの言語の declares_type には lang を入れる。
- **文字コード**：Go の読み方は encoding を使わず、いつも UTF-8 で読む。shift_jis と euc-jp では、読めないバイトを U+FFFD に置き換えて読み続け、未観測にしない。
- **拡張子の比較**：大文字と小文字を区別しない。Go の .go だけは区別する。
- **名前の中の番号**：受入基準の番号は、8 文字の番号か 4 桁以上の数字。Java・Python・Rust では大文字と小文字を区別せずに読み、大文字に直して残す。Go は大文字だけを読む。
- **COPY の入れ子**：10 を超えたら読むのをやめ、「COPY の入れ子が深すぎる」を未観測にする。登録集のファイルは、copybook_paths の順に、拡張子なし・.cpy・.CPY・.cbl・.CBL・.cob・.COB の順で探す。
- **コード全体のハッシュ値**：求め方は FEAT-0003 の REQ-0003-15-CODE-DIGEST だけに書く。記録に付ける名前 code#field と、記録と比較する規則は FEAT-0012-SIGNOFF にある。

## 述語の一覧

value のキーと、kind・axis・述語は、ID の計算に入る。source の行は入らない。「（あれば）」と書いたキーは、値が無いときに出さない。

| 出どころ | 述語 | kind | axis | 主語 | value のキー | source の行 |
|---|---|---|---|---|---|---|
| spec | is_context | component | context | コンテキスト | context・status・role（あれば）・layers（あれば） | コンテキスト |
| spec | depends_on | relation | context | 下流のコンテキスト | target・relation・pattern・carries・from_context・to_context | 関係 |
| spec | translates | translation | value | 変換の ID | relation・value・source・from・to | 変換 |
| spec | has_convention | convention | value | コンテキスト.値オブジェクト | 規約に書いた項目 | 値オブジェクト |
| spec | is_aggregate | component | model | コンテキスト.集約 | context・root | 集約 |
| spec | has_states | state | model | コンテキスト.集約 | 状態の名前の一覧（キーは無い） | 集約 |
| spec | has_terminal_states | state | model | コンテキスト.集約 | 状態の名前の一覧（キーは無い。terminal を書いたときだけ出す） | terminal の値 |
| spec | has_invariant | contract | model | コンテキスト.集約 | id・statement・context | 不変条件 |
| spec | has_command | capability | model | コンテキスト.集約 | name・emits・context | 集約 |
| spec | has_transition | state | model | コンテキスト.集約 | command・from・to・context（遷移元ごとに 1 件） | 操作 |
| spec | is_event | capability | contract | コンテキスト.イベント | version・published・context・fields | イベント |
| spec | is_policy | contract | model | コンテキスト.方針の名前 | id・name・context・before と after（order を書いたとき） | 方針 |
| spec | carries_through | runtime | flow | 流れの ID | value・steps（context と via の組の一覧） | 流れの ID |
| spec | promises | contract | flow | 流れの ID | id・tolerance | 通しの約束 |
| spec | accepts | trace | spec | 受入基準の ID | requirement・feature | 受入基準 |
| telescope | is_package（Go）・is_unit（Go 以外） | component | code | モジュール | lang・name・context・layer | Go は、初めに読んだファイルの package の行。Go 以外は、初めに読んだファイルの 1 行目 |
| telescope | declares_type | component | code | モジュール.型 | name・context・layer・lang（Go には無い） | 型の名前 |
| telescope | declares_program | component | code | モジュール.プログラム | name・context・layer・lang | PROGRAM-ID |
| telescope | declares_record | component | code | モジュール.型 | name・lang・count | 型の名前 |
| telescope | declares_field | component | code | モジュール.型 | type・name・wire | 項目 |
| telescope | depends_on | relation | dependency | 依存元のモジュール | target・from_context・from_layer・to_context と to_layer（行き先に対応があれば）・via（Rust と NetCOBOL）・program（NetCOBOL の CALL） | 依存を書いた行 |
| telescope | imports_external（Go だけ） | relation | dependency | 依存元のモジュール | target・from_context・from_layer | import |
| telescope | runs_process（Java・TypeScript・Python・NetCOBOL・Rust） | relation | dependency | 依存元のモジュール | target（起動に使う名前）・lang・from_context・from_layer | モジュールの中で初めに使った行 |
| telescope | uses_type（Go だけ） | relation | dependency | 依存元のモジュール | target・type・from_context・from_layer・to_context と to_layer（行き先に対応があれば） | ファイルの中で初めに参照した行 |
| telescope | sql（NetCOBOL だけ） | effect | data | モジュール | op・table | EXEC SQL |
| telescope | tested_by | trace | test | 受入基準の番号の部分 | test・file・lang | テストの関数か呼び出し |

## プロセスを起動する書き方の一覧

runs_process の target は、次の名前にする。import の別名で書いても、元の名前にする。

| 言語 | target | 見分け方 |
|---|---|---|
| Java | java.lang.ProcessBuilder | 型の名前 ProcessBuilder を、宣言（import）のほかで使っている。同じ名前の型を、ほかのパッケージから import しているか、同じパッケージで宣言していれば除く。`java.lang.ProcessBuilder` と完全な名前で書いたものは除かない |
| Java | java.lang.Runtime.exec | `Runtime.getRuntime().exec` か、型が Runtime の変数・引数・項目か、`Runtime.getRuntime()` を代入した変数の `.exec`。Runtime を除く条件は ProcessBuilder と同じ |
| TypeScript | child_process.<exec・execFile・execFileSync・execSync・fork・spawn・spawnSync> | `child_process` か `node:child_process` を import・require した名前から使っている（別名・名前空間・既定の import・`import x = require(…)`・分割代入・`await import(…)`・`require(…).exec` を含む）。`import type` は除く |
| TypeScript | Bun.spawn・Bun.spawnSync・Deno.Command・Deno.run | 組み込みの名前。ファイルの中で Bun・Deno という名前を import か宣言していれば除く（型だけの `declare const` などは宣言に数えない。`declare global { … }` の中の宣言は数える） |
| Python | subprocess.<run・call・check_call・check_output・Popen・getoutput・getstatusoutput> | モジュールか、`from … import` した名前（別名と `*` を含む） |
| Python | os.<system・popen・startfile・posix_spawn・posix_spawnp・exec と spawn の系列の 16 個> | 同上 |
| Python | asyncio.<create_subprocess_exec・create_subprocess_shell>・pty.spawn | 同上 |
| NetCOBOL | SYSTEM・POPEN・EXECL・EXECLE・EXECLP・EXECV・EXECVE・EXECVP・POSIX_SPAWN・POSIX_SPAWNP（C のライブラリー）、WINEXEC・CREATEPROCESSA・CREATEPROCESSW・SHELLEXECUTEA・SHELLEXECUTEW・SHELLEXECUTEEXA・SHELLEXECUTEEXW（Windows の API） | 定数で書いた CALL の名前。大文字と小文字は区別せず、大文字にして返す。登録集の中の CALL は、埋め込み SQL と同じく、主語を取り込んだプログラム、出典を登録集の行にする。検査範囲の中のプログラムの名前なら除く |
| Rust | std::process::Command・tokio::process::Command | use した名前（別名と `*` を含む）、use したモジュール（`use std::process` の後の `process::Command`）、完全なパスのどれかを、式や型の中のパス（`Command::new` など）で使っている |

- Go は runs_process を出さず、今までどおり、os/exec の imports_external で表す。Go の `os.StartProcess`・`syscall.Exec` は見つけない。
- 次の起動も見つけない：Bun の `$` と、モジュール `bun` から import した `spawn`・`spawnSync`、Python の `asyncio.subprocess.` から始まる名前と、イベントループの `subprocess_exec`・`subprocess_shell`、Java の `java.lang` の型を継承や static import で使うもの、変数に入れ直した関数やモジュールを通した呼び出し。
- 文字列に埋め込んだ式（TypeScript のテンプレートリテラルの `${…}`、Python の f 文字列）の中の起動も見つけない。字句解析が文字列として読むため。
- TypeScript の `import('child_process').then(…)`・`(await import('child_process')).exec`・`cp?.exec`・`globalThis.Bun` と、Rust の `use super::*` を通した `Command` も見つけない。
- Rust の関数や impl の中の use は、同じモジュールの use として扱う（ブロックの範囲までは見ない）。use の文だけなら数えない。
- Java・NetCOBOL の、変数で名前を渡す呼び出しについての今までの未観測は変えない。

## AI が決めたこと

- 起動の一覧は、言語と実行環境の標準のものに限る（Rust の tokio は、非同期の処理で標準に代わって広く使われるので入れる）。execa や plexus-utils のようなライブラリは、増え続けて一覧を保てないので入れず、使い方の説明に限界として書く。
- runs_process の種類は relation、行き先は target にする。案件の法則で、imports_external と同じく `object: { target: … }` で選べるようにするため。

- 受入基準のテストで使う例の案件は、検査範囲の外のファイルに置くか、ID の文字列を分けて書く（例：concat!("AC-", "0001-01")）。Rust の読み方は関数の中の文字列とコメントの ID も読むので、そのまま書くと、例の ID が sdh 自身の受入基準に結び付くため。
