# 2. 仕様の形式

## 結論

- 仕様は `spec/` に置きます。機械が読む部分は YAML、人が読む説明と設計判断は Markdown で書きます。
- 仕様は 3 段（戦略設計 → 戦術設計 → 機能仕様）です。これに、**流れ**・**検査範囲**・**法則**・**手本コード**・**目標**（品質の目標と運用の項目）・**観測記録**などを加えています。
- 仕様の要素は、ID か英字の名前で指します。ID は削除せず、再利用しません。
- 形式に無い項目、必須の項目の書き漏れ、決まった値以外の値は、`sdh check` が SPEC-SCHEMA（仕様の形を検査する法則）のエラーにします。無い要素を指しているときは、SPEC-ID（ID と参照を検査する法則）のエラーにします。

用語は [00-terms.md](00-terms.md)、法則は [03-facts-and-laws.md](03-facts-and-laws.md) で説明しています。この文書の例は、通販の「注文・決済・精算」の 3 つのコンテキスト（業務を分けた範囲）で統一します。

## ファイルの置き方

```
spec/
  harness.yaml                  sdh コマンドの設定（最低限必要な sdh のバージョン、一人で通す条件、見直しを提案する目安）
  field.yaml                    検査範囲：検査するコンテキスト・法則・コード（人が審査する）
  strategic/
    context-map.yaml            コンテキストとその関係、コンテキストの間の変換
    glossary.yaml               業務の用語
    quality.yaml                品質の目標（しきい値・測る手段・関わる要素）
  external/<ctx>/               外部のシステムの仕様書のコピー
  contexts/<ctx>/
    model.yaml                  集約・不変条件・値オブジェクト・イベント・方針
  flows/FLOW-*.yaml             流れ：コンテキストをまたぐ業務の処理の順序
  features/FEAT-*.yaml          機能仕様：要求と受入基準
  laws.yaml                     この案件だけの法則
  polestars.yaml                手本コード：真似てよいコード
  operations.yaml               運用の項目（監視・バックアップ・保持期間など。形は品質の目標と同じ）
  observations/OBS-*.yaml       観測記録：運用や、移行の調査で分かったこと
  changes/CHG-*.yaml            変更要求：稼働中の仕様を変えるとき
  decisions/ADR-*.md            設計判断の記録
  stories/STORY-*.yaml          ストーリー：誰として・何をしたい・なぜなら（何を作るかを決めるもと）
  detail/<ID>.md                AI の領域：人が決めたことから導いた詳細（審査・承認の対象外）
  examinations/*.yaml           審査の記録（書いた本人でもできる確認）
  approvals/*.yaml              承認の記録（書いた人以外による確認）
  reviews/*.yaml                AI レビューの記録（一人で通すときの証拠）
  resolutions/*.yaml            要判断事項ごとの対処の記録
  acceptances.yaml              警告の受容の記録
  risks.yaml                    人が容認したリスクの記録
  restarts.yaml                 工程の見直しの記録
  delegations.yaml              審査・承認を AI の合議に任せた記録
  panels/*.yaml                 AI の合議の票の記録
.sdh/
  visual/*.ndjson               AI の目視を固定したもの
  attest/                       テストの受領証
  env/<環境の名前>.json         環境の記録：環境契約を、その環境で確認した結果
demo/
  product.yaml・product.html    製品のデモの台本と、sdh demo が作る HTML
  story-<STORY>.yaml・.html     ストーリーのデモの台本と HTML（最新）
  story-<STORY>-initial.yaml・.html  ストーリーのデモの初期版（sdh demo が残す。書き直さない）
  change-<CHG>.yaml・.html      変更点のデモの台本と HTML
  audio/<台本の名前>/*.mp3      読み上げの音声（sdh demo が VOICEVOX で作る。git に入れない）
  assets/                       デモで見せる画像（要るスライドだけ。初期版の画像は assets/initial/<STORY>/）
```

- `examinations/` から `panels/` までの 8 つと `.sdh/attest/`・`.sdh/env/` は、**sdh コマンドだけが書く記録**です。人も AI も手で書きません。それぞれの形と使い方は [04-tool.md](04-tool.md) にあります。
- `spec/` の中で、上の決まった場所以外に置いた YAML（拡張子が `.yaml` か `.yml`）は、SPEC-SCHEMA のエラーにします。検査されないまま残るのを防ぐためです。`spec/external/` の下は相手の仕様書を置く場所なので、対象にしません。
- `acceptances.yaml` を読めないときは、エラーにせず、未観測（検査できなかったこと）として出します。
- 製品のデモの台本は、以前の名前の `demo/full.yaml` も読みます。

## 人の領域と AI の領域

`spec/detail/` は **AI の領域**、それ以外の `spec/` は **人の領域**です。人の領域には人が決めたことだけを書き、審査か承認を受けます。AI の領域には、決めたことから導いた詳細を AI が書きます。審査・承認の対象にせず、人は知りたいときに読みます（分ける理由は [01-method.md](01-method.md) の P7）。

```markdown
---
format: sdh/detail@1
derives_from:                 # この詳細のもとになった人の領域の要素と、書いた時点のハッシュ値
  - { id: FEAT-0012, blob: 3b18e512dba79e4c8300dd08aeb37f8e728b8dad }
  - { id: INV-0001,  blob: 9f2c… }
---
# FEAT-0012 の詳細
（画面の項目の並び、エラーの文言、処理の順番の細部など）
```

- `derives_from` は必須です。どの決定から導いたかが分からない詳細は置きません。`blob` は、その要素を書いたファイルの git のブロブ ID（git がファイルの内容から計算するハッシュ値。`git hash-object <ファイル>` で求まる）です。
- 人の領域の元のファイルが変わると、その詳細は古くなります（DETAIL-STALE の警告）。
- 詳細を書いていて、人が決めるべきことが見つかったら、ここには書かず、問いとして人に出します。
- AI が決めた技術の細部（状態コードの優先順位、入力の形式の細部、ファイルの場所など）は、`## AI が決めたこと` の見出しの下に、決めたことと理由を 1 行ずつ書きます。人は読んで、いつでも覆せます。覆されたら、人の領域に書きます。

## 原則（spec/principles.yaml）

複数の要望に共通して、何があっても守ることを書きます。このファイルが無い案件は、原則の扱いをしません。

```yaml
format: sdh/principles@1
principles:
  - id: PRN-0001-KEEP
    statement: 利用者のデータは、確認なしに削除しない
    rationale: 削除したデータは復元できない
    stories: [STORY-0001]
    doubts: []        # 迷った点。無ければ空の一覧
```

- 欄はすべて必須です。`stories` は 1 つ以上で、`spec/stories/` にあるストーリーを指します。
- 要求は `principles: [PRN-0001-KEEP]` で参照します。参照する原則が無ければ SPEC-ID のエラーです。
- 確定するのは人だけです（`sdh examine principles`）。記録は文のハッシュ値を持ちます。文を直すか原則を削除すると、その原則を参照する機能仕様と、実装と検証の確認が失効します。理由・迷った点・ストーリーを直しても失効しません。
- 確定した原則を、受入基準を持つ要求が 1 件も参照していなければ、PRINCIPLE-UNCHECKED の警告が出ます。

## ID の規則

ID の形は `<種類>-<番号>-<キーワード>` です（例：`FEAT-0X54G1A8-COUPON`、`CHG-0003-ROUNDING`）。

- **番号**は、次のどちらかです。
  - `sdh` コマンドが付ける 8 文字の番号（例：`0X54G1A8`）。作った日時をミリ秒まで表したもので、文字の順に並べると、作った順になります。先頭は数字で、数字と英大文字を使います。数字と見間違えやすい I・L・O と、U は使いません。
  - 4 桁以上の数字（例：`0012`）。0.12.6 までの `sdh new` が付けた番号です。今までどおり読めるので、付け直しません。
- **番号は自分で考えず、`sdh` コマンドに付けさせます。** ファイルを作る要素は `sdh new <種類>`、ファイルの中に手で書く要素（PRN・INV・POL・LAW・REL・TR・E2E・ENV・QLT・OPS）は `sdh new id <種類>` を使います（下の「番号の付け方」）。
- **キーワード**は、その要素が何のためのものかを表す英大文字の語です。`-` で区切って複数の語にしてもかまいません（例：`SELF-UPDATE`）。番号だけでは、図や表、ほかのファイルから参照したときに何の要素か分からないため、新しく付ける ID には必ず付けます。キーワードの無い ID（`FEAT-0012`）も読めます。
- 同じ番号を、キーワードを変えて 2 度使うことはできません（SPEC-ID のエラー）。キーワードを変えるときは、ID を参照している所も合わせて書き換えます。
- ファイルに書く要素の ID は、ファイル名と一致させます（SPEC-ID）。
- **要求と受入基準の ID** は、機能仕様の番号の後ろに 2 桁以上の番号を付け、その後ろに、その要求を表すキーワードを付けます（例：`REQ-0012-03-EXPIRED`、`AC-0012-03-EXPIRED`）。機能仕様のキーワードは繰り返しません。
- テストには、受入基準の ID を名前かコメントに書きます。sdh コマンドは、これで仕様とテストを結び付けます。結び付けには番号の部分（`AC-0012-03`）だけを使うので、テストにはキーワードを書いても書かなくてもかまいません。
- 品質の目標の ID は `QLT-`、運用の項目の ID は `OPS-` で始めます（例：`QLT-0001`、`OPS-0001`）。
- 環境契約の ID は `ENV-` で始めます（例：`ENV-0001-HARDLINK`）。テストには、受入基準と同じように、環境契約の ID も書きます。番号の部分だけで結び付けるのも同じです。
- コンテキスト・集約・値オブジェクトは、ID の代わりに英字の名前を使います。
- 廃止するときは削除せず、`status: deprecated` にします。

`sdh new` は、ID の付いたひな型を作ります。`--key <キーワード>` で、キーワードを付けられます（例：`sdh new feature --key COUPON` → `FEAT-0X54G1A8-COUPON`）。ひな型は、作った直後でも `sdh check` を通る形にしてあります。

### 番号の付け方

| 付けるもの | 付け方 |
|---|---|
| ファイルを作る要素（STORY・FEAT・FLOW・CHG・OBS・ADR） | `sdh new <種類> --key <キーワード>` |
| ファイルの中に書く要素（PRN・INV・POL・LAW・REL・TR・E2E・ENV・QLT・OPS） | `sdh new id <種類> --key <キーワード>` が出す ID を書く（例：`sdh new id INV --key KEEP-ORDER` → `INV-0X54G1A8-KEEP-ORDER`）。ファイルは作らない |
| 要求と受入基準（REQ・AC） | 機能仕様の番号の後ろに、その機能仕様の中で使っていない 2 桁以上の番号を手で付ける |

`sdh` コマンドは、端末の時刻から番号を求めます。同じ種類の番号と重なれば、次のミリ秒の値にします。使えるのは 2036 年 11 月 20 日までです。端末の時計が 2026 年より前か、この日より後を指していると、番号を付けずにエラーにします。

**ブランチを分けて並行に作業するとき**は、次のようになります。

- 別々のブランチで要素を作っても、作った時刻が違うので、番号は重なりません。`sdh` コマンドは、ほかのブランチの番号を調べません。同じ種類の要素を作ったときの端末の時計の値が、23 ミリ秒未満の差しか無いときだけ、重なることがあります（時計を戻したときや、PC ごとに時計がずれているときも、値で決まります）。
- 重なったままマージすると、`sdh check` が SPEC-ID のエラーにします。後からマージするほうの番号を付け直します。
  1. 新しい番号を求めます。ファイルを作る要素は、`sdh new <種類>` で新しいファイルを作って中身を移し、元のファイルを消します。ほかは `sdh new id <種類>` を使います。
  2. 要素の ID と、それを参照している所（仕様・詳細・テスト・デモの台本）を書き換えます。機能仕様の番号を変えるときは、中の要求・受入基準の番号と、テストに書いた受入基準の番号も変えます。
  3. ファイルが変わった工程成果物は、審査・承認が失効するので、確認し直します。ストーリーの番号を変えたときは、委任が前の ID を指したままになるので、人が `sdh delegate` で任せ直します。
- 0.12.6 までに付けた 4 桁の番号は、ブランチを分けると同じ番号になることがありました。残っているブランチで重なったときも、同じように直します。
- **同じ機能仕様に、2 つのブランチで要求か受入基準を足したとき**は、番号（`REQ-0012-04` の `04`）が重なることがあります。後からマージするほうを、使っていない番号に変え、受入基準の `requirement` と、テストに書いた番号も合わせて変えます。テストの番号を変え忘れると、違う受入基準のテストとして数えられます。`sdh check` はこれに気づけないことがあるので、マージの後に、受入基準とテストの組を見直します。
- 環境契約の番号を変えたときも同じです。テストに前の番号が残っていて、その番号の環境契約が別にあると、違う環境契約の結果として記録されます。`.sdh/env/` の前の結果も、新しい番号には引き継がれないので、`sdh env attest` で確認し直します。

**0.12.6 以前の sdh は、8 文字の番号を読めません**（ID の形が違う、というエラーになります）。0.12.7 に上げるときは、次をまとめて行います。

- 同じリポジトリで作業する全員の sdh と、CI の sdh（`.github/workflows/` のワークフローに書いたタグ）を、同じバージョンに上げます。
- 環境契約を使っているなら、`templates/github/sdh-environment.yml` をコピーし直します（環境の名前・テストのコマンドなど、案件で直した所は移します）。古いままだと、8 文字の番号の記録を合わせられません。
- 環境契約を指すテストの名前を見て、番号の後ろに `_` の無いもの（`env_0001sha2`）があれば、`_` を入れます（03 の「環境契約の ID の書き方」）。

4 桁の番号と 8 文字の番号は、混ざっていてもかまいません。キーワードの無い ID を番号の順に並べる一覧では、4 桁の番号が先になります。ID やファイル名を文字の順に並べる所では、先頭から 1 文字ずつ比べるので、`1000` 以上の数字の番号より 8 文字の番号が前になることがあります（例：`CHG-0X54G1A8` は `CHG-1000` より前）。`CHG-1000` 以上の変更要求がある案件で、新しい変更要求がこのように前になると、いつの作業かの印が無い古い委任では、新しい変更要求の確認が済んでも、委任が終わりません。そのときは、人が `sdh delegate --revoke` で委任をやめます。

## 状態

仕様の要素の状態は 4 つです。人が `status` に書くのは、`live` と `deprecated` だけです。

| 状態 | 意味 | どう決まるか | 変え方 |
|---|---|---|---|
| 書く途中 | 書いている途中 | `status` を書かない。工程成果物（工程ごとに人がまとめて確認するもの）の審査・承認が無いか、失効している | 自由に直してよい |
| 確認済み | 審査か承認を受けた。実装前または実装中 | `status` を書かない。工程成果物の審査・承認が有効（sdh コマンドが記録から決める） | 直すと審査・承認が失効し、確認し直す |
| live | 本番で稼働中 | `status: live` と書く。`status` の欄が無い要素の決め方は、03 の「稼働中の仕様の変更」 | 変更要求（CHG）を通してしか変えない |
| deprecated | 廃止 | `status: deprecated` と書く | 削除しない |

書く途中か確認済みかを人に書かせないのは、`status` を書き換えるとファイルが変わり、その承認が失効してしまうからです。手で書く状態と記録が二重にあると、食い違いも起きます（`status: approved` のまま承認が失効している、など）。`status` に `draft` か `approved` を書くと、SPEC-SCHEMA のエラーにします。

## 戦略設計

### context-map.yaml

コンテキスト、その関係、関係ごとの変換を書きます。**変換**とは、あるコンテキストの値を別のコンテキストの値に移すときの規則です（例：注文の金額を決済の金額にするとき、端数をどう扱うか）。

```yaml
format: sdh/context-map@1
name: 店舗注文システム                              # このシステムの名前（図・資料・一覧で使う。フォルダーやリポジトリの名前は使わない）
purpose: 店舗の注文を受けて、決済と精算までを行う   # このシステムの目的を 1 文で（最初のページと、どの概要の先頭にも出る）
background: |                                       # なぜ作るのか。困りごと・きっかけ・作らないと何が起きるか
  店舗ごとに手作業で精算していて、月末に 1 日かかり、毎月のように 1 円単位のずれが出ていた。
  ずれの原因を追えないまま、本部が差額を手で埋めている。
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
    rationale: 決済は注文の金額をそのまま受け取る   # 任意。この関係（とその向き）にした理由。両方向の関係のときは特に書く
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

- 関係にも、任意の `status`（`live` か `deprecated`）を書けます。
- **必須**：コンテキストの `name`、関係の `id`・`upstream`・`downstream`・`pattern`、変換の `id`・`value`・`source`・`from`・`to`。変換の `rationale`（理由）が無ければ、SPEC-RATIONALE（理由を検査する法則）のエラーになります。
- `purpose`（目的）と `background`（背景）は、設計のすべての判断の根拠です。書いていないと、後で機能を追加する・やめるときに判断できません。そのため、書いていなければ、戦略設計の審査で問います（要判断事項の S8。[04-tool.md](04-tool.md) の「審査と承認」）。AI は推測で埋めず、作ることを決めた人に聞いて書きます。

### 外部のシステムとの約束

**外部のシステム**とは、このシステムが接続するのに、ソースを観測できない相手（他社の API、別の案件のシステムなど）です。相手の内部は検査できませんが、相手との約束（どの操作を、どの項目で使うか）は、このシステムの動作を決めます。そこで、相手の仕様書の**コピー**をリポジトリに置き、前提にしている相手のバージョンと、コピーの**ハッシュ値**（内容から計算した値。sha256）を仕様に書きます。

```yaml
contexts:
  - name: payment-gateway
    title: 決済代行
    external:
      provider: 決済代行 A 社                                # 相手
      version: "2.3"                                        # 前提にしている相手のバージョン
      snapshot: spec/external/payment-gateway/openapi.yaml  # 相手の仕様書のコピー
      digest: sha256:9f2c…                                  # コピーのハッシュ値（sha256: の後に 16 進数 64 桁）
      source: https://pay.example.com/openapi.yaml           # 任意。コピーの取得元（CI が取得し直すときに使う）
      uses:                                                 # 使っている操作・イベントと、使う項目
        - name: authorize
          type: AuthorizeRequest    # 翻訳する層で、この操作の項目をやり取りするコードの型の名前
          fields:
            - { name: order_id, type: string }
            - { name: amount,   type: integer }
relations:
  - id: REL-0003
    upstream: payment-gateway
    downstream: ordering
    pattern: anticorruption-layer   # 相手の用語を持ち込まないなら anticorruption-layer、そのまま合わせるなら conformist
```

- **必須**：`provider`・`version`・`snapshot`・`digest` と、1 つ以上の `uses`。`uses` ごとに `name`・`type` と、1 つ以上の `fields`。書き漏れると、何も出力せずに照合が省略されてしまうので、SPEC-SCHEMA のエラーにします。`source` だけは任意です。
- コピー（`snapshot`）は `spec/external/` の下に置きます。形は相手が決めるので、OpenAPI・GraphQL のスキーマ・PDF など、何でもかまいません。sdh コマンドは内容を読まず、ハッシュ値だけを求めます（例外は、下の「ほかの案件のシステムとつなぐ」）。
- **sdh コマンドは、コピーを取得しません。** ネットワークに接続しないためです。取得し直すのは、人か CI です。CI のひな型（`templates/github/sdh-external.yml`）は、`source` から定期的に取得し直し、変わっていれば PR を作ります（04 の「[外部の写しを取り直す](04-tool.md#外部の写しを取り直すexternal)」）。
- 外部のシステムの内部の振る舞い（相手がどう端数を処理するか、など）は、検査対象外（`field.yaml` の `out_of_field`）に書きます。

外部のシステムは、次の法則が検査します。どれも、`field.yaml` の `laws` に書かなくても必ず実行します。`external` を書いたこと自体が検査の求めであり、`laws` に書き忘れて検査されなくなるのを防ぐためです。

- **EXTERNAL-SNAPSHOT**：コピーのハッシュ値が `digest` と違うか、コピーが無ければエラーにします。コピーを取得し直して相手の変更に気づいたら、変わった部分を確認し、`version`・`uses`・`digest` を直します。相手の約束の解釈は、人が決めます。影響する範囲は、この外部を上流にする関係から `sdh impact REL-…` で調べられます。
- **EXTERNAL-REFRESH**：コピーを取得し直す手段が無いと、相手の変更に気づけません。そのため、`source` の無い外部があるときと、`source` はあるのに `sdh external list` を呼ぶワークフローが `.github/workflows/` に無いときに警告します。人が手で取得し直す・ほかの CI で取得し直すと決めたなら、その理由で受け容れます（`sdh accept`）。
- **EXTERNAL-ACL-FIELDS**：`uses` の `fields` を、`type` に書いた型の項目と照合します。
  - `fields` にある項目を型が持っていなければエラー、`fields` に無い項目を型が持っていれば警告です。
  - 名前は、大文字と小文字、`_` と `-` を区別せずに比較します（`order_id`・`orderId`・`OrderID` は同じ）。型に送受信の名前（Go のタグ `json:"…"`、Java の `@JsonProperty`、Rust の `#[serde(rename = "…")]`、Python の `Field(alias=…)` など）があれば、その名前で比較します。項目の型（`string`・`integer` など）は比較しません。
  - 型の項目を読めるのは、Go・Java・TypeScript・Python・Rust です。型の本体に直接書いた項目だけを読み、継承・埋め込みの項目は読みません。
  - 型が検査範囲のコードに見つからないときは警告です。型の名前を変えたのに `type` を直し忘れると、照合が行われなくなるためです。まだ書いていない・読めない言語なら、受け容れます。項目を読めない形の型（列挙・別名など）と、項目を読めない言語（NetCOBOL など）の型は、未観測として出します。
  - 型の名前は、用語集の `code_name` と同じく、戦略設計で AI が決めて書きます。

#### 外部に公開しているもの（公開契約）

このシステムの外にいる人やプログラムが使うもの（コマンド・API・設定・配布するファイルなど）を、`context-map.yaml` の `public_contracts` に書きます。変えるとシステムの外の利用者に影響が出るものを、変える前に見分けるためです。

```yaml
public_contracts:
  - name: 注文の API
    kind: Web API
    contexts: [ordering]            # 任意。担当するコンテキスト
    document: https://example.com/api   # 任意。詳しい説明の場所
    items:
      - name: POST /orders
        description: 注文を受ける
        data: 注文の ID（文字列）と、明細ごとの税込み額（整数・円）   # やり取りするデータの型と内容
        change_risk: 額を税抜きや小数に変えると、使う側はエラーにならないまま、合計の額を誤る   # 変えるリスク
```

- **必須**：`name`・`kind`・`items`。`items` ごとに `name`・`description`・`data`・`change_risk`。
- 何も公開していなければ、空の一覧（`public_contracts: []`）を書きます。欄そのものが無いと、戦略設計の審査で問います（要判断事項の S9）。
- 誰が使っているかは書きません。公開したものは、公開する側が何もしなくても使われるので、使う人やプログラムを把握できないためです。依存は、使う側に書きます（要求の `touches` の `contracts` と、`external_contracts` の `contexts`）。
- 誰が使っているかを把握できなくても、データの型と内容から、変えたときのリスクは想定できます。`change_risk` には、次の表から当てはまるものを選び、そのデータの言葉で具体的に書きます。

  | 変え方 | 使う側で起きること |
  |---|---|
  | 項目・コマンド・オプションを削除する、名前を変える | 読み取りや呼び出しが失敗する |
  | 型を変える（数値を文字列にする、1 件を一覧にするなど） | 読み取りが失敗する。型を区別しない言語では、誤った値のまま処理が進む |
  | 必須の入力を増やす、受け付ける値の範囲を狭める | 今までの呼び出しが拒否される |
  | 区分や状態の値を増やす | 使う側が知らない値を処理できない |
  | 値が無い場合（null・空）を新しく作る | 値がある前提の処理が失敗する |
  | 単位・桁・端数処理・税の扱い・時間帯を変える | エラーにならないまま、金額や日時を誤る（気づくのが遅れるので、いちばん危険） |
  | ID の形や、同じものを指す規則を変える | 使う側が保存した ID で検索できなくなる。別のものと取り違える |
  | 並び順・件数の上限・既定値を変える | 順序や件数を前提にした処理で、抜けや重複が起きる |
  | 個人情報や秘密の項目を追加する | 使う側の記録や画面に残り、漏えいの原因になる |

- 書いた内容は、戦略設計の概要と全文に表示します。項目がコードに実際にあるかは、sdh コマンドは検査しません。
- コンテキストの間やほかの案件へ渡すイベントは、ここではなく `model.yaml` の `published: true` に書きます。

#### ほかの案件のシステムとつなぐ

相手も sdh で作っている案件なら、相手の `model.yaml` をそのままコピーにできます。複数の案件をまたぐ大きなシステムで、案件どうしの約束を検査するための仕組みです。

- **提供する側**は、特別なことをしません。ほかの案件に渡すイベントを `published: true` にし、バージョン（`version`）と項目（`fields`）を書いてコミットします。項目を変えたのにバージョンを上げていなければ、提供する側の CONTRACT-VERSION がエラーにします。
- **利用する側**は、提供する側の `model.yaml` をコピーし、`uses` に使うイベントを書きます。

```yaml
  - name: shop
    title: 店舗注文システム（別の案件）
    external:
      provider: 店舗注文システムの案件
      version: "1"
      snapshot: spec/external/shop/model.yaml
      digest: sha256:…                    # sdh external list が出す「コピーのハッシュ値」
      source: https://raw.githubusercontent.com/<組織>/<リポジトリ>/main/spec/contexts/ordering/model.yaml
      uses:
        - name: ordering.OrderConfirmed   # イベントの名前か、コンテキスト.名前
          type: ShopOrderConfirmed        # 翻訳する層で、このイベントを受け取るコードの型の名前
          version: 1                      # 前提にするイベントのバージョン。コピーが model.yaml のときは必須
          fields:
            - { name: order_id, type: string }
            - { name: amount,   type: Money }
```

- コピーの `format` が `sdh/model@…` なら、sdh は、公開するイベント（`published: true`）だけを読みます。
- ハッシュ値（`digest`）は、ファイル全体ではなく、公開するイベントの部分だけから求めます。相手が公開しない集約や不変条件を直しても、EXTERNAL-SNAPSHOT は出ません。`sha256sum` の値とは違うので、`sdh external list` が出す「コピーのハッシュ値」を書いてください。
- **EXTERNAL-PUBLISHED** が、`uses` を公開するイベントと照合します。次のどれかならエラーです：使うイベントが無い、名前が複数のイベントに当たる、`version` が違う、項目が無い、項目の型が違う。型は文字として比較します（どちらも sdh の仕様に書いた型の名前なので）。
- コピーは、1 つのコンテキストの `model.yaml` 1 つです。相手の複数のコンテキストのイベントを使うときは、コンテキストごとに外部のシステムを書き、コピーを分けます。
- 相手がバージョンを上げると、利用する側がコピーを取得し直したときに、どのイベントの何が変わったかが指摘として出ます。

### glossary.yaml

業務の用語を、コンテキストごとに書きます。同じ言葉がコンテキストによって違う意味になるときは、両方を書いて違いを明示します。

```yaml
format: sdh/glossary@1
terms:
  - term: 金額
    code_name: Money          # 任意。コードでの型の名前
    meanings:
      - context: ordering
        definition: 明細ごとに税込みで計算した額の合計
      - context: settlement
        definition: 会計システムに計上する額。1 円未満は切り捨て
```

`code_name` を書くと、同じ名前の型がコードにあるかを GLOSSARY-CODE-NAME が検査します。これから作る型の名前を先に書いてもかまいません（03 の「まだ無い名前」）。

### quality.yaml

品質の目標を、測れる形で書きます（応答時間、可用性、データの保持期間など）。目標ごとに、何で測るか、どの値を外れたら対応を始めるか（**しきい値**）、どの要求・通しの約束に関わるかを書きます。

```yaml
format: sdh/quality@1
goals:
  - id: QLT-0001
    statement: 注文の確定は、95% が 2 秒以内に応答する   # 目標の文
    measured_by: 応答時間の 95 パーセンタイル（1 日ごと）  # 測る手段
    unit: 秒                                              # 値の単位
    threshold: { max: 2 }                                 # しきい値：守る範囲。min（これ以上）・max（これ以下）の片方か両方
    relates_to: [REQ-0012-01]                             # 関わる要素（要求・通しの約束などの ID か名前）
    rationale: 2 秒を超えると、確定の押し直しによる二重の注文が増えるため
  - id: QLT-0002
    statement: 月次の精算で、注文との差が出ない
    measured_by: 月次の照合の結果
    unit: 件
    threshold: { max: 0 }
    relates_to: [E2E-0001]
```

- **必須**は `id` と `statement` だけです。ほかを書かないと、次のようになります。
  - `measured_by` の無い目標は、未観測として出ます。
  - `threshold` の無い目標は、観測記録の測った値が外れたかを判定できないので、その測った値が未観測として出ます。
  - `relates_to` の無い目標は、`sdh impact` の結果に出ません。
- 測った値が `min` より小さいか、`max` より大きいと、外れたとみなします。ちょうどの値は外れていません。「2 回続けて超えたら」のような条件は書けません。
- `relates_to` には、仕様にある要素の ID か名前（集約・値オブジェクト・コンテキストなど）を書きます。無い要素を書くと、SPEC-ID のエラーです。
- やめた目標は削除せず、`status: deprecated` にします。しきい値の検査の対象から除外されます。
- sdh コマンドは、監視の仕組みに接続しません。目標と比較するのは、人が観測記録に書いた値だけです。

**`format` の無いファイル**：`quality.yaml` と `operations.yaml` は、最初は形を決めていませんでした。先頭に `format` の無いものは、その頃に書かれたファイルとみなします。エラーにせず、形を検査しないまま、未観測として出します。

## 戦術設計：contexts/\<ctx\>/model.yaml

コンテキストごとの業務の規則を書きます。

```yaml
format: sdh/model@1
context: ordering            # フォルダー名と同じ名前
value_objects:
  - name: Money
    convention:              # 値の規約：通しのずれ・経路のずれの検査が読む
      unit: JPY
      scale: 0
      rounding: half_up
      applied_at: per_line
aggregates:
  - name: Order
    root: Order              # 集約ルート：集約の代表になるデータ
    states: [draft, confirmed, cancelled]   # 状態。先頭が最初の状態
    terminal: [cancelled]    # 任意。終端の状態：そこから出る遷移が無くてよい状態
    invariants:
      - id: INV-0001
        statement: 確定した注文の明細は変えられない
        rationale: 決済の承認額と食い違わないようにするため
    commands:
      - name: confirm
        emits: [OrderConfirmed]
        from: [draft]        # 任意。遷移元：この操作を受け付ける状態（複数書ける）
        to: confirmed        # 任意。遷移先：操作の後の状態
      - name: cancel
        from: [draft, confirmed]
        to: cancelled
events:
  - name: OrderConfirmed
    version: 1               # 公開の契約にはバージョンを付ける
    published: true
    fields:                  # 公開の契約の内容。published: true なら必須
      - { name: order_id, type: string }
      - { name: amount,   type: Money }
policies:
  - id: POL-0001
    name: CouponDiscount
    statement: クーポンは、税の計算と決済の承認の前に、割引として合成する
    order: { before: [TaxCalculation, PaymentAuthorization] }   # 任意。処理の順序。before と after を書ける
    rationale: 税額と承認額を、どちらも割引後の額にするため
```

- 不変条件と方針には、`rationale`（理由）が必須です。理由が法令・契約・規格・内部の規則によるときは、任意の `basis` に種類と参照先を書けます（下の「[根拠](#根拠basis)」）。
- 公開するイベント（`published: true`）には、1 以上の `version` と、1 つ以上の `fields`（項目の名前と型）が必須です。項目を変えたらバージョンを上げます（CONTRACT-VERSION）。型は自由に書けます。
- `convention`（値の規約）には、単位・桁・端数処理・端数を処理する時点・暦・時間帯・書式などを書きます。通しのずれ・経路のずれの検査が、これを読みます。使える値は [03-facts-and-laws.md](03-facts-and-laws.md) の「通しのずれ・経路のずれの検査のしかた」にあります。

### 状態の遷移

**遷移**は、集約がある状態から別の状態へ移ることです。どの操作で、どの状態からどの状態へ移るかを、操作（`commands`）に書きます。遷移は業務の規則なので、人が決めます。

- `from`（遷移元）は、その操作を受け付ける状態の一覧です。`to`（遷移先）は、操作の後の状態 1 つです。上の例の `cancel` は、draft からも confirmed からも cancelled へ移る、2 本の遷移です。
- `from` と `to` は、両方を書くか、どちらも書かないかにします。片方だけなら SPEC-SCHEMA のエラーです。状態を変えない操作と、集約を新しく作る操作には、どちらも書きません。
- **最初の状態**（集約を作った直後の状態）は、`states` の先頭です。
- `terminal`（**終端の状態**）は、業務がそこで終わり、出る遷移が無くてよい状態です。

sdh コマンドは、状態を点、遷移を矢印にしたグラフとして読み、次の 3 つを検査します。

| 法則 | 検査すること |
|---|---|
| STATE-UNDECLARED | 遷移と `terminal` が、`states` に無い状態を指していないか |
| STATE-UNREACHABLE | 最初の状態から遷移をたどって、到達できない状態が無いか |
| STATE-DEAD-END | 終端でないのに、出る遷移の無い状態が無いか。終端と書いた状態から、遷移が出ていないか |

- `from`・`to`・`terminal` は任意です。どれも書いていない集約は検査せず、状態が 2 つ以上あれば未観測（理由：遷移が書かれていない）として出します。1 つでも書いた集約は、すべての状態を検査します。
- 検査するのは、仕様に書いた遷移だけです。コードが仕様どおりに遷移するかは、受入基準のテストで確認します。

## 流れ：flows/FLOW-*.yaml

**流れ**は、業務の値が、コンテキストの間をどの順で移っていくかです。通しのずれの検査は、流れごとに最初から最後までを通して行います。2 者ずつの比較だけでは、通したときに生じるずれが見えないからです。

```yaml
format: sdh/flow@1
id: FLOW-0001
title: 注文から精算まで
status: live
carries: Money                # この流れで運ぶ値オブジェクト
steps:
  - context: ordering
    produces: OrderConfirmed  # 任意。このステップで出すイベント
  - context: payment
    via: REL-0001             # 前のステップから来る関係
  - context: settlement
    via: REL-0002
end_to_end:                   # 通しの約束：最初から最後まで通して守る約束
  - id: E2E-0001
    statement: 精算額は、注文の明細の税込み額の合計と一致する
    tolerance: 0
    rationale: 顧客への請求額と会計の計上額を一致させるため
```

- 2 番目以降のステップには、`via` が必須です。その関係は、前のステップのコンテキストを上流、このステップのコンテキストを下流に結んでいなければなりません。最初のステップには書けません。
- `end_to_end`（**通しの約束**）は、流れ全体で守る約束です。各ステップの規約と変換を順に適用して、この約束が成り立たなければ、通しのずれです。`rationale` は必須です。
- **ずれ**とは、流れの始めのコンテキストが渡した値と、終わりのコンテキストが受け取った値の違いです。始めに 1,000 円だった金額が、途中の端数処理で終わりに 999 円になれば、ずれは 1 円です。
- `tolerance`（**許容差**）は、ずれをどこまで認めるかの上限です。0 なら、必ず一致させます。
- 反例（約束が破れる具体的な入力）を探す範囲を、既定から変えるときは、任意の `search` に書きます。項目は `seed`（乱数の種）・`min_lines`・`max_lines`（明細の件数）・`min_value`・`max_value`（金額）・`trials`（試す組の数）です。同じ `search` を `field.yaml` に書くと、すべての流れの既定になります。両方に書いた項目は、流れに書いた値を使います。

## ストーリー：stories/STORY-*.yaml

人が AI に相談した要望や悩みを、3 つの項目で書きます。人の言葉は言い換えずに、そのまま書きます。作業を始めるときに AI が聞いて、`sdh new story` で作ります。

```yaml
format: sdh/story@1
id: STORY-0001
title: 期限切れの一覧            # 任意。短い名前
as: 図書館の司書                 # 誰として（必須）
want: 期限切れの貸出を、毎朝 1 つの一覧で見たい   # 何をしたい（必須）
so_that: 督促の電話を漏れなくかけられるから       # なぜなら（必須）
questions:                       # 任意。進める中で人に聞いた問い（q。必須）と答え（a）、聞いた工程（stage）
  - { stage: feature, q: 期限の日が休館日だったら、期限切れに入れますか, a: 入れない }
```

- 機能仕様は `stories: [STORY-…]`、変更要求は `story: STORY-…` で、応えるストーリーを指します。無いストーリーを指すと、SPEC-ID のエラーです。
- `sdh story tree` は、ストーリーから、機能仕様・要求・受入基準・触れるコンテキストと要素・流れ・公開契約・変更要求への関連を木で出します（`--format mermaid` で図）。どのストーリーにも関連していない機能仕様・変更要求も、別に出します。
- ストーリーは、工程成果物に入りません。ストーリーを追加しても、確認した工程は失効しません。

## 機能仕様：features/FEAT-*.yaml

要求と受入基準を書きます。要求は **EARS**（「〜とき、システムは〜しなければならない」の型）、受入基準は **Given/When/Then**（前提・操作・結果）で書きます。

```yaml
format: sdh/feature@1
id: FEAT-0012-COUPON
title: クーポンによる割引
purpose: 来店の少ない平日に、常連の利用者を呼び戻すため（販促の担当が、紙のクーポンの集計に毎週半日かけていた）
stories: [STORY-0003]         # 任意。この機能が応えるストーリー
requirements:
  - id: REQ-0012-01-APPLY
    ears: 利用者が有効なクーポンを適用したとき、システムは税の計算の前に割引を合成しなければならない
    rationale: 税額を割引後の額で計算する法令上の要請
    basis:                    # 任意。理由が根拠にする文書（下の「根拠」）
      - { kind: law, ref: 消費税法 第 28 条 }
    touches:                  # 触れる仕様の要素（曖昧な仕様の検査が読む）
      context: ordering
      elements: [Order, POL-0001]
      flows: [FLOW-0001]
      contracts: [決済の API]   # 任意。この要求が依存する公開契約の名前
acceptance:
  - id: AC-0012-01-APPLY
    requirement: REQ-0012-01-APPLY
    given: 1,000 円の明細 1 件と、10% 割引のクーポンがある
    when: クーポンを適用して注文を確定する
    then: 税込み額は 990 円で、決済の承認額も 990 円である
```

**必須**：機能仕様の `id`・`title`・`requirements`・`acceptance`、要求の `id`・`ears`・`rationale`、受入基準の `id`・`requirement`・`given`・`when`・`then`。`purpose` と `stories` は任意です。`touches` も形のうえでは任意ですが、書かないと曖昧な仕様の警告が出ます。

### 依存する公開契約

要求が公開契約に依存するなら、その名前を `touches` の `contracts` に書きます。依存するとは、その契約が使えないか変わると、要求を満たせなくなることです。契約が変わったときに、どの機能が影響を受けるかを調べるために書きます。

- 書ける名前は、次の 4 つです。無い名前と、これらを通して同じ名前の契約が 2 つあるときは、SPEC-ID のエラーです。
  - 使っている外部の契約（`field.yaml` の `external_contracts` の `name`）
  - 外部のシステム（`context-map.yaml` の `external` を書いたコンテキストの名前）
  - このシステムが公開しているもの（`public_contracts` の `name`）
  - 前提にしている環境の挙動（`field.yaml` の `environment_contracts` の `id`。キーワードも含めて書く）
- コンテキストの依存は、`external_contracts` の `contexts` に書きます。`external` の相手は、関係の下流が、使うコンテキストです。
- 使っている外部の契約のうち、どの要求の `contracts` にも無いものは、機能仕様の承認で問います（要判断事項の R10）。動作で使う環境契約も、同じように問います（R11）。
- `sdh impact <契約の名前>` で、依存する機能仕様・受入基準・テストと、使うコンテキストのコードを調べられます。

### 曖昧な仕様

要求の `touches` は、その要求がどこに触れるかの宣言です。次のどれかに当たると、何を作るかが決まっておらず、何通りもの実装が考えられます。sdh コマンドは、これを**曖昧な仕様**（SPEC-BLUR）として警告します。

- `touches` が無いか、コンテキストしか書いていない。
- 値オブジェクトに触れるのに、その値をやり取りする流れを書いていない。
- 処理の順序に関わる語があるのに、`order` を持つ方針を参照していない。順序の語は「前に」「後に」「してから」「より先」「の後」「before」「after」の 7 つです。
- 要求の `ears` か受入基準の `then` に、検証できない語がある。

**検証できない語**とは、読む人や場面で解釈が変わり、満たしたかどうかを確認できない言葉です。sdh コマンドは、次の一覧の語が文に含まれるかだけを見ます。文の意味は読みません。

| 語 | 検証できない理由 |
|---|---|
| 「適切に」「適切な」 | 何が適切かが書かれていない（「不適切な」も「適切な」を含むので当たります） |
| 「速やかに」「すみやかに」 | どれだけの時間かが書かれていない |
| 「必要に応じて」 | どの場合に必要かが書かれていない |
| 「合理的な範囲」 | 範囲が書かれていない |
| 「原則として」 | 例外がどの場合かが書かれていない |
| 「使いやすい」 | 何で測るかが書かれていない |
| 「法令を遵守」「法令遵守」 | どの法令の、どの条文かが書かれていない |

- 警告が出たら、語を、数・条件・例に書き直します。たとえば「速やかに返す」を「5 秒以内に返す」にします。「原則として」なら、例外の場合を別の要求にします。
- 警告の位置は、その要求か受入基準の ID の行です。1 つの文に語が複数あっても、警告は 1 件にまとめ、見つけた語を一覧の順に並べます。
- 一覧に無い曖昧な言葉や、文脈で決まる曖昧さは、sdh コマンドでは見つけられません。AI レビュアー（spec-reviewer）が見ます。
- 警告は禁止ではありません。曖昧なまま進めるときは、理由を書いて受け容れます（04 の「警告の受容」）。

## 根拠：basis

**根拠**は、理由（`rationale`）が拠っている文書です（法令・契約・規格・内部の規則・設計判断）。理由は自由な文なので、「法令上の要請」と書いてあっても、どの法令のどこかは分かりません。根拠に種類と参照先を書いておくと、その法令や契約が変わったときに、どの要素に影響するかを調べられます（`sdh impact --basis`。04 の「影響範囲（impact）」）。

```yaml
basis:
  - { kind: law,      ref: 消費税法 第 28 条 }
  - { kind: contract, ref: 決済代行との加盟店契約 第 12 条 }
```

- 書けるのは、要求（`requirements`）・不変条件（`invariants`）・方針（`policies`）・変換（`translations`）の 4 つです。`rationale` と同じ段に書きます。
- **任意**です。書かなくても、エラーにも警告にもなりません。法令や契約で決まっていない要素には書きません。
- 1 つの要素に、複数書けます（法令と契約の両方で決まる、など）。
- `kind`（種類）と `ref`（参照先）は、どちらも必須です。`kind` は次の 5 つだけです。

| `kind` | 意味 | `ref` の例 |
|---|---|---|
| `law` | 法令（法律・政令・省令・条例・告示など、国や自治体が定めるもの） | 消費税法 第 28 条 |
| `contract` | 契約（顧客・他社との契約、仕様書、合意した取り決め） | 決済代行との加盟店契約 第 12 条 |
| `standard` | 規格（JIS・ISO・業界の標準など、団体が定めるもの） | JIS X 0401 |
| `internal-rule` | 内部の規則（社内の規程・運用のルール） | 経理規程 3.2 |
| `decision` | 設計判断（`spec/decisions/` の ADR）。多くの要素が同じ設計判断に拠るときに使う。理由の文に毎回書かず、根拠に ADR の ID を書き、理由の文にはその要素だけの理由を書く | ADR-0001 |

- `ref` は、文書の名前を先に、条や節を後に書きます（例：`消費税法 第 28 条`）。`sdh impact --basis` は、指定した文字列を `ref` に含むものを探すので、文書の名前で探せば、どの条を根拠にする要素もまとめて見つかります。
- 同じ文書は、仕様の中で同じ名前で書きます。「消費税法」と「消費税の法律」のように表記が分かれると、探すときに漏れます。
- sdh コマンドが見るのは形だけです。参照先の文書が実在するか、その解釈が正しいかは検査しません。法令・契約の解釈は、人が決めることです。AI は、条文を推測で書きません。
- 根拠を追加したり変えたりすると、その要素は変わったことになります。稼働中（live）の要素なら、変更要求が要ります。

## 検査範囲：field.yaml

検査範囲は、次の 2 つを決めます。デベロッパーが審査し、戦術設計の承認でヒューマンレビュアーが確認し直します。

- sdh コマンドが検査するもの：どのコンテキストの、どのコードを、どの法則で検査するか。
- 検査の対象外と明記するもの（**検査対象外**。`out_of_field`）：検査しないので、エラーも警告も出しません。問題が無いという意味ではありません。

```yaml
format: sdh/field@1
contexts: [ordering, payment, settlement]    # 必須
laws: [builtin/*, project/*]                 # builtin/ は組み込みの法則、project/ は laws.yaml の法則。* が使える
flows: [FLOW-*]
code:
  include: [src/**]          # ** は 0 個以上のフォルダー、* は / を含まない文字の並び
  exclude: [src/legacy/**]
  readers:                   # 言語ごとの読み方
    - { lang: go,         by: telescope }
    - { lang: java,       by: telescope, encoding: utf-8 }
    - { lang: typescript, by: telescope, tsconfig: tsconfig.json }
    - { lang: python,     by: telescope }
    - { lang: netcobol,   by: telescope, encoding: shift_jis, format: fixed,
        copybook_paths: [src/cobol/copy] }
  contexts:                  # コードの場所と、コンテキスト・層の対応
    - { match: "src/ordering/domain/**",         context: ordering,   layer: domain }
    - { match: "src/ordering/infrastructure/**", context: ordering,   layer: infrastructure }
    - { match: "src/cobol/STL*.cbl",             context: settlement, layer: domain }
out_of_field:                # 検査対象外：理由と一緒に書く
  - item: 外部の決済代行の内部の端数処理
    reason: ソースが無く、観測できない
```

**`code`（どのコードを、どう読むか）**

- `readers` の `by` は、`telescope`（コード解析：sdh コマンドが機械で読む）か `visual`（目視：AI が読む）です。コード解析が読めるのは Go・Java・TypeScript・Python・NetCOBOL・Rust の 6 言語と、Cedar のスキーマです。それ以外の言語は `visual` にし、そのファイルの拡張子を `extensions` に書きます（例：`{ lang: csharp, by: visual, extensions: [.cs] }`）。
- `encoding` は、ソースの文字コードです。NetCOBOL や古い Java のソースは Shift_JIS のことが多いので、言語ごとに書けます。既定は UTF-8 です。Go はいつも UTF-8 で読みます。
- `contexts` は、コードのどの場所がどのコンテキスト・層に属するかの対応です。書いた順に調べ、最初に一致した対応を使います。言語によってコードの単位（パッケージ・モジュール・プログラム）が違うので、場所で対応させます。どの対応にも一致しないコードは、未観測（理由：コンテキストの対応が無い）として出します。
- `names` は、NetCOBOL のように型の無い言語で、仕様の集約・値オブジェクトの名前とコードの名前を照合するための、命名の規則です（例：`{ lang: netcobol, aggregate: Order, program: "ORD*" }`。値オブジェクトなら `value_object:`）。`program` はプログラムの名前（PROGRAM-ID）のパターンで、大文字と小文字を区別しません。書かなければ、名前の照合（MODEL-CODE-NAME）は未観測になります。

**`laws`（どの法則で検査するか）**

- 当たる法則が 1 つも無い書き方は、SPEC-ID のエラーです。`project/*` だけは、案件の法則が無くてもエラーにしません。
- ここに書かなくても必ず実行する法則があります（[03-facts-and-laws.md](03-facts-and-laws.md) の「組み込みの法則」）。

**`external_contracts`（使っている外部の公開契約）**

このシステムが使っている外部の API・サービス・OS の機能と、使う操作を書きます。提供元が変えたときに、どこが動かなくなるかを調べるためです。

```yaml
external_contracts:
  - name: 決済の API
    kind: Web API
    provider: 決済代行会社          # 提供元
    version: v2                     # 任意。前提にするバージョン
    contexts: [payment]             # 使う（依存する）コンテキスト。無いと審査で問う（要判断事項の F9）
    check: 実際の API を相手にした結合テスト   # 任意。変わったときの気づき方
    document: https://example.com/docs         # 任意。提供元の仕様書
    items:
      - { name: POST /payments, description: 支払いを依頼する }
```

- **必須**：`name`・`kind`・`provider`・`items`。`items` ごとに `name`・`description`。
- 何も使っていなければ、空の一覧（`external_contracts: []`）を書きます。欄そのものが無く、`context-map.yaml` の `external` も無ければ、検査範囲の審査で問います（要判断事項の F8）。
- どの機能が依存しているかは、ここではなく、機能仕様の要求の `touches` の `contracts` に書きます。
- 仕様書のコピーを置いて項目まで照合する相手は、ここではなく `context-map.yaml` の `external` に書きます。画面では、両方を 1 つの一覧に並べます。ここに書いたものは、表示するだけで照合しません。

**`environment_contracts`（前提にしている環境の挙動）**

OS・コマンド・通信・ビルドのツールなどの環境は、コードを変えなくても変わります。このシステムが前提にしている挙動を**環境契約**として書き、本物の環境で確認した結果と照合します。

```yaml
environment_max_age_days: 30        # 任意。確認した結果を使う日数。省くと 30
environment_contracts:
  - id: ENV-0001-HARDLINK
    statement: git stash は、作業ツリーのファイルを同じ inode のまま残す
    used_in: [runtime, test]        # 使う場面。runtime（動作）・build（ビルド）・test（テスト）・release（リリース）
    contexts: [worktree]            # 使うコンテキスト。used_in に runtime があれば必須
    environments: [linux, windows]  # 確認が必要な環境の名前。英小文字・数字・ハイフン
    breaks: 作業中のファイルの変更が失われる   # 前提が崩れたときに起きること
    verify: { by: test }            # 任意。検証の手段（下の表）
    version: "2.43"                 # 任意。前提のバージョン。by が version なら必須
    max_age_days: 7                 # 任意。この環境契約だけの日数
```

- **必須**：`id`・`statement`・`used_in`・`environments`・`breaks`。
- `statement` には、バージョンではなく**挙動**を書きます。同じバージョンでも挙動が違うことや、バージョンが変わっても困らないことが多いためです。

| `verify` の `by` | 確認のしかた | ほかに要る項目 |
|---|---|---|
| `test` | 前提を検証するテストを書き、テストの名前かコメントに環境契約の ID を書く | — |
| `manual` | 人が手順のとおりに確認し、結果を記録する | `procedure`（手順） |
| `runtime` | 実行時にシステムが調べて通知する。sdh コマンドは結果を持たないので、いつも未観測 | `notice`（通知の方法） |
| `version` | 挙動を確認する手段が無いときに、バージョンを比較する。違っても、エラーではなく未観測 | 環境契約の `version` |
| `none` | 確認する手段が無い。いつも未観測 | `reason`（理由） |

- `verify` は、できるだけ `test` にします。書いていないものは、検査範囲の審査で問います（要判断事項の F11）。`none` のものは問いませんが、`sdh check` でいつも未観測に出ます。
- 前提にしているものが無ければ、空の一覧（`environment_contracts: []`）を書きます。欄が無いと、検査範囲の審査で問います（F10）。
- 確認した結果は `sdh env attest` で残し、`sdh check` が照合します（[04-tool.md](04-tool.md) の「環境契約を確認する（env）」）。
- `statement` を書き直すと、別の前提になるので、前の結果は使わず未観測に戻ります。空白と改行だけの違いは、書き直しとみなしません。
- 提供元の API などの操作は `external_contracts` に、ここには実際の環境で確認できる挙動を書きます。
- 書き漏れを sdh コマンドが見つけるのは、コードがほかのプロセスを起動しているときだけです（ENV-DECLARED）。言語によらず、コンテキストごとに 1 件の警告にまとめます。**警告が無くても、書き漏れが無いとは限りません。** 次のものは見つけません。
  - 通信・ファイルシステムなど、プロセスの起動ではない前提
  - 一覧（[03-facts-and-laws.md](03-facts-and-laws.md) の「プロセスの起動」）に無い書き方。例：execa などのライブラリ、Go の `os.StartProcess`、起動する関数を変数やリフレクションで選ぶ呼び出し
  - 目視で読む言語（`by: visual`）の、目視に `runs_process` と書かれていない起動（`environment_contracts` の欄があれば、`sdh check` が言語ごとに未観測に出します）
  - どのコンテキストにも対応しないコードの起動
  - 動作（runtime）で使う環境契約が 1 つでもあるコンテキストの、ほかの起動（どのコマンドを起動するかまでは読まないため）

**`out_of_field`（検査対象外）**

このシステムの動作に関わるのに、sdh コマンドが検査できないものを書きます。結果を読む人が「これも検査してある」と思い込まないようにするためです。`reason` には、なぜ検査できないかと、代わりにどこで確認するかを書きます。書いたものは、出力の「主張しないこと」に必ず載ります。

- 書くものの例：外部のライブラリやサービスの内部の振る舞い、運用で登録するデータ、sdh コマンドが読めない設定ファイル、ほかの案件との食い違い、コンテキストへの対応が無い共通のコード。
- 外部のシステムとの約束（使う操作・項目・バージョン）は、ここではなく `context-map.yaml` の `external` に書きます。
- 案件としてやらないこと、まだ決まっていないこと、将来の方式の変更は書きません。sdh コマンドが検査するかどうかの話ではないためです。設計判断（`decisions/ADR-*.md`）に書き、仕様を変えるときに変更要求で反映します。

**`search`（反例を探す範囲）**：任意です。項目は、上の「[流れ](#流れflowsflow-yaml)」の `search` と同じです。

## 法則：laws.yaml

組み込みの法則に加えて、案件だけの法則を宣言します。書き方は、下の小さな形式に限ります。任意のプログラムを書けるようにすると、同じ入力なら同じ結果になることを保てないためです。

```yaml
format: sdh/laws@1
laws:
  - id: LAW-0001
    title: 精算は注文を直接呼ばない
    forbid:                              # 禁じる観測事実
      kind: relation                     # 観測事実の種類（03 の「種類の一覧」）
      subject: { context: settlement }   # 主語の選び方
      predicate: depends_on              # 述語
      object: { context: ordering }      # 任意。行き先の選び方
    rationale: 精算は決済を通して金額を受け取るため
    question: 精算が注文の情報を必要とした理由は何ですか。決済を通して受け取れない事情がありますか
```

- `question` は、違反が見つかったときに設計者に返す問いです。省略すると、sdh コマンドが決まった問いを付けます。`rationale` は必須です。
- **`subject` と `object` の選び方**：コンテキストの名前（`context`）、`context-map.yaml` の役割（`role`）、層（`layer`）で選べます（例：`subject: { role: orbital }`）。
- **`object` だけの選び方**：行き先の名前（`target`）でも選べます。`**` と `*` が使えます（例：`object: { target: os/exec }`、`object: { target: "net/**" }`）。標準ライブラリのような、コンテキストに属さない行き先は、`target` でしか選べません。`subject` に `target` を書くと、SPEC-SCHEMA のエラーです。
- `object` は、依存（`relation`）のように行き先がある観測事実で使います。行き先の無い種類（`component` など）は、`subject` だけで選びます。
- **`predicate` に使える主なもの**：
  - `depends_on`：リポジトリの中への依存。
  - `imports_external`：Go の、標準ライブラリ・外のモジュールへの import。
  - `runs_process`：Go 以外の言語の、プロセスの起動。`target` は起動に使う名前（例：`subprocess.run`。言語ごとの名前は [03-facts-and-laws.md](03-facts-and-laws.md) の「プロセスの起動」）。Go は `imports_external` の `os/exec` で選びます。
  - `uses_type`：Go の、別のパッケージの型の参照。`target` は `<フォルダー>.<型名>`。
  - 目視の観測事実の述語も選べます（`runs_process` は、コード解析と目視の両方に当たります）。ただし、目視が無い・古い部分は判定しません。
- 法則は、仕様の観測事実とコードの観測事実の両方に当てはめます。上の LAW-0001 は、`context-map.yaml` に精算から注文への依存を宣言しても、精算のコードが注文のコードを import しても、違反になります。

次の例は、`target` で行き先を選ぶ法則です。

```yaml
  - id: LAW-0002
    title: application 層はプロセスを起動しない
    forbid:
      kind: relation
      subject: { layer: application }
      predicate: imports_external
      object: { target: os/exec }
    rationale: 外部への接続（プロセス・HTTP・ファイル）は infrastructure 層にまとめ、application 層は手順だけを持つため
```

この例は Go 用です。ほかの言語では、`predicate: runs_process` の法則を別に書きます（`object` を省くと、すべての起動が対象です）。

**SSA の法則のひな型**：SSA（constitution の Stellar System Architecture）を採る案件のために、恒星・衛星の原則を法則にした `laws.yaml` のひな型（`templates/ssa-laws.yaml`）を配っています。sdh コマンドには組み込まず、案件がコピーしたときだけ検査します。`role` を書かない案件、ひな型を使わない案件には影響しません。ひな型にあるのは ORBIT-NO-REVERSE（衛星が、恒星のドメイン層に直接依存しない）だけです。この書き方で表せない 3 つの原則は、AI レビュアー（domain-reviewer）が見ます（[06-open-questions.md](06-open-questions.md) の Q7・Q10）。

## 手本コード：polestars.yaml

型ごとに、迷ったときに真似てよいコードを登録します。実装の skill は、書き始める前に手本コードを読みます。sdh コマンドは、手本コードそのものが法則に違反していないかを毎回検査します（POLESTAR-CLEAN）。

```yaml
format: sdh/polestars@1
polestars:
  - pattern: aggregate                      # 型の名前。必須
    path: src/ordering/domain/order.go      # 手本にするファイル。必須
  - pattern: anticorruption-layer
    path: src/settlement/infrastructure/payment_acl.go
```

無いファイルを `path` に書くと、SPEC-ID のエラーです。

## 運用：operations.yaml

運用で守ること（監視・バックアップ・保持期間など）を、**運用の項目**として書きます。項目の形は品質の目標と同じで（上の「[quality.yaml](#qualityyaml)」）、ID は `OPS-` で始め、一覧のキーは `items` です。品質の目標と運用の項目を合わせて、**目標**と呼びます。

```yaml
format: sdh/operations@1
items:
  - id: OPS-0001
    statement: 月次の精算のバッチは、30 分以内に終わる
    measured_by: ジョブの実行履歴
    unit: 分
    threshold: { max: 30 }
    relates_to: [FLOW-0001]
  - id: OPS-0002
    statement: 注文のデータは、7 年間保持する      # しきい値の無い項目も書ける
    measured_by: 保管先の一覧の年次の点検
    relates_to: [ordering]
```

## 観測記録・変更要求・設計判断

### observations/OBS-*.yaml

運用や、既存プロジェクトの移行の調査で分かったこと（障害、問い合わせ、計測の結果、不具合に見える動作、コードと文書の食い違いなど）を、出典と一緒に記録します。どの仕様の要素に関わるかを `relates_to` に書きます。目標の値を測ったときは、`measurements` に、目標の ID（`target`）と測った値（`value`）を書きます。

```yaml
format: sdh/observation@1
id: OBS-0007
title: 月次の精算で 1 円の差が出る
source: 問い合わせ 2026-10-31（経理）   # 出典。必須
relates_to: [TR-0002, FLOW-0001]
measurements:                            # 任意。測った値と、その目標
  - { target: QLT-0002, value: 3 }       # 単位は目標の unit。target と value は必須
note: 10 月は 3 件。いずれも端数が .5 ちょうどの明細を含む
```

- `target` には、`quality.yaml` か `operations.yaml` にある目標の ID を書きます。無い ID は SPEC-ID のエラーです。
- 測った値が目標のしきい値を外れているのに、その観測記録を `sources`（出典）に挙げた変更要求が無いと、THRESHOLD-CHANGE が警告します。外れに気づいたまま、対応が決まらずに残るのを防ぐためです。上の例は、QLT-0002 のしきい値（0 件以下）を外れています。下の CHG-0003 が OBS-0007 を出典にしているので、警告は出ません。
- どの変更要求の出典にもなっていない観測記録は、`sdh status` が一覧で出します（04 の「変更要求の出典になっていない観測記録」）。通しの約束・不変条件・法則を `relates_to` に挙げたものが、先に並びます。

### changes/CHG-*.yaml

稼働中（live）の仕様を変えるときに書きます。

```yaml
format: sdh/change@1
id: CHG-0003
title: 精算の端数処理を注文と一致させる
story: STORY-0004             # 任意。この変更のもとになったストーリー
sources: [OBS-0007]           # 出典：観測記録か課題。必須
kind: modify                  # add（追加）/ modify（変更）/ shrink（縮小）/ remove（削除）。必須
cause: learning               # 任意。原因の種類
affects: [TR-0002, FLOW-0001] # 影響する要素。必須
rollback: 精算の端数処理を前のバージョン（切り捨て）に戻し、当月分を再計算する   # 任意。戻し方
rationale: 月次で 1 円の差が出ており、照合の手作業が発生している
```

- `sources` に `OBS-` で始まるものを書くときは、その観測記録が無いと SPEC-ID のエラーです。
- `rationale`（理由）が無ければ、SPEC-RATIONALE のエラーです。
- `affects` には、仕様の要素の ID か名前と、公開契約の名前を書けます。
- 縮小と削除も、追加と同じ手順と承認で扱います。
- `rollback`（戻し方）は、変えた後に問題が出たとき、どう戻すかです。形のうえでは任意ですが、変更要求を一人で通すときは必須です。戻し方を決めていない変更は、書いた人以外が確認します。

`cause`（原因の種類）は、その変更がなぜ起きたかの区分です。AI が出典から案を書き、人が承認で確認します。

| 値 | 意味 | 例 |
|---|---|---|
| environment | 環境の変化。仕様の外（法令・取引先・利用のされ方など）が変わった | 税率が変わった。相手のシステムの仕様が変わった |
| learning | 学習。作って使ってみて、初めて分かった | 運用してみると、端数の差の照合に手作業が要ると分かった |
| correction | 最初の要求の不備の訂正。要求を決めたときに、抜け・誤りがあった | 取り消しの条件を決め忘れていた |

- `cause` を書いていない変更要求も読めます。書いていないと、承認のときに問います（要判断事項の C4）。
- correction は、要求の決め方そのものを直す材料になります。`sdh status` が、correction の変更要求を工程ごと・要素ごとに数えて出します（04 の「不備の訂正の集計」）。

変更要求の承認の前に、`affects` からたどった影響範囲に入る受入基準が、テストの受領証ですべて通っていることを、sdh コマンドが検査します。変更要求のファイルには、そのための欄はありません。

### decisions/ADR-*.md

設計判断を、背景・選んだもの・選ばなかったもの・結果の形で、Markdown で書きます。そのうち sdh コマンドに読ませる部分を、ファイルの先頭に `---` で囲んだ YAML で書きます（`sdh new adr` のひな型に入っています）。

```markdown
---
format: sdh/decision@1
id: ADR-0001
title: 注文から決済のドメインを直接呼ばない
relates_to: [CONTEXT-BOUNDARY, ordering]   # 関わる法則の ID・要素の ID や名前・コンテキストの名前
rejected:                                   # 選ばなかった案と、その理由
  - option: 注文のドメイン層から決済のドメイン層を直接呼ぶ
    reason: 決済の内部の変更が注文に波及するため
---
# ADR-0001 注文から決済のドメインを直接呼ばない
（背景・選んだもの・選ばなかったもの・結果）
```

- **必須**は `format`・`id`・`title` です。`id` はファイル名と一致させます。
- `relates_to` に書けるのは、法則の ID（組み込みの法則と `laws.yaml` の法則）、仕様の要素の ID か名前（集約・値オブジェクト・イベント・コマンド）、コンテキストの名前です。どれにも当たらないものは、SPEC-ID のエラーです。
- `sdh check` は、関わる指摘に、この ADR と選ばなかった案を付けます。`sdh contract` も、関わるファイルの約束に付けます。一度選ばなかった案を、AI がもう一度提案しないようにするためです。
- **どの指摘に付くか**：`relates_to` を「法則の ID」と「それ以外（要素・コンテキスト）」に分けます。両方を書いたときは、両方が当てはまる指摘だけに付きます。片方だけなら、その片方が当てはまる指摘に付きます。上の例は、ordering が関わる CONTEXT-BOUNDARY の指摘だけに付きます。指摘に関わる要素は、根拠の観測事実のコンテキスト（依存の元と先）と、位置にある仕様の要素です。
- 法則に反してよい理由があるときも、その理由を ADR に残します。ただし、ADR は判定を変えません。指摘は出続け、ADR はその指摘に付くだけです。警告を受け容れて先へ進むときは、`sdh accept` で理由を記録します（04 の「警告の受容」）。
- 先頭に YAML の無い ADR は、sdh コマンドは読みません。エラーにもしません。

## 閉じた語彙

次の項目は、決まった値しか書けません。広げるときは、形式のバージョンを上げます。

| 項目 | 使える値 |
|---|---|
| `status` | live・deprecated（書く途中・確認済みは書かない） |
| コンテキストの `role` | stellar-core・orbital |
| 関係の `pattern` | customer-supplier・conformist・anticorruption-layer・open-host-service・published-language・shared-kernel・partnership・separate-ways |
| 変換の `source` | raw・upstream |
| 検査範囲の `readers` の `by` | telescope・visual |
| 検査範囲の `readers` の `lang`（`by` が telescope のとき） | go・java・typescript・python・netcobol・rust・cedar |
| 検査範囲の `readers` の `encoding` | utf-8・shift_jis・euc-jp |
| NetCOBOL の `format` | fixed（固定形式）・free（自由形式） |
| 変更要求の `kind` | add・modify・shrink・remove |
| 変更要求の `cause` | environment・learning・correction（書かなくてもよい） |
| 根拠（`basis`）の `kind` | law・contract・standard・internal-rule・decision |
| 一人で通す工程（`review.solo.stages`） | model・feature・verify・change |
| 法則の `forbid` の `kind` | 03 の「種類の一覧」の 11 個 |
| 法則の `subject` の選び方 | context・role・layer |
| 法則の `object` の選び方 | context・role・layer・target |

## sdh コマンドの設定：harness.yaml

```yaml
format: sdh/harness@1
min_tool_version: 0.1.0        # 任意。これより古い sdh コマンドは使えず、古い sdh での審査・承認も無効になる
review:                        # 任意。人の確認のルール
  solo:                        # 一人で通す条件。書かなければ、戦術設計以降はすべて承認
    stages: [feature, verify, change]      # 一人で通してよい工程。必須。model・feature・verify・change から選ぶ
    trusted: [dev1@example.com]            # 信頼する作者（git の user.email）。必須
    always_approve:                        # 任意。必ず承認が要るファイル（** は 0 個以上のフォルダー）
      - spec/field.yaml
      - spec/strategic/**
      - spec/flows/**
      - spec/laws.yaml
      - spec/contexts/billing/**
    max_contexts: 1            # 任意。またがってよいコンテキストの数。既定は 1
    max_rounds: 4              # 任意。AI レビューの回数の上限。既定は 4
    max_corrections: 1         # 任意。工程成果物の要素を直した、不備の訂正の変更要求の数の上限。書かなければ見ない
  rework:                      # 任意。工程の見直しを提案する目安。書かない項目は既定の値、0 はその目安を使わない
    rounds: 2                  # 1 つの工程を確認する回数の目安。これを超えると提案する
    max_stages: 3              # 1 回の確認に入る工程の数（自分の工程を含む）。この数以上で提案する
    diff_percent: 20           # 前回の確認からの差分の行の割合（%）
    root_percent: 10           # 追加か削除した主要な要素（コンテキスト・集約・流れ）の割合（%）
    feature_percent: 50        # 変わったファイルに触れる機能仕様の割合（%）
```

- **一人で通す**（`review.solo`）とは、戦術設計以降の成果物を、書いた人以外の承認の代わりに、書いた本人の審査で次へ進めることです。条件をすべて満たすときだけできます。判定のしかたは 04 の「一人で通す」にあります。
  - `trusted` だけが人を見る項目で、ほかは変更の内容を見ます。一覧に無い人は、条件を満たす工程成果物でも、一人では通せません。
  - 最初は厳しく書きます（工程を絞る、`always_approve` の対象を多くする）。`sdh status` が出す、一人で通した工程成果物のうち不備の訂正が出ているものの件数を見て、条件を減らします。
- **見直しの目安**（`review.rework`）は、提案するかどうかの基準値だけを決めます。見直すかどうかは人が決めます。割合の目安は、案件の規模に応じるよう、総数に対する百分率で比較します。数え方は 04 の「確かめの回数と見直し」にあります。
- このファイルは、誰が一人で通せるかを決めます。そのため、所有者のレビューを必須にします（`templates/github/CODEOWNERS`）。一人で通した人が、同じ範囲でこのファイルを変えていれば、CI がエラーにします。
- `exclude`（文字列の一覧）も書けますが、今の sdh コマンドはこの値を使いません。検査から除外するファイルは、`field.yaml` の `code.exclude` に書きます。

## 形式の版

- 各ファイルの先頭の `format: sdh/<種類>@<バージョン>` で、形式のバージョンを示します。今は、どの種類も 1 です。
- 違うバージョンのファイルは、SPEC-SCHEMA のエラーにします。
- 形式を変えるときは、バージョンを上げ、古いバージョンから移す手順を sdh コマンドに入れます。`sdh migrate` が、手順のあるファイルを書き換えます。
- 任意の項目を加えるだけなら、バージョンを上げません。書いていないファイルも、そのまま読めるためです。状態の遷移（操作の `from`・`to` と、集約の `terminal`）、変更要求の `cause`、`harness.yaml` の `review` は、この方法で加えました。
