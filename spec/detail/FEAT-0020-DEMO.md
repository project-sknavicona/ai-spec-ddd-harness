---
format: sdh/detail@1
derives_from:
  - { id: FEAT-0020-DEMO, blob: 08b92e473cdaf6f293225548f5a97bdd6999f4e0 }
---
# デモと音声（sdh demo）の画面の機能と、作りの細部

画面を再作成するときに、同じ操作ができるかを確認するための一覧。配置・色・文章は変えてよい。

## デモの再生画面

- 再生と一時停止：ボタンと Space。一時停止した所から再開する。最後まで進んだら、最初から再生できる。
- セリフの移動：前・次のボタンと、←・→。セリフごとの点のボタンで、そのセリフへ移る。
- スライドの移動：前・次のボタンと、↑・↓、PageUp・PageDown、Shift を押しながら ←・→。
- 読み上げのオン・オフ。オフと、音声の無いセリフでは、字幕を文の長さに応じた時間だけ出して進む。音声が無いことを画面に出す。
- 効果音のオン・オフ。設定は localStorage の `sdh-snd` で、設計資料と共有する。
- 字幕：今のセリフだけを出す。画面に入るように、文字の大きさを調整する。
- 進み具合と「スライド N / M」。
- 強調：セリフの focus が指す場所を強調する。画像では、その範囲を拡大する。要点か画面を押しても強調する。
- 目次：読み上げている章の項目を強調する。項目を押しても移動しない。
- 章の始め：ストーリーのデモがあれば「この要望の紹介を詳しく見る」を出す。資料のデモのページの中では、親のページに `{sdhDemo: <行き先>}` を postMessage で送り、同じ再生枠で開く。単独で開いたときは、その HTML へ移る。
- 親のページから `{sdhPlay}` を受け取ると、再生を始める。ブラウザーが自動再生をブロックしたときは、再生ボタンを押すよう案内する。
- 声のクレジットを、どのスライドでも出す。
- 狭い画面では、ボタンの文字を省く。動きを減らす設定では、アニメーションを省く。

## 台本の項目

- 全体：format・kind・story・change・edition・date・title・summary・about・voice（speaker・speed・credit）・readings（word・say の一覧）・chapters（story・title・narration・say）・scenes。
- スライド：title・story・mood・narration・say・lines（text・say・focus）・points・before・screen・seconds・from（story・scene）。
- screen と before：kind は html・terminal・image。html と terminal は body、image は src（台本のフォルダーからの相対パス）。
- narration を分けた文の数と say を分けた文の数が違うときは、全体を 1 つのセリフにする。
- 製品の台本の以前の場所 demo/full.yaml（kind: full）も読む。demo/product.yaml があれば、そちらを製品のデモとして扱う。

## VOICEVOX の起動

- 実行環境は podman、podman-remote、docker、nerdctl の順に探し、`info` が成功したものを使う。起動に失敗したら、起動したものを片付けて次を試す。
- コンテナの起動は、`rm -f sdh-voicevox`、`image inspect`、イメージが無ければ `pull`、`run -d --rm --name sdh-voicevox -p <割り当て> <イメージ>` の順に実行する。割り当ては、sdh がコンテナの外なら `127.0.0.1:<ポート>:50021`、コンテナの中（`/run/.containerenv` か `/.dockerenv` がある）なら `<ポート>:50021`。コンテナの中では、127.0.0.1 に割り当てると sdh から接続できないため。
- 時間の上限：info は 30 秒、rm・inspect・stop は 60 秒、run は 120 秒、pull は 20 分。30 秒ごとに途中の状況を出す。
- 実行環境が使えず、`--runtime` の指定も無いときは、公式の VOICEVOX ENGINE 0.26.1 を取得する。場所は `${XDG_DATA_HOME:-~/.local/share}/sdh/voicevox/0.26.1`、Windows では `%LOCALAPPDATA%\sdh\voicevox\0.26.1`。
- 対応する組み合わせ：Linux と macOS の x86_64・ARM64、Windows の x86_64。Windows の ARM64 では x86_64 用を使う。
- 取得には curl を使う。wget だけの環境では取得できない（spec/detail/field.md に書いたとおり、今の動きのまま）。
- 起動は `run --host 127.0.0.1 --port <ポート>`。プロセスの番号は `sdh-voicevox.pid`、出力は `sdh-voicevox.log` に書く。停止は、Linux と macOS では SIGTERM、Windows では taskkill。

## AI が決めたこと

- **音声の名前**：`demo/audio/<台本の名前>/` の下に、`<話者>\n<速さ>\nsay2\n<文>` の SHA-256 の先頭 16 桁と `.mp3` で置く。文か声が変わった音声だけを再作成できるようにするため。
- **台本のハッシュ値**：台本と、from が指す台本の内容を合わせた SHA-256 の先頭 16 桁。HTML を再作成せずに、台本と合っているかを確認するため。
- **字幕の時間**：1 字 150 ミリ秒、最低 1200 ミリ秒、セリフの間は 350 ミリ秒。スライドの seconds のほうが長ければ、そこまで待つ。
- **気分（mood）**：値が正しいかだけを確認し、読み上げの声にも画面にも使わない。以前の台本をそのまま読めるように、項目は残す。
- **画面の HTML**：`sandbox="allow-same-origin"` の iframe に入れる。スクリプトを動かさずに、親のページから強調する場所を探せるようにするため。
- **音声の周波数**：16000 Hz で作る。ファイルを小さくするため。
- **言い換えの候補の件数**：20 件まで出し、残りは件数だけを出す。
- **HTTP の応答**：Content-Length と chunked の両方を読む。宣言した長さより短い応答はエラーにし、途中までのファイルを残さない。
