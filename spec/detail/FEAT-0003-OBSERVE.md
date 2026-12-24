---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0003-OBSERVE, blob: 4883e2c0e6da6b1dfa34d517996e3bd97cfe880c }
---
# FEAT-0003-OBSERVE の詳細

## 0.9.19 と同じ出力にするために必要な細部

- **ID の計算に使う文字列**：< > & は、\u003c \u003e \u0026 の形にしてから計算する。sdh observe の出力では、この形にしない。
- **一覧が空のとき**：YAML に [] と書いた一覧は []、項目を書いていない一覧は null にする。ID が変わるので、同じ扱いにしない。
- **Go の declares_type と uses_type の値**：lang を入れない。ほかの言語の declares_type には lang を入れる。
- **文字コード**：Go の読み方は encoding を使わず、いつも UTF-8 で読む。shift_jis と euc-jp では、読めないバイトを U+FFFD に置き換えて読み続け、未観測にしない。
- **拡張子の比較**：大文字と小文字を区別しない。Go の .go だけは区別する。
- **COPY の入れ子**：10 を超えたら読むのをやめ、「COPY の入れ子が深すぎる」を未観測にする。登録集のファイルは、copybook_paths の順に、拡張子なし・.cpy・.CPY・.cbl・.CBL・.cob・.COB の順で探す。

## AI が決めたこと

- 受入基準のテストで使う例の案件は、検査範囲の外のファイルに置くか、ID の文字列を分けて書く（例：concat!("AC-", "0001-01")）。Rust の読み方は関数の中の文字列とコメントの ID も読むので、そのまま書くと、例の ID が sdh 自身の受入基準に結び付くため。
