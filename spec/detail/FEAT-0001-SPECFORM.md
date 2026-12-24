---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0001-SPECFORM, blob: ff5cecbff873544aafd8c3017b0b91ed1731c5f1 }
  - { id: Spec, blob: 4ad504c42157fb8e9934814ace7fc89ab6b08ae5 }
---
# 仕様の読み込みと形の検査の詳細

## AI が決めたこと

- 番号の部分を取り出す処理は、specification の domain 層に 1 つだけ置く。観測・受領証・判定は、これを使う。同じ処理が 2 つあると、テストと受入基準の結び付けが食い違うため。
- 行番号の無い誤り（ファイルが無い・読めない、検査範囲と流れのステップの参照など）は、位置をパスだけで出す。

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
