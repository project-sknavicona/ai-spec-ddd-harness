---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0010-RECEIPT, blob: b9df5e3e3bc964ced09a0651da3f83e91a4f2b1e }
---
# FEAT-0010-RECEIPT の詳細

## 0.9.19 と同じ動きにするために必要な細部

- **reader の順**：go-test-json・cargo-test・junit-xml の順に + で連結する。カバレッジの形式が複数あるときも + で連結し、ファイルごとの数を合計する。単位は、新しい形式を加えるとき、それまでの単位の文字列と違えば + で連結する。coverprofile・LCOV・Cobertura の順に 3 つ渡すと、statements+lines+lines になる。
- **受領証を探す順**：今のコミットから幅優先で親をたどる。マージのコミットでは、差分が引き継げるファイルだけになる親をすべてたどる。差分は、ファイル名の変更を検出しない指定（--no-renames）で求める。
- **JUnit の XML の更新時刻**：コマンドを始めた時刻は、秒未満を切り捨ててから比較する。更新時刻を秒までしか残さないファイルシステムがあるため。
- **--junit のパターン**：** は使えない。先頭が / でも、案件の根からのパスとして扱う。
- **coverprofile**：同じ区間の行が複数あれば、文の数は 1 回だけ数え、どれかの行の回数が 1 以上なら通ったものとする。
- **確認した値から除く行**：go の「=== 」「--- 」「PASS」「FAIL」「coverage:」で始まる行。

## AI が決めたこと

- 受入基準 ID の番号の部分を取り出す処理は specification に 1 つだけ置き、attestation と verdict が使う。8 文字の番号も、この処理だけが形を決める。
- 引き継げるファイルの一覧は specification に置く。AI の書き込みを拒否する記録の一覧とは別の一覧にする（demo/ と .sdh/explain/ は、引き継げるが、AI が書いてよいため）。
