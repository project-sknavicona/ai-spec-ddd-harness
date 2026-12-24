---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0009-EXTERNAL, blob: 4d262ae6a5e57741d8af5511d814b44069a66138 }
  - { id: POL-0204-SNAPSHOT-FORM, blob: 4ad504c42157fb8e9934814ace7fc89ab6b08ae5 }
---
# 外部のシステムの約束の詳細

## AI が決めたこと

- ハッシュ値を求めるのは specification、違いの判定は verdict に置く。判定はファイルを読まず、求めた値だけを受け取る（POL-0501-PURE）。
- コピーが sdh の案件の model.yaml かは、UTF-8 の YAML として読め、先頭の `format` が `sdh/model@` で始まるかだけで決める。ファイルの名前と形式のバージョンでは決めない（0.9.19 と同じ）。

## 公開するイベントから作る JSON

項目は context・name・version・fields の順で、fields の要素は name・type の順に書く。インデントは空白 2 つ、最後に改行が 1 つ付く。`<`・`>`・`&` は文字のまま書く。イベントが 1 つも無ければ `[]` と改行 1 つになる。次の JSON（最後の改行を含む）の SHA-256 は `498f0f627ed657db0b1fe2d9c67d922dc0c6ae0daa0fa11fc918aa7c4404b526` である。

```
[
  {
    "context": "ordering",
    "name": "OrderConfirmed",
    "version": 1,
    "fields": [
      {
        "name": "order_id",
        "type": "string"
      },
      {
        "name": "amount",
        "type": "Money"
      }
    ]
  }
]
```
