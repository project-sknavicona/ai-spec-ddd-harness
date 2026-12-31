---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0001-SPECFORM, blob: ab11956dcd63ec41ff3fcd45c6123f2d73d25fd7 }
  - { id: Spec, blob: 0b281d57bee3ef19c0adae6dacb17a74e032e2fa }
---
# 仕様の読み込みと形の検査の詳細

## AI が決めたこと

- 番号の部分を取り出す処理は、specification の domain 層に 1 つだけ置く。観測・受領証・判定は、これを使う。同じ処理が 2 つあると、テストと受入基準の結び付けが食い違うため。
- 行番号の無い誤り（ファイルが無い・読めない、検査範囲と流れのステップの参照など）は、位置をパスだけで出す。

## 型の誤りの文

- 表のある型（Feature・Touches など）の場所に、キーと値の組でない値を書くと、「値の型が違います：line <行>: cannot unmarshal <種類> into spec.<型の名前>」になる。型の名前は、下の表の見出しの英字の部分と同じにする。
- `<種類>` は、1 つの値なら `!!str`（数や真偽値でも同じ）、一覧なら `!!seq`、別名なら `!!alias` と書く。値そのものは文に入れない。空の値（null）は誤りにしない。
- 表の無い型の場所では、`<種類>` は値から決まる。引用符の無い 1 つの値は `!!int`・`!!float`・`!!bool`・`!!str` のどれか、引用符のある値は `!!str`、一覧は `!!seq`、組は `!!map`、別名は `!!alias` にする。1 つの値のときだけ、書いた値をバッククォートで囲んで続ける。
- `<型>` は、文字列が `string`、真偽値が `bool`、数が `float64`、一覧が `[]T`、文字列の組が `map[string]T`。整数は、Event の `version` と FlowSearch の `min_lines`・`max_lines`・`trials` が `int`、ほかは `int64` にする。

## 指摘の値

SPEC-SCHEMA と SPEC-ID の指摘は、どのメッセージでも次の値になる。0.9.19 と同じにする。

| 法則 | gap | severity | strength | degree | 問い |
|---|---|---|---|---|---|
| SPEC-SCHEMA | spec | エラー | verified | 1 | `形式（02）どおりに直せますか。形式に無い書き方が要るなら、形式のバージョンを上げる提案をしますか` |
| SPEC-ID | spec | エラー | verified | 1 | `参照先の名前か ID を変えましたか。重複しているなら、どちらが正しい要素ですか` |

位置は、次の一覧の「位置」の 1 つだけである。

- 「ファイル」は、行を付けないパス。ほかは「ファイル:行」にする。行が分からなければファイルだけにする。
- 「ID の行」は、その ID を書いた行。同じ ID が 2 か所以上にあれば、最初に読んだ所にする。
- 「name の行」は、その要素の `name` を書いた行。同じファイルに同じ種類・同じ名前が 2 つ以上あれば、最後に書いた行にする。

## メッセージの一覧

- `<…>` は、その場で決まる値。それ以外は、記号と空白も含めて、書いてあるとおりに出す。「この文字のまま」と書いた `<…>` だけは、置き換えずに出す。
- `"<…>"` の値は、二重引用符で囲む。値の中の `"` と `\` には `\` を付け、改行・復帰・タブは `\n`・`\r`・`\t`、ほかの制御文字は `\a`・`\b`・`\f`・`\v` か `\x<16 進 2 桁>` にする。
- `<経路>` は、項目までの経路（例：`requirements[0].basis[0]`）。ファイルの一番上なら `ファイルの先頭` と書く。
- 外部のシステムと、公開するイベントのメッセージは、FEAT-0009-EXTERNAL の詳細にある。

### 読み込みと形（SPEC-SCHEMA）

`spec/strategic/quality.yaml` と `spec/operations.yaml` は例外で、読めない・空・YAML の文法の誤り・キーと値の組でないときも、format が無いものとして未観測にし、SPEC-SCHEMA を出さない（0.9.19 と同じ）。

| 場合 | メッセージ | 位置 |
|---|---|---|
| 必ず要るファイルが無い | `<パス> がありません` | ファイル |
| ファイルを読めない | `読めません：<OS のエラーの文>` | ファイル |
| ファイルが空 | `中身が空です` | ファイル |
| YAML の文法の誤り | `YAML として読めません：line <行>: <YAML を読むライブラリーのエラーの文>` | ファイル |
| ファイルの一番上が、キーと値の組でない | `ファイルの中身は、キーと値の組（マッピング）でなければなりません` | 値の行 |
| ADR の先頭の YAML が空 | `先頭の YAML（--- で囲んだ部分）が空です` | 1 行目 |
| ADR の先頭の YAML の文法の誤り | `先頭の YAML を読めません：line <行>: <YAML を読むライブラリーのエラーの文>` | 1 行目 |
| 決まった保存場所でない YAML | `決まった置き場所でない YAML です。検査されません（置き場所は 02 の「ファイルの置き方」）` | ファイル |
| 形式の種類は合い、バージョンが違う | ``形式の版 "<書いた値>" は、この版の sdh コマンドでは読めません（読めるのは "<正しい値>"）。`sdh migrate` で移します`` | format の値の行 |
| 形式の種類が違う | `format は "<正しい値>" でなければなりません（今は "<書いた値>"）` | format の値の行 |
| 別名を使った | `<経路>：YAML の別名（*）は使えません` | 値の行 |
| 形式に無い項目 | `<経路>：不明な項目 "<項目>" があります` | 項目の行 |
| 同じ項目が 2 回 | `<経路>：項目 "<項目>" が 2 回あります` | 2 回目の項目の行 |
| 必須の項目が無いか空 | `<経路>：必須の項目 "<項目>" がありません` | その項目を持つ組の最初の行 |
| 値の型が違う（表のある型） | `値の型が違います：line <行>: cannot unmarshal <種類> into spec.<型の名前>` | 値の行 |
| 値の型が違う（ほかの型で、1 つの値を書いた） | ``値の型が違います：line <行>: cannot unmarshal <種類> `<書いた値>` into <型>`` | 値の行 |
| 値の型が違う（ほかの型で、一覧・組・別名を書いた） | `値の型が違います：line <行>: cannot unmarshal <種類> into <型>` | 値の行 |

### 値と書き方（SPEC-SCHEMA）

| 場合 | メッセージ | 位置 |
|---|---|---|
| status が draft か approved | `status "<値>" は書きません。書く途中か承認済みかは、審査・承認の記録から sdh コマンドが決めます（status に書くのは live・deprecated だけ。書く途中なら status を書かない）` | 下の表 |
| 一覧に無い値 | `<項目の呼び名> "<値>" は使えません（使えるのは <使える値を「・」で連結したもの>）` | 下の表 |
| 目視で読む言語に拡張子が無い | `目視で読む言語 "<言語>" には、ファイルの拡張子（extensions）が必要です` | ファイル |
| 法則の選び方 | `<subject か object> の選び方 "<キー>" は使えません（使えるのは <使えるキーを「・」で連結したもの>）` | 法則の ID の行 |
| 一人で通す工程の名前 | `review.solo.stages の "<値>" は使えません（使えるのは model・feature・verify・change）` | ファイル |
| 信頼する作者が空 | `review.solo.trusted に、空の値があります（git の user.email を書く）` | ファイル |
| 一人で通す条件の数が負 | `review.solo.<max_contexts・max_corrections・max_rounds のどれか> は 0 以上の数です` | ファイル |
| 見直しの目安の数が負 | `review.rework.<rounds か max_stages> は 0 以上の数です` | ファイル |
| 見直しの目安の百分率が範囲の外 | `review.rework.<diff_percent・root_percent・feature_percent のどれか> は 0 から 100 までの数（百分率）です` | ファイル |
| min_tool_version の形 | `min_tool_version "<値>" の形が違います（例：0.1.0）` | ファイル |
| sdh が古い | `sdh コマンドの版 <実行している sdh のバージョン> は、min_tool_version <値> より古いので使えません` | ファイル |
| from か to の片方だけ | `集約 <集約> の操作 <操作> に <ある項目> だけがあります。遷移は from（遷移元）と to（遷移先）の両方を書きます（<無い項目> がありません）` | 操作の name の行 |
| 流れのステップに via が無い | `流れの <番号> 番目のステップ（<コンテキスト>）に via がありません` | ファイル |
| しきい値が空 | `<目標の ID> のしきい値（threshold）に min も max もありません` | 目標の ID の行 |
| しきい値の min と max が逆 | `<目標の ID> のしきい値は、min（<min>）が max（<max>）より大きくなっています` | 目標の ID の行 |

「項目の呼び名」と位置：

| 項目の呼び名 | 調べる項目 | 位置 |
|---|---|---|
| `status`・`role` | コンテキストの status と role | コンテキストの name の行 |
| `status` | 関係・流れ・機能仕様・目標の status | その要素の ID の行 |
| `role` | 案件の法則の subject と object の role | 法則の ID の行 |
| `readers の by`・`コード解析で読む言語`・`encoding`・`NetCOBOL の format` | 検査範囲の readers の by・lang（by が telescope のとき）・encoding・format（lang が netcobol のとき） | ファイル |
| `pattern` | 関係の pattern | 関係の ID の行 |
| `source` | 変換の source | 変換の ID の行 |
| `basis の kind` | 根拠の kind | 根拠を持つ要素の ID の行 |
| `forbid の kind` | 案件の法則の forbid の kind | 法則の ID の行 |
| `kind`・`cause` | 変更要求の kind と cause | 変更要求の ID の行 |

### ID と参照（SPEC-ID）

| 場合 | メッセージ | 位置 |
|---|---|---|
| ID の形 | `ID "<ID>" の形が違います（<正しい種類>-<番号>。番号は、sdh new が付ける 8 文字か、4 桁以上の数字。後ろに -<英大文字のキーワード> を付けてよい）`（`<番号>` と `<英大文字のキーワード>` は、この文字のまま出す） | ID の行 |
| 要求と受入基準の ID の形 | `ID "<ID>" の形が違います（<正しい種類>-<機能仕様の番号>-<2 桁以上の番号>。後ろに -<英大文字のキーワード> を付けてよい）`（`<機能仕様の番号>`・`<2 桁以上の番号>`・`<英大文字のキーワード>` は、この文字のまま出す） | ID の行 |
| ID の種類 | `ID "<ID>" の種類が違います（ここでは <正しい種類>-）` | ID の行 |
| 親の番号 | `ID "<ID>" の番号が、機能仕様 <機能仕様の ID> の番号と揃っていません` | ID の行 |
| ファイル名 | `ファイル名 "<ファイル名>" と ID "<ID>" が揃っていません` | ID の行 |
| ID の重なり | `ID "<ID>" が重複しています（最初は <最初の位置>）` | 2 か所目から後の、それぞれの行 |
| 番号の重なり | `番号 <番号の部分> を、キーワードを変えて 2 度使っています（<ID を文字の順に「・」で連結したもの>）` | 文字の順で 2 番目の ID の行 |
| コンテキストの重なり | `コンテキスト "<名前>" が重複しています` | コンテキストの name の行 |
| 値オブジェクトの重なり | `値オブジェクト "<名前>" が重複しています` | ファイル |
| 公開契約の重なり | `公開契約 "<名前>" が重複しています（external_contracts・external・public_contracts を通して、違う名前にします）` | external_contracts にあれば、その最初の name の行。無ければ public_contracts の name の行 |
| 無いコンテキスト | `コンテキスト "<名前>" は context-map.yaml にありません` | AC-0001-35-TOUCHES・AC-0001-47-FOLDER・AC-0001-48-CONTEXTS のとおり |
| フォルダー名 | `context "<書いた値>" が、置き場所のフォルダー名 "<フォルダー名>" と違います` | ファイル |
| 当たる法則が無い | `laws の "<書いた値>" に当たる法則がありません。組み込みの法則は builtin/<ID>、案件の法則（spec/laws.yaml）は project/<ID> で書きます（ID のキーワードも省かない。* も使えます）`（`<ID>` は、この文字のまま出す） | ファイル |
| 無い層 | `層 "<層>" は、コンテキスト "<名前>" の layers にありません` | ファイル |
| 無い値オブジェクト | `値オブジェクト "<名前>" は、どのモデルにもありません`。保留するときは、詳細 FEAT-0006-LAW の「保留した指摘」の未観測にする | 関係か流れの ID の行 |
| 変換の値 | `変換の値 "<名前>" は、関係 <関係の ID> の carries にありません` | 変換の ID の行 |
| 最初のステップの via | `流れの最初のステップに via は書けません` | ファイル |
| 無い関係 | `関係 "<関係の ID>" は context-map.yaml にありません` | ファイル |
| 関係の向き | `関係 <関係の ID> は <手前のコンテキスト> → <そのコンテキスト> を結んでいません（<上流> → <下流> です）` | ファイル |
| 無い流れ | `流れ "<流れの ID>" はありません` | 要求の ID の行 |
| 無い要素 | `要素 "<要素>" は仕様にありません` | 指している要求・変更要求・観測記録・目標の ID の行。変更要求の affects には公開契約の名前と環境契約の ID も書けるので、どれにも無いときだけ出す（`ENV-` で始まる名前は、詳細 FEAT-0025-ENVIRONMENT の文にする） |
| 無い公開契約 | `公開契約 "<名前>" はありません（field.yaml の external_contracts か、context-map.yaml の external・public_contracts に書いた名前を書きます）`。`ENV-` で始まる名前は、詳細 FEAT-0025-ENVIRONMENT の文にする | 要求の ID の行 |
| 無い要求 | `要求 "<要求の ID>" は、この機能仕様にありません` | 受入基準の ID の行 |
| 無い手本コード | `手本コードのファイル "<パス>" がありません` | ファイル |
| 無い観測記録 | `観測記録 "<観測記録の ID>" はありません` | 変更要求の ID の行 |
| 無いストーリー | `ストーリー "<ストーリーの ID>" はありません` | 機能仕様か変更要求の ID の行 |
| 無い目標 | `目標 "<目標の ID>" は quality.yaml・operations.yaml にありません` | 観測記録の ID の行 |
| ADR の関わるもの | `関わるもの "<書いた値>" は、法則にも仕様の要素にもありません` | ADR の ID の行 |

## ファイルごとの項目

「必須」の項目は、無いか空なら SPEC-SCHEMA になる。「理由」の項目は、無いか空なら SPEC-RATIONALE になる（規則は FEAT-0006-LAW）。どちらでもないものは書かなくてよい。値の欄にほかの表の名前があれば、その表の形になる。

### Harness（spec/harness.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `min_tool_version` | 文字列 |  |
| `exclude` | 文字列 の一覧 |  |
| `review` | Review |  |

### Review

| 項目 | 値 | 必須か |
|---|---|---|
| `solo` | Solo |  |
| `rework` | Rework |  |

### Rework

| 項目 | 値 | 必須か |
|---|---|---|
| `rounds` | 整数 |  |
| `max_stages` | 整数 |  |
| `diff_percent` | 整数 |  |
| `root_percent` | 整数 |  |
| `feature_percent` | 整数 |  |

### Solo

| 項目 | 値 | 必須か |
|---|---|---|
| `stages` | 文字列 の一覧 | 必須 |
| `trusted` | 文字列 の一覧 | 必須 |
| `always_approve` | 文字列 の一覧 |  |
| `max_contexts` | 整数 |  |
| `max_corrections` | 整数 |  |
| `max_rounds` | 整数 |  |

### Field（spec/field.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `contexts` | 文字列 の一覧 | 必須 |
| `laws` | 文字列 の一覧 |  |
| `flows` | 文字列 の一覧 |  |
| `code` | FieldCode |  |
| `out_of_field` | OutOfField の一覧 |  |
| `external_contracts` | ExternalContract の一覧 |  |
| `environment_contracts` | EnvironmentContract の一覧（項目と誤りの文は、詳細 FEAT-0025-ENVIRONMENT） |  |
| `environment_max_age_days` | 整数 |  |
| `search` | FlowSearch |  |

### FieldCode

| 項目 | 値 | 必須か |
|---|---|---|
| `include` | 文字列 の一覧 |  |
| `exclude` | 文字列 の一覧 |  |
| `readers` | Reader の一覧 |  |
| `contexts` | CodeContext の一覧 |  |
| `names` | NamingRule の一覧 |  |

### Reader

| 項目 | 値 | 必須か |
|---|---|---|
| `lang` | 文字列 | 必須 |
| `by` | 文字列 | 必須 |
| `encoding` | 文字列 |  |
| `tsconfig` | 文字列 |  |
| `format` | 文字列 |  |
| `copybook_paths` | 文字列 の一覧 |  |
| `extensions` | 文字列 の一覧 |  |

### CodeContext

| 項目 | 値 | 必須か |
|---|---|---|
| `match` | 文字列 | 必須 |
| `context` | 文字列 | 必須 |
| `layer` | 文字列 | 必須 |

### NamingRule

| 項目 | 値 | 必須か |
|---|---|---|
| `lang` | 文字列 | 必須 |
| `aggregate` | 文字列 |  |
| `value_object` | 文字列 |  |
| `program` | 文字列 |  |

### OutOfField

| 項目 | 値 | 必須か |
|---|---|---|
| `item` | 文字列 | 必須 |
| `reason` | 文字列 | 必須 |

### ExternalContract

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `kind` | 文字列 | 必須 |
| `provider` | 文字列 | 必須 |
| `version` | 文字列 |  |
| `contexts` | 文字列 の一覧 |  |
| `items` | ContractItem の一覧 | 必須 |
| `check` | 文字列 |  |
| `document` | 文字列 |  |

### PublicContract

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `kind` | 文字列 | 必須 |
| `contexts` | 文字列 の一覧 |  |
| `items` | PublicItem の一覧 | 必須 |
| `document` | 文字列 |  |

### PublicItem

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `description` | 文字列 | 必須 |
| `data` | 文字列 | 必須 |
| `change_risk` | 文字列 | 必須 |

### ContractItem

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `description` | 文字列 | 必須 |

### ContextMap（spec/strategic/context-map.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `name` | 文字列 |  |
| `purpose` | 文字列 |  |
| `background` | 文字列 |  |
| `contexts` | Context の一覧 | 必須 |
| `relations` | Relation の一覧 |  |
| `public_contracts` | PublicContract の一覧 |  |

### Context

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `title` | 文字列 |  |
| `status` | 文字列 |  |
| `role` | 文字列 |  |
| `layers` | 文字列 の一覧 |  |
| `external` | External |  |

### External

| 項目 | 値 | 必須か |
|---|---|---|
| `provider` | 文字列 | 必須 |
| `version` | 文字列 | 必須 |
| `snapshot` | 文字列 | 必須 |
| `digest` | 文字列 | 必須 |
| `source` | 文字列 |  |
| `uses` | ExternalUse の一覧 |  |

### ExternalUse

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `type` | 文字列 |  |
| `version` | 整数 |  |
| `fields` | EventField の一覧 |  |

### Relation

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `upstream` | 文字列 | 必須 |
| `downstream` | 文字列 | 必須 |
| `pattern` | 文字列 | 必須 |
| `carries` | 文字列 の一覧 |  |
| `translations` | Translation の一覧 |  |
| `status` | 文字列 |  |
| `rationale` | 文字列 |  |

### Translation

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `value` | 文字列 | 必須 |
| `source` | 文字列 | 必須 |
| `from` | 文字列の組 | 必須 |
| `to` | 文字列の組 | 必須 |
| `rationale` | 文字列 | 理由 |
| `basis` | Basis の一覧 |  |

### Basis

| 項目 | 値 | 必須か |
|---|---|---|
| `kind` | 文字列 | 必須 |
| `ref` | 文字列 | 必須 |

### Glossary（spec/strategic/glossary.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `terms` | Term の一覧 |  |

### Term

| 項目 | 値 | 必須か |
|---|---|---|
| `term` | 文字列 | 必須 |
| `code_name` | 文字列 |  |
| `meanings` | Meaning の一覧 |  |

### Meaning

| 項目 | 値 | 必須か |
|---|---|---|
| `context` | 文字列 | 必須 |
| `definition` | 文字列 | 必須 |

### Model（spec/contexts/<コンテキスト>/model.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `context` | 文字列 | 必須 |
| `value_objects` | ValueObject の一覧 |  |
| `aggregates` | Aggregate の一覧 |  |
| `events` | Event の一覧 |  |
| `policies` | Policy の一覧 |  |

### ValueObject

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `convention` | 文字列の組 |  |

### Aggregate

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `root` | 文字列 |  |
| `states` | 文字列 の一覧 |  |
| `terminal` | 文字列 の一覧 |  |
| `invariants` | Invariant の一覧 |  |
| `commands` | Command の一覧 |  |

### Invariant

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `statement` | 文字列 | 必須 |
| `rationale` | 文字列 | 理由 |
| `basis` | Basis の一覧 |  |

### Command

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `emits` | 文字列 の一覧 |  |
| `from` | 文字列 の一覧 |  |
| `to` | 文字列 |  |

### Event

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `version` | 整数 |  |
| `published` | 真偽値 |  |
| `fields` | EventField の一覧 |  |

### EventField

| 項目 | 値 | 必須か |
|---|---|---|
| `name` | 文字列 | 必須 |
| `type` | 文字列 | 必須 |

### Policy

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `name` | 文字列 | 必須 |
| `statement` | 文字列 | 必須 |
| `order` | PolicyOrder |  |
| `rationale` | 文字列 | 理由 |
| `basis` | Basis の一覧 |  |

### PolicyOrder

| 項目 | 値 | 必須か |
|---|---|---|
| `before` | 文字列 の一覧 |  |
| `after` | 文字列 の一覧 |  |

### Flow（spec/flows/FLOW-*.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `id` | 文字列 | 必須 |
| `title` | 文字列 | 必須 |
| `status` | 文字列 |  |
| `carries` | 文字列 | 必須 |
| `steps` | FlowStep の一覧 | 必須 |
| `end_to_end` | EndToEnd の一覧 |  |
| `search` | FlowSearch |  |

### FlowStep

| 項目 | 値 | 必須か |
|---|---|---|
| `context` | 文字列 | 必須 |
| `produces` | 文字列 |  |
| `via` | 文字列 |  |

### EndToEnd

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `statement` | 文字列 | 必須 |
| `tolerance` | 数 |  |
| `rationale` | 文字列 | 理由 |

### FlowSearch

| 項目 | 値 | 必須か |
|---|---|---|
| `seed` | 整数 |  |
| `min_lines` | 整数 |  |
| `max_lines` | 整数 |  |
| `min_value` | 数 |  |
| `max_value` | 数 |  |
| `trials` | 整数 |  |

### Feature（spec/features/FEAT-*.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `id` | 文字列 | 必須 |
| `title` | 文字列 | 必須 |
| `purpose` | 文字列 |  |
| `stories` | 文字列 の一覧 |  |
| `status` | 文字列 |  |
| `requirements` | Requirement の一覧 | 必須 |
| `acceptance` | Acceptance の一覧 | 必須 |

### Requirement

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `ears` | 文字列 | 必須 |
| `rationale` | 文字列 | 理由 |
| `basis` | Basis の一覧 |  |
| `touches` | Touches |  |
| `principles` | 文字列 の一覧 |  |

### Touches

| 項目 | 値 | 必須か |
|---|---|---|
| `context` | 文字列 |  |
| `elements` | 文字列 の一覧 |  |
| `flows` | 文字列 の一覧 |  |
| `contracts` | 文字列 の一覧 |  |

### Acceptance

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `requirement` | 文字列 | 必須 |
| `given` | 文字列 | 必須 |
| `when` | 文字列 | 必須 |
| `then` | 文字列 | 必須 |

### Laws（spec/laws.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `laws` | ProjectLaw の一覧 |  |

### ProjectLaw

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `title` | 文字列 | 必須 |
| `forbid` | LawForbid | 必須 |
| `rationale` | 文字列 | 理由 |
| `question` | 文字列 |  |

### LawForbid

| 項目 | 値 | 必須か |
|---|---|---|
| `kind` | 文字列 | 必須 |
| `subject` | 文字列の組 | 必須 |
| `predicate` | 文字列 | 必須 |
| `object` | 文字列の組 |  |

### Polestars（spec/polestars.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `polestars` | Polestar の一覧 |  |

### Polestar

| 項目 | 値 | 必須か |
|---|---|---|
| `pattern` | 文字列 | 必須 |
| `path` | 文字列 | 必須 |

### Change（spec/changes/CHG-*.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `id` | 文字列 | 必須 |
| `title` | 文字列 | 必須 |
| `sources` | 文字列 の一覧 | 必須 |
| `kind` | 文字列 | 必須 |
| `cause` | 文字列 |  |
| `affects` | 文字列 の一覧 | 必須 |
| `rollback` | 文字列 |  |
| `rationale` | 文字列 | 理由 |
| `story` | 文字列 |  |

### Principles（spec/principles.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `principles` | Principle の一覧 | 必須 |

### Principle

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `statement` | 文字列 | 必須 |
| `rationale` | 文字列 | 必須 |
| `stories` | 文字列 の一覧 | 必須 |
| `doubts` | 文字列 の一覧 | 必須 |

### Story（spec/stories/STORY-*.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `id` | 文字列 | 必須 |
| `title` | 文字列 |  |
| `as` | 文字列 | 必須 |
| `want` | 文字列 | 必須 |
| `so_that` | 文字列 | 必須 |
| `questions` | StoryQuestion の一覧 |  |

### StoryQuestion

| 項目 | 値 | 必須か |
|---|---|---|
| `stage` | 文字列 |  |
| `q` | 文字列 | 必須 |
| `a` | 文字列 |  |

### Decision（spec/decisions/ADR-*.md の先頭）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `id` | 文字列 | 必須 |
| `title` | 文字列 | 必須 |
| `relates_to` | 文字列 の一覧 |  |
| `rejected` | RejectedOption の一覧 |  |

### RejectedOption

| 項目 | 値 | 必須か |
|---|---|---|
| `option` | 文字列 | 必須 |
| `reason` | 文字列 | 必須 |

### Observation（spec/observations/OBS-*.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `id` | 文字列 | 必須 |
| `title` | 文字列 | 必須 |
| `source` | 文字列 | 必須 |
| `relates_to` | 文字列 の一覧 |  |
| `measurements` | Measurement の一覧 |  |
| `note` | 文字列 |  |

### Measurement

| 項目 | 値 | 必須か |
|---|---|---|
| `target` | 文字列 | 必須 |
| `value` | 数 | 必須 |

### Quality（spec/strategic/quality.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `goals` | Target の一覧 |  |

### Operations（spec/operations.yaml）

| 項目 | 値 | 必須か |
|---|---|---|
| `format` | 文字列 | 必須 |
| `items` | Target の一覧 |  |

### Target

| 項目 | 値 | 必須か |
|---|---|---|
| `id` | 文字列 | 必須 |
| `statement` | 文字列 | 必須 |
| `status` | 文字列 |  |
| `measured_by` | 文字列 |  |
| `unit` | 文字列 |  |
| `threshold` | Threshold |  |
| `relates_to` | 文字列 の一覧 |  |
| `rationale` | 文字列 |  |

### Threshold

| 項目 | 値 | 必須か |
|---|---|---|
| `min` | 数 |  |
| `max` | 数 |  |
