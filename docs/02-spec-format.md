# 2. 仕様の形式

## 結論

- 仕様は `spec/` に、YAML（機械が読む部分）と Markdown（人が読む説明・設計判断）で置きます。
- 中身は 3 段（戦略設計 → 戦術設計 → 機能仕様）に、**流れ**・**視野**・**法則**・**北極星**・**観測記録**を追加したものです。
- 仕様の要素にはすべて ID を付け、ID は消さず再利用しません。
- この文書の例は、通販の「注文・決済・精算」の 3 つのコンテキストで統一します。

## ファイルの置き方

```
spec/
  harness.yaml                  sdh コマンドの設定（形式の版、sdh コマンドの最低版、除外するパス）
  field.yaml                    視野：検査するコンテキスト・法則・コード（人が審査する）
  strategic/
    context-map.yaml            コンテキストとその関係、コンテキスト間の変換
    glossary.yaml               業務の言葉
    quality.yaml                品質の目標
  contexts/<ctx>/
    model.yaml                  集約・不変条件・値オブジェクト・イベント・方針
  flows/FLOW-*.yaml             流れ：コンテキストをまたぐ業務の道筋
  features/FEAT-*.yaml          機能仕様：要求と受入基準
  laws.yaml                     この案件だけの法則
  polestars.yaml                北極星：真似てよいコード
  operations.yaml               運用（監視・バックアップ・保持期間など）
  observations/OBS-*.yaml       観測記録：運用で分かったこと
  changes/CHG-*.yaml            変更要求：稼働中の仕様を変えるとき
  decisions/ADR-*.md            設計判断の記録
  acceptances.yaml              警告の受容（04 で説明）
  examinations/*.yaml           審査の記録（書いた本人でもできる確認。sdh コマンドだけが書く）
  approvals/*.yaml              承認の記録（書いた人以外による確認。sdh コマンドだけが書く）
  detail/<ID>.md                AI の領域：人が決めたことから導いた詳細（審査・承認の対象外。下で説明）
.sdh/
  visual/*.ndjson               AI の目視を固定したもの（03 で説明）
```

## 人の領域と AI の領域

`spec/detail/` は **AI の領域**、それ以外の `spec/` は **人の領域**です（01 の P7）。人の領域には人が決めたことだけを書き、審査か承認を受けます。AI の領域には、決めたことから導いた詳細を AI が書きます。審査・承認の対象にせず、人は聞きたいときに読みます。

```markdown
---
format: sdh/detail@1
derives_from:                 # この詳細が導かれた人の領域の要素と、書いた時点の指紋
  - { id: FEAT-0012, blob: 3b18e512dba79e4c8300dd08aeb37f8e728b8dad }
  - { id: INV-0001,  blob: 9f2c… }
---
# FEAT-0012 の詳細
（画面の項目の並び、エラーの文言、処理の順番の細部など）
```

- `derives_from` は必須です。どの決定から導いたかが分からない詳細は置きません。
- 人の領域の元のファイルが変わると、その詳細は古くなります（DETAIL-STALE。03）。
- 詳細を書いていて、人が決めるべきことが見つかったら、ここには書かず、問いとして人に出します。
- AI が決めた技術の細部（状態コードの優先順位、入力の形式の細部、置き場所など。01 の P7 の「問わないこと」）は、`## AI が決めたこと` の見出しの下に、決めたことと理由を 1 行ずつ書きます。人は読んで、いつでも覆せます。覆されたら、人の領域に書きます。

## ID の規則

- 形は `<種類>-<4 桁以上の番号>` です（例：`FEAT-0012`、`CHG-0003`）。コンテキスト・集約・値オブジェクトは、ID の代わりに英字の名前を使い、名前を変えるときは旧名を `renamed_from` に残します。
- 受入基準の ID は、機能仕様の ID の後ろに番号を付けます（例：`AC-0012-03`）。テストはこの ID を名前かコメントに書き、sdh コマンドはそれで仕様とテストを結び付けます。
- 廃止するときは消さずに `status: deprecated` にし、後継を `replaced_by` に書きます。
- sdh コマンドが新しいファイルのひな型を作るとき、そのひな型はそのままで `sdh check` を通る形にします（空の項目が必須で、作った直後にエラーになる、ということを起こさないため）。

## 状態

仕様の要素の状態は 4 つです。人が `status` に書くのは、`live` と `deprecated` だけです。

| 状態 | 意味 | どう決まるか | 変え方 |
|---|---|---|---|
| 書く途中 | 書いている途中 | `status` を書かない。部分集合の審査・承認が無いか、失効している | 自由に直してよい |
| 確かめ済み | 審査か承認を受けた・実装前または実装中 | `status` を書かない。部分集合の審査・承認が有効（sdh コマンドが記録から決める） | 直すと審査・承認が失効し、確認し直す |
| live | 本番で稼働中 | `status: live` と書く | 変更要求（CHG）を通してしか変えない |
| deprecated | 廃止 | `status: deprecated` と書く | 消さない |

書く途中か確かめ済みかを人に書かせないのは、`status` を書き換えるとファイルが変わり、その承認が失効してしまうからです。手で書く状態と記録が二重にあると、食い違います（`status: approved` のまま承認が失効している、など）。`status` に `draft`・`approved` を書くと、SPEC-SCHEMA のエラーにします。

## 戦略設計

### context-map.yaml

コンテキスト、その関係、関係ごとの変換を書きます。**変換**とは、あるコンテキストの値を別のコンテキストの値に移すときの規則です（例：注文の金額を決済の金額にするとき、端数をどう扱うか）。

```yaml
format: sdh/context-map@1
contexts:
  - name: ordering
    title: 注文
    status: live
    role: stellar-core        # 任意。SSA の役割：stellar-core（恒星）/ orbital（衛星）
    layers: [domain, application, infrastructure, presentation]
  - name: payment
    title: 決済
    status: live
  - name: settlement
    title: 精算
    status: live
relations:
  - id: REL-0001
    upstream: ordering        # 上流：言葉や値を決める側
    downstream: payment       # 下流：受け取る側
    pattern: customer-supplier
    carries: [Money]          # この関係を通る値オブジェクト
    translations:
      - id: TR-0001
        value: Money
        source: raw            # raw：端数処理前の値から計算し直す / upstream：上流で丸めた値を受け取る
        from: { rounding: half_up, applied_at: per_line }
        to:   { rounding: half_up, applied_at: per_total }
        rationale: 決済代行は合計額しか受け付けないため
  - id: REL-0002
    upstream: payment
    downstream: settlement
    pattern: anticorruption-layer
    carries: [Money]
    translations:
      - id: TR-0002
        value: Money
        source: raw
        from: { rounding: half_up, applied_at: per_total }
        to:   { rounding: floor,   applied_at: per_total }
        rationale: 精算先の会計システムの規約
```

### glossary.yaml

業務の言葉を、コンテキストごとに書きます。同じ言葉がコンテキストによって違う意味になるときは、両方を書いて違いを明示します。

```yaml
format: sdh/glossary@1
terms:
  - term: 金額
    code_name: Money
    meanings:
      - context: ordering
        definition: 明細ごとに税込みで計算した額の合計
      - context: settlement
        definition: 会計システムに計上する額。1 円未満は切り捨て
```

### quality.yaml

品質の目標を、測れる形で書きます（応答時間、可用性、データの保持期間など）。各目標に `measured_by` で、何で測るかを書きます。測る手段が無い目標は、sdh コマンドが「未観測」として出します。

## 戦術設計：contexts/\<ctx\>/model.yaml

```yaml
format: sdh/model@1
context: ordering
value_objects:
  - name: Money
    convention:              # 値の規約：通しのずれ・経路のずれの検査が読む
      unit: JPY
      scale: 0
      rounding: half_up
      applied_at: per_line
aggregates:
  - name: Order
    root: Order
    states: [draft, confirmed, cancelled]
    invariants:
      - id: INV-0001
        statement: 確定した注文の明細は変えられない
        rationale: 決済の承認額と食い違わないようにするため
    commands:
      - name: confirm
        emits: [OrderConfirmed]
events:
  - name: OrderConfirmed
    version: 1               # 公開の契約には版を付ける
    published: true
    fields:                  # 公開の契約の中身。published: true なら必須
      - { name: order_id, type: string }
      - { name: amount,   type: Money }
policies:
  - id: POL-0001
    name: CouponDiscount
    statement: クーポンは、税の計算と決済の承認の前に、割引として合成する
    order: { before: [TaxCalculation, PaymentAuthorization] }
    rationale: 税額と承認額が割引後の額で揃うようにするため
```

- 不変条件・方針には `rationale`（理由）が必須です。理由が法令・契約・規格・内部の規則によるときは、任意の `basis`（根拠）に種類と参照先を書けます（後の「根拠」）。
- 公開するイベント（`published: true`）には、1 以上の `version` と、中身の `fields`（項目の名前と型）が必須です。中身を変えたら版を上げます（CONTRACT-VERSION）。型は自由に書けます（sdh コマンドは文字として比べるだけです）。
- `convention`（値の規約）は、単位・桁・端数処理・端数を処理する時点・暦・時刻の帯・書式などです。通しのずれ・経路のずれの検査はこれを読みます。

## 流れ：flows/FLOW-*.yaml

**流れ**は、業務の値がコンテキストをまたいで進む道筋です。通しのずれの検査は、流れごとに端から端までを通して検査します。2 者ずつ比べるだけでは、通したときに生じるずれが見えないからです。

```yaml
format: sdh/flow@1
id: FLOW-0001
title: 注文から精算まで
status: live
carries: Money
steps:
  - context: ordering
    produces: OrderConfirmed
  - context: payment
    via: REL-0001
  - context: settlement
    via: REL-0002
end_to_end:                   # 通しの約束：端から端まで通して守る約束
  - id: E2E-0001
    statement: 精算額は、注文の明細の税込み額の合計と一致する
    tolerance: 0
    rationale: 顧客への請求額と会計の計上額を一致させるため
```

`end_to_end`（**通しの約束**）が、流れ全体で守るべき約束です。各ステップの規約と変換をつないでこの約束が成り立たなければ、通しのずれです（03 で説明）。

- 2 番目以降のステップには `via`（前のステップから来る関係）が必須です。その関係は、前のステップのコンテキストを上流、このステップのコンテキストを下流に結んでいなければなりません。
- 反例の探索の範囲を既定（03）から変えるときは、任意の `search` に書きます：`seed`（種）・`min_lines`・`max_lines`（明細の件数）・`min_value`・`max_value`（金額）・`trials`（組の数）。

## 機能仕様：features/FEAT-*.yaml

要求は EARS（「〜とき、システムは〜しなければならない」の型）で書き、受入基準は Given/When/Then（前提・操作・結果）で書きます。

```yaml
format: sdh/feature@1
id: FEAT-0012
title: クーポンによる割引
requirements:
  - id: REQ-0012-01
    ears: 利用者が有効なクーポンを適用したとき、システムは税の計算の前に割引を合成しなければならない
    rationale: 税額を割引後の額で計算する法令上の要請
    basis:                    # 任意。理由が拠りどころにする文書（下の「根拠」）
      - { kind: law, ref: 消費税法 第 28 条 }
    touches:                  # 触れる仕様の要素（ピンぼけの検査が読む）
      context: ordering
      elements: [Order, POL-0001]
      flows: [FLOW-0001]
acceptance:
  - id: AC-0012-01
    requirement: REQ-0012-01
    given: 1,000 円の明細 1 件と、10% 割引のクーポンがある
    when: クーポンを適用して注文を確定する
    then: 税込み額は 990 円で、決済の承認額も 990 円である
```

### ピンぼけ

要求の `touches` は、その要求がどこに触れるかの宣言です。sdh コマンドは次のとき「ピンぼけ（SPEC-BLUR）」と警告します。何を作るかがぼやけていて、実装の選択肢が広く開いている状態です。

- `touches` が無い、またはコンテキストしか書いていない
- 値オブジェクトに触れるのに、その値が通る流れを書いていない
- 処理の順序に関わる語（「前に」「後に」「〜してから」）があるのに、`order` を持つ方針を参照していない

警告は禁止ではありません。ピンぼけのまま進めるときは、理由を書いて受け容れます（04 の「警告の受容」）。

## 根拠：basis

**根拠**は、理由（`rationale`）が拠りどころにする、仕様の外の文書です（法令・契約・規格・内部の規則）。理由は自由な文なので、「法令上の要請」と書いてあっても、どの法令のどこかは分かりません。根拠に種類と参照先を書いておくと、その法令や契約が変わったときに、どの要素に影響するかを引けます（04 の「影響範囲」の `sdh impact --basis`）。

```yaml
basis:
  - { kind: law,      ref: 消費税法 第 28 条 }
  - { kind: contract, ref: 決済代行との加盟店契約 第 12 条 }
```

- 書けるのは、要求（`requirements`）・不変条件（`invariants`）・方針（`policies`）・変換（`translations`）の 4 つです。`rationale` と同じ段に書きます。
- **任意**です。書かなくても、エラーにも警告にもなりません。法令や契約で決まっていない要素には書きません。根拠を書かない今までの仕様は、そのまま読めます。
- 1 つの要素に、複数書けます（法令と契約の両方で決まる、など）。
- `kind`（種類）と `ref`（参照先）は、どちらも必須です。`kind` は次の 4 つだけです。

| `kind` | 意味 | `ref` の例 |
|---|---|---|
| `law` | 法令（法律・政令・省令・条例・告示など、国や自治体が定めるもの） | 消費税法 第 28 条 |
| `contract` | 契約（顧客・他社との契約、仕様書、合意した取り決め） | 決済代行との加盟店契約 第 12 条 |
| `standard` | 規格（JIS・ISO・業界の標準など、団体が定めるもの） | JIS X 0401 |
| `internal-rule` | 内部の規則（社内の規程・運用の決まり） | 経理規程 3.2 |

- `ref` は、文書の名前を先に、条や節を後に書きます（例：`消費税法 第 28 条`）。`sdh impact --basis` は、指定した文字列を `ref` に含むものを探すので、文書の名前で引けば、その文書のどの条を根拠にする要素もまとめて引けます。同じ文書は、仕様の中で同じ名前で書きます（「消費税法」と「消費税の法律」のように揺れると、引くときに漏れます）。
- sdh コマンドが見るのは形だけです。参照先の文書が実在するか、その解釈が正しいかは検査しません。法令・契約の解釈は、人が決めることです（01 の P7）。AI は、条文を推測で書きません。
- 根拠を足したり変えたりすると、その要素は変わったことになります。稼働中（live）の要素なら、変更要求が要ります。

## 視野：field.yaml

視野は、次の 2 つを決めます。sdh コマンドが検査するもの（どのコンテキストの、どのコードを、どの法則で検査するか）と、検査の対象外と明記するもの（視野外。`out_of_field`）です。視野外のものは検査しないので、エラーも警告も出しません（問題が無いという意味ではありません）。デベロッパーが審査し、戦術設計の承認でヒューマンレビュアーが確認し直します。

```yaml
format: sdh/field@1
contexts: [ordering, payment, settlement]
laws: [builtin/*, project/*]
flows: [FLOW-*]
code:
  include: [src/**]
  exclude: [src/legacy/**]
  readers:                     # 言語ごとの読み方。望遠鏡（sdh コマンドが機械で読む）が使える言語は telescope
    - { lang: go,         by: telescope }
    - { lang: java,       by: telescope, encoding: utf-8 }
    - { lang: typescript, by: telescope, tsconfig: tsconfig.json }
    - { lang: python,     by: telescope }
    - { lang: netcobol,   by: telescope, encoding: shift_jis, format: fixed,
        copybook_paths: [src/cobol/copy] }
  contexts:                    # コードの場所と、コンテキスト・層の対応
    - { match: "src/ordering/domain/**",         context: ordering,   layer: domain }
    - { match: "src/ordering/infrastructure/**", context: ordering,   layer: infrastructure }
    - { match: "src/cobol/STL*.cbl",             context: settlement, layer: domain }
out_of_field:                  # 視野外：理由と一緒に書く
  - item: 外部の決済代行の内部の端数処理
    reason: ソースが無く、観測できない
```

- `readers` の `by` は、`telescope`（望遠鏡）か `visual`（目視）です。望遠鏡が読めるのは Go・Java・TypeScript・Python・NetCOBOL・Rust の 6 言語と、Cedar のスキーマです（03 の「望遠鏡が読む言語」）。それ以外の言語は `visual` にし、そのファイルの拡張子を `extensions` に書きます（例：`{ lang: csharp, by: visual, extensions: [.cs] }`）。
- `encoding` は、ソースの文字コードです。NetCOBOL や古い Java のソースは Shift_JIS のことが多いので、言語ごとに書けるようにします。既定は UTF-8 です。
- `contexts` は、コードのどの場所がどのコンテキスト・層に属するかの対応です。言語によって部品の単位（パッケージ・モジュール・プログラム）が違うので、場所で対応させます。どの対応にも一致しないコードは、部品内のずれの法則で判定できないので、未観測（理由：コンテキストの対応が無い）として出します。
- NetCOBOL のように型の無い言語では、仕様の集約・値オブジェクトの名前とコードの名前を照合するために、命名の規則を `code.names` に書きます（例：`{ lang: netcobol, aggregate: Order, program: "ORD*" }`、値オブジェクトなら `value_object:`）。`program` はプログラムの名前（PROGRAM-ID）のパターンで、大文字と小文字は区別しません。書かなければ、名前の照合（MODEL-CODE-NAME）は未観測になります。
- `out_of_field`（視野外）には、このシステムの動作に関わるのに、sdh コマンドが検査できないものを書きます。sdh コマンドの結果を読む人が「これも検査してある」と思い込まないようにするためです。理由には、なぜ検査できないかと、代わりにどこで確認するかを書きます。書いたものは、出力の「主張しないこと」に必ず載ります。
  - 書くものの例：外部のライブラリやサービスの内部の振る舞い、運用で登録するデータ、sdh コマンドが読めない設定ファイル、ほかの案件との食い違い、コンテキストへの対応が無い共通の部品。
  - 書かないもの：案件としてやらないこと、まだ決まっていないこと、将来の方式の変更。これらは sdh コマンドが検査するかどうかの話ではないので、設計判断（`decisions/ADR-*.md`）に書き、仕様を変えるときに変更要求で入れます。

## 法則：laws.yaml

sdh コマンドが持つ組み込みの法則（03 で一覧）に加えて、案件だけの法則を、閉じた小さな書き方で宣言します。書き方を閉じるのは、同じ入力なら同じ結果を保つためです（任意のプログラムは書かせません）。

```yaml
format: sdh/laws@1
laws:
  - id: LAW-0001
    title: 精算は注文を直接呼ばない
    forbid:
      kind: relation
      subject: { context: settlement }
      predicate: depends_on
      object: { context: ordering }
    rationale: 精算は決済を通して金額を受け取るため
    question: 精算が注文の情報を必要とした理由は何ですか。決済を通して受け取れない事情がありますか
```

`question` は、違反が見つかったときに設計者に返す問いです（01 の P6）。省略すると、sdh コマンドが法則の種類ごとの決まった問いを付けます。

`subject` と `object` は、コンテキストの名前のほかに、`context-map.yaml` の `role` と、層（`layer`）でも選べます（例：`subject: { role: orbital }`）。

- 法則は、仕様の観測事実とコードの観測事実の両方に当てはめます。たとえば上の LAW-0001 は、`context-map.yaml` に精算から注文への関係を宣言しても、コードで精算のパッケージが注文のパッケージを import しても、違反になります。
- `object` は、依存（`relation`）のように行き先がある観測事実で使います。行き先の無い種類（`component` など）は、`subject` だけで選びます。

**SSA の法則の雛形**：SSA（constitution の StellarSystemArchitecture）を採る案件のために、恒星・衛星の原則を法則にした `laws.yaml` の雛形を配ります（06 の Q7 の 4 つ）。sdh コマンドには組み込まず、案件が雛形を取り込んだときだけ検査します。`role` を書かない案件、雛形を取り込まない案件には影響しません。雛形は `templates/ssa-laws.yaml` です。段 3 で確認した結果、今の閉じた書き方で表せたのは ORBIT-NO-REVERSE（恒星のドメイン層を「内部」とみなす近似）だけでした。残りの 3 つは、仕様の形式を広げず、AI レビュアー（domain-reviewer）の観点に回します（06 の Q10）。形式を広げると、SSA を採らない案件にも重さが及ぶからです。

## 北極星：polestars.yaml

型ごとに、迷ったときに目指す、真似てよいコードを登録します。実装の skill は、書き始める前に北極星を読みます。sdh コマンドは、北極星そのものが法則に違反していないかを毎回検査します。

```yaml
format: sdh/polestars@1
polestars:
  - pattern: aggregate
    path: src/ordering/domain/order.go
  - pattern: anticorruption-layer
    path: src/settlement/infrastructure/payment_acl.go
```

## 観測記録・変更要求・設計判断

### observations/OBS-*.yaml

運用で分かったことを、出典と一緒に記録します（障害、問い合わせ、計測の結果）。どの仕様の要素に関わるかを `relates_to` に書きます。

```yaml
format: sdh/observation@1
id: OBS-0007
title: 月次の精算で 1 円の差が出る
source: 問い合わせ 2026-10-31（経理）   # 出典。必須
relates_to: [TR-0002, FLOW-0001]
note: 10 月は 3 件。いずれも端数が .5 ちょうどの明細を含む
```

### changes/CHG-*.yaml

稼働中（live）の仕様を変えるときに使います。

```yaml
format: sdh/change@1
id: CHG-0003
title: 精算の端数処理を注文と揃える
sources: [OBS-0007]           # 出典：観測記録か課題。必須
kind: modify                  # add / modify / shrink / remove
affects: [TR-0002, FLOW-0001] # 必須。空なら check がエラー
rationale: 月次で 1 円の差が出ており、照合の手作業が発生している
```

`shrink`（縮小）と `remove`（削除）も、追加と同じ手順と承認で扱います。

### decisions/ADR-*.md

設計判断を、背景・選んだもの・選ばなかったもの・結果の形で書きます。法則の例外を認めるときは、例外の宣言から ADR を参照します。

## 閉じた語彙

次の項目は、決まった値しか書けません。広げるときは形式の版を上げます。

| 項目 | 使える値 |
|---|---|
| `status` | live・deprecated（書く途中・確かめ済みは書かない） |
| コンテキストの `role` | stellar-core・orbital |
| 関係の `pattern` | customer-supplier・conformist・anticorruption-layer・open-host-service・published-language・shared-kernel・partnership・separate-ways |
| 変換の `source` | raw・upstream |
| 視野の `readers` の `by` | telescope・visual（telescope のときの `lang` は go・java・typescript・python・netcobol・rust・cedar） |
| 視野の `readers` の `encoding` | utf-8・shift_jis・euc-jp |
| NetCOBOL の `format` | fixed・free |
| 変更要求の `kind` | add・modify・shrink・remove |
| 根拠（`basis`）の `kind` | law・contract・standard・internal-rule |
| 法則の `forbid` の `kind` | 03 の観測事実の種類 |
| 法則の `subject`・`object` の選び方 | context・role・layer |

`spec/` の中で、決まった置き場所（「ファイルの置き方」）以外に置いた YAML は、検査されないまま残るのを防ぐため、SPEC-SCHEMA のエラーにします。形をまだ決めていない `quality.yaml`・`operations.yaml`・`acceptances.yaml` は、形を検査せず、未観測として出します。

## 形式の版

- 各ファイルの先頭の `format: sdh/<種類>@<版>` で形式の版を示します。
- 形式を変えるときは版を上げ、旧い版から新しい版へ移す手順を sdh コマンドに入れます（`sdh migrate`）。
