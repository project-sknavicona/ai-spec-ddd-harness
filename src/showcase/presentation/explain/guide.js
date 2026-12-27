(function(){
if(window.__sdhGuide)return;window.__sdhGuide=1;
const M=document.querySelector('main');if(!M)return;
const RM=!!(window.matchMedia&&matchMedia('(prefers-reduced-motion: reduce)').matches);
// 手順 1 つ：[指す所, 説明, 操作]。指す所は、CSS のセレクター・「列:見出し」・「行:見出し」。空なら項目そのもの。
// 操作：hover＝マウスを載せたときの動きを見せる／click＝ボタンを押して見せる。指す所が無い手順は飛ばす。
const ALL=['[data-go="0"]','「すべて」は、図の全部を表示します。初めはこの状態です。','click'];
const TOUR=['.itour','「▶ 順に見せる」を押すと、番号の順に、少しずつ重ねて表示します。初めて見るときは、これで全体が分かります。'];
const FIG={
 sys:['システム関連図',[
  ['','このシステムが、誰に使われ、外の何を使っているかを 1 枚にした図です。最初に見ると、システムの範囲が分かります。'],
  ['.usys','真ん中の箱が、このシステムです。ここが、設計資料で説明している範囲です。'],
  ['[data-k^="ctx:"]','中の色の箱は「コンテキスト」です。コンテキストは、業務を分けた範囲のことで、範囲ごとに用語と規則を決めています。マウスを載せると、受け持つ仕事が説明の枠に出ます。','hover'],
  ['[data-k="actor"]','左の人形が、このシステムを使う人です。マウスを載せると、使う機能の一覧が出ます。','hover'],
  ['[data-k^="ext:"]','右の点線の箱は、このシステムが使っている、外のサービスや部品です。sdh コマンドの検査の対象外です。マウスを載せると、対象外にした理由が出ます。','hover'],
  ['[data-go="1"]','番号のボタンを押すと、その番号までを表示します。込み入って見えるときに使います。'],TOUR]],
 ctx:['コンテキスト図',[
  ['','業務をいくつの範囲（コンテキスト）に分け、範囲どうしが何を渡し合うかを示す図です。コードをどこに書くかを決めるもとになります。'],
  ['[data-k^="ctx:"]','箱が、コンテキスト 1 つです。大きい字が名前、小さい字がコードで使う名前です。','hover'],
  ['[data-k^="rel:"]','矢印は、値を渡す向きです。受け取る側のコードは、渡す側のコードを参照できます。逆向きの参照は、sdh コマンドが違反として報告します。マウスを載せると、何を渡すかが出ます。','hover'],
  ['.iflow-sel','ここで「流れ」を選びます。流れは、1 つの値がコンテキストを順に渡される、その順序です。'],
  ['.iflow-p','「▶ 再生」を押すと、値が動く順番を、図の上の丸い目印で見られます。横のつまみで、1 手順ずつ進めたり戻したりできます。'],TOUR]],
 usecase:['ユースケース図',[
  ['','使う人が、このシステムで何をできるかを並べた図です。機能の数と種類を、一覧で確認するために見ます。'],
  ['[data-k^="feat:"]','楕円 1 つが、機能 1 つです。マウスを載せると、その機能の要求の数と、どのコンテキストが受け持つかが出ます。','hover'],
  ['[data-go="3"]','楕円の色は、その機能を主に受け持つコンテキストの色です。このボタンを押すと、どの色がどのコンテキストかが図の上に出ます。','click'],
  ['[data-cap="3"] [data-k]','色の名前にマウスを載せると、そのコンテキストが受け持つ機能だけが目立ちます。','hover'],ALL]],
 domain:['ドメインモデル図',[
  ['','業務の決まりを、どんなまとまりでコードにするかを示す図です。色の枠 1 つが、コンテキスト 1 つです。'],
  ['[data-k^="agg:"]','白い箱は「集約」です。集約は、必ず一緒に更新するデータと処理のまとまりです。マウスを載せると、取りうる状態と、いつも守るルール（不変条件）が出ます。','hover'],
  ['[data-k^="vo:"]','小さなラベルは「値オブジェクト」です。日付や名前のような業務の値に、書き方の決まりを付けた型です。マウスを載せると、ほかのコンテキストにある同じ値も目立ちます。','hover'],
  ['[data-go="4"]','番号のボタンで、コンテキスト・集約・値オブジェクト・関係と方針を、少しずつ重ねて見られます。'],TOUR]],
 object:['オブジェクト図',[
  ['','1 つの値が、コンテキストを渡るたびに、どんな書き方になるかを示す図です。値の取り違えを防ぐために見ます。'],
  ['.uobj','箱 1 つが、そのコンテキストでの値の書き方を表します。上が値の名前、下が書き方の決まり（項目 = 値）です。'],
  ['.uobj-ar','矢印は、値を次のコンテキストへ渡す所です。小さい字は、渡すときに使う「関係」の番号です。'],
  ['.iseq-p','「▶ 再生」を押すと、渡る順に箱が目立ち、前の箱と書き方が違うかどうかが説明の枠に出ます。']]],
 state:['状態の図',[
  ['','集約が、どんな状態を取り、どの操作で次の状態に変わるかを示す図です。'],
  ['[data-st]','箱が状態です。二重の枠は、そこから先へ変わらない、終わりの状態です。'],
  ['.ishow svg','矢印が操作です。矢印の無い変わり方は、できない決まりになっています。'],
  ['.ipanel','ここに出る操作のボタンを押すと、状態の変わり方を試せます。データは変わらないので、自由に押して大丈夫です。'],
  ['.iop','たとえば、このボタンです。押すと、図の目印が次の状態へ動きます。']]],
 heat:['機能とコンテキストの対応表',[
  ['','どの機能を、どのコンテキストが受け持つかの表です。機能を直すときに、影響する範囲を見つけるのに使います。'],
  ['行見出し','行が機能です。番号を押すと、その機能の全文が開きます。'],
  ['thead th:nth-child(2)','列がコンテキストです。マウスを載せると、その列が目立ちます。','hover'],
  ['td.hm','数字は、そのコンテキストに関わる要求の数です。色が濃いほど多くなります。マウスを載せると、要求の内容が出ます。','hover']]]
};
const CARD=[
 ['figure:has(.meter)','テストの結果',[['','決めた条件どおりに動くかを、テストで確かめた結果です。'],['.mbig','合格した数と、全体の数です。'],['.mleg','色と記号の意味です。「未実行」と「結果なし」は、合格とは数えません。']]],
 ['figure:has(.mcards)','コンテキストごとのルールの数',[['','コンテキストごとに、集約とルールがいくつあるかを比べる図です。'],['.agg','集約（一緒に更新するデータと処理のまとまり）の名前です。'],['.mrow','棒が長いほど、ルールが多いコンテキストです。複雑な所を見つける目安になります。']]],
 ['figure:has(.qgrid)','品質の指標',[['','テストがどこまで確かめているかと、コードの問題が残っていないかをまとめたものです。くわしい数は、全文の「品質の指標」にあります。']]],
 ['figure.wflow','作業の流れといまの位置',[['','依頼してから終わるまでの、作業の流れです。いまどこにいるかが分かります。'],['.wfp','橙の「いまここ」が、いまの位置です。'],['.wfnow','いまの位置と、次にすることを、文でも書いています。'],['.wfn.st','真ん中の段の四角い箱が、5 つの工程です。左から順に進みます。押すと、その工程の概要が開きます。'],['.wfn.sig','その下の角の丸い箱は、人が確認するところです。済んだか、し直しが必要かを、色と文字で示します。「審査」は書いた人も確認でき、「承認」は原則として書いた人以外が確認します。']]],
 ['figure:has(svg .in)','検査するフォルダーの図',[['','sdh コマンドが、どのフォルダーのコードを検査するかを示す図です。'],['svg .in','緑の枠の中が、検査するフォルダーです。'],['svg .ctx','枠の中の箱は、コンテキストと、その中の層（コードを役割で分けたもの）です。'],['svg .ex','灰色の箱は、検査しないものです。ここの問題は sdh コマンドでは見つからないので、別の方法で確かめます。']]]
];
const REQ=[['','システムがしなければならないこと 1 つと、それを確かめる条件です。番号は REQ- で始まります。'],['行:要求','守るべき動きです。「〜したとき、システムは〜しなければならない」の形で書いています。'],['行:理由','なぜそう決めたかです。直すときは、ここを先に読んでください。'],['行:関わるもの','この要求を受け持つコンテキスト・集約・方針と、依存している公開契約です。コードを探すときに使います。'],['列:前提','ここから下が「受入基準」です。受入基準は、要求が合格になる条件で、番号は AC- で始まります。前提は、試す前の状態です。'],['列:操作','試すときに行うことです。'],['列:期待する結果（どうあるべきか）','そうなれば合格、という結果です。この 1 行が、テスト 1 つ以上に対応します。']];
const POL=[['','「方針」は、手順のルールです。どの順に、何をするかを決めています。'],['列:方針','ルールの中身です。'],['列:順序','処理の順番に決まりがあるときだけ書きます。左から順に行います。'],['列:理由','なぜそう決めたかです。']];
// 見出しごとの案内。先に書いたものが勝つ
const SEC=[
 [/^system$/,'このシステムでできること',[['','何のためのシステムかと、全体の図をまとめた所です。初めての人は、ここから読みます。'],['.why','目的と、作ることになった背景です。'],['figure','図は 3 つあります。使う人と外とのつながり、業務の分け方、できることの一覧です。図ごとの見方は、図の「？ 見方」で見られます。']]],
 [/^how$/,'作業の流れと、いまの位置',[['','作業がどう進むかと、いまどこにいるかです。'],['.wfnow','いまの位置と、次にすることです。'],['.wfl','全体の流れです。橙の太い枠が、いまの位置です。前の工程が変わると、後の工程も確認し直しになります。'],['.legend','色の付いたラベルの意味です。'],['列:工程成果物','工程ごとにまとめた仕様です。名前を押すと、決まっている内容（概要）が開きます。'],['列:審査・承認','いまの状況です。緑は確認済み、黄は確認し直しが必要、灰色はまだ確認していないことを示します。'],['列:次にすること','いま誰が何をすればよいかです。'],['列:人が決めること','sdh コマンドが見つけた、人の判断が要ることの件数です。押すと、その内容が開きます。']]],
 [/^map-kinds$/,'資料の種類',[['','設計資料は 4 種類あります。左ほど大まかで、右ほど細かくなります。'],['.mkind:nth-of-type(2)','まず「概要」を読み、細かい所が要るときだけ「全文」へ進むのが、早い読み方です。'],['.jdoc','「要判断事項の一覧」は、設計の説明ではなく、これから人が決めることだけを集めたものです。']]],
 [/^map-tasks$/,'やりたいことから探す',[['','知りたいことから、開くページを選べます。'],['.mtasks li','右のリンクを押すと、その内容がある場所へ移ります。']]],
 [/^map-stages$/,'工程ごとのページ一覧',[['','工程と資料の種類の組み合わせから、ページを直接開く表です。'],['tbody tr','行が工程です。横に見ていくと、その工程の資料が全部あります。']]],
 [/^design-point$/,'全体の形（図）',[['','この工程で決めたことを、図で見せる所です。文章を読む前に、全体の構成を確認します。'],['.ans','身近なものに例えた、主な用語の説明です。用語が分からないときに開きます。'],['figure','図ごとの見方は、図の「？ 見方」で見られます。'],['[data-play-flow]','「図で再生」を押すと、上の図で、その流れの動きを見られます。']]],
 [/^sheet-summary$/,'全体像（要約）',[['','この工程で決めたことを、件数と短い文でまとめた所です。']]],
 [/^sheet-purposes$/,'機能ごとの目的',[['','機能ごとに、誰が何に困っていて、何のために作ったかを書いた所です。'],['.fpl li','太字が機能の番号と名前、下が目的です。番号にマウスを載せると、何の番号かが出ます。']]],
 [/^sheet-relations$/,'コンテキストどうしの関係',[['','どのコンテキストが、どのコンテキストへ値を渡すかの要約です。形は、上のコンテキスト図で見られます。']]],
 [/^sheet-flows$/,'流れ',[['','コンテキストの間で値が受け渡される順序の要約です。「通しの約束」は、経路の始めから終わりまで守る決まりです。']]],
 [/^design-full$/,'全文',[['','細かい内容を全部書いたページへのリンクです。'],['.parts li','読む時間の目安が付いています。必要な所だけ開いてください。']]],
 [/^sheet-point$/,'要点',[['','この工程で、人が決めることの数と、決めた後にすることです。'],['.bluf-main','まず、決めることが何件あるかを見ます。'],['.cat','ラベルは、項目の種類を表します。先に読むものと、まとめて確認してよいものを分けています。'],['.glance','早見表です。押すと、その項目へ移ります。'],['.howbox','決めた後の記録のしかたは、ここを開くと出ます。']]],
 [/^sheet-decide$/,'決めること',[['','人の判断が要ることを、1 件ずつ並べた所です。'],['.qcard .qq','ここが問いです。「はい」と言えるなら、そのままで構いません。'],['.qcard .go','判断のもとになる設計の内容が開きます。'],['.qcard .imp','決めずに放っておくと、何が起きるかです。'],['.qcard .adv','何を見て確かめるかと、直し方です。'],['.qcard .qpast','前にも同じ問いが出たときは、そのときの判断と理由が出ます。']]],
 [/^diff$/,'前回から変わったもの',[['','前に確認したときから変わった所です。確認し直すときは、ここだけを読めば足ります。']]],
 [/^field-scope$/,'検査するフォルダー',[['','sdh コマンドが、どのフォルダーのコードを検査するかです。緑の枠の中だけを検査します。']]],
 [/^sec-field-contexts$/,'コードの保存場所',[['','コードをどのフォルダーに置くかの決まりです。新しいファイルを作るときに見ます。'],['tbody tr','行がコンテキスト（業務の範囲）です。'],['thead th:nth-child(2)','列が「層」です。層は、コードを役割で分けたものです。業務の規則、手順、外とのやり取り、表示などに分けます。'],['tbody td:nth-child(2)','交わる所が、置き場所です。「**」は、その下のすべてのフォルダーという意味です。']]],
 [/^sec-field-readers$/,'コードの読み方',[['','言語ごとに、sdh コマンドが機械で読むか、AI が読むかを決めた表です。機械で読む言語は、同じコードなら必ず同じ結果になります。']]],
 [/^field-names$/,'名前を照合する規則',[['','仕様に書いた名前と、コードの名前を、同じものと見なす決まりです。']]],
 [/^field-laws$/,'使う法則',[['','「法則」は、コードの違反を見つける判定の規則です。ここでは、どの法則と流れを検査に使うかを決めています。']]],
 [/^field-out$/,'検査しないもの',[['','sdh コマンドでは確かめられないものの一覧です。検査に合格しても、ここは確かめていません。'],['列:検査しないもの','対象から外したものです。'],['列:理由と、代わりに確認する方法','外した理由と、代わりにどこで確かめるかです。']]],
 [/^cm-why$/,'目的と背景',[['','なぜこのシステムを作るのかです。設計で迷ったときは、ここを読み直します。']]],
 [/^cm-map$/,'コンテキスト図と一覧',[['','図と、その下の表は対応しています。'],['figure','図の見方は、図の「？ 見方」で見られます。'],['.ilink-t tr[data-k]','表の行を押すと、図の中の同じものが目立ちます。逆に、図を押すと、表の行が目立ちます。','hover']]],
 [/^sec-cm-contexts$/,'コンテキストの表',[['','業務を分けた範囲の一覧です。'],['列:見出しと責務','その範囲が受け持つ仕事です。'],['列:状態','本番で動いているかどうかです。'],['列:層','その範囲のコードを、どんな役割に分けているかです。']]],
 [/^sec-cm-relations$/,'関係の表',[['','コンテキストどうしの、値のやり取りの一覧です。番号は REL- で始まります。'],['列:上流 → 下流','左が渡す側、右が受け取る側です。右のコードは左を参照できますが、逆はできません。'],['列:型','2 つの範囲の関係の種類です。英語の下に、日本語の意味を書いています。'],['列:やり取りする値','やり取りする値の名前です。']]],
 [/^sec-cm-translations$/,'変換の表',[['','値を渡すときに、書き方（単位や丸めなど）を変える決まりの一覧です。番号は TR- で始まります。']]],
 [/^sec-glossary$/,'業務の用語',[['','このシステムで使う用語の意味です。コードに名前を付けるときも、ここに合わせます。'],['列:コードの名前','コードの中で使う名前です。'],['thead th:nth-child(3)','ここから右は、コンテキストごとの意味です。同じ用語でも、コンテキストによって意味が違うことがあります。']]],
 [/^flow-/,'流れ',[['','1 つの値が、コンテキストを順に渡される、その順序です。番号は FLOW- で始まります。'],['figure','渡る順は、図の「▶ 再生」で見られます。'],['.card','下の「通しの約束」は、経路の始めから終わりまで守る決まりです。']]],
 [/^sec-e2e-/,'通しの約束',[['','流れの始めから終わりまで通して、守る決まりです。番号は E2E- で始まります。'],['列:約束','守ることです。'],['列:許容差（認めるずれの上限）','「ずれ」は、流れの始めの値と、終わりの値の違いです。許容差は、それをどこまで認めるかです。0 なら、必ず一致しなければなりません。'],['列:理由','なぜその決まりが要るかです。']]],
 [/^model-/,'戦術設計',[['','このコンテキストの中の決まりを、集約・方針・出来事に分けて書いた所です。下の見出しごとに「？」で見方が出ます。']]],
 [/^agg-/,'集約',[['','必ず一緒に更新するデータと処理のまとまりです。'],['figure','状態の変わり方は、図で試せます。'],['行:集約ルート','まとまりの代表になるデータです。外からは、必ずこれを通して操作します。まとまりの中のデータを、直接書き換えることはしません。'],['列:ルール','いつも守るルール（不変条件）です。コードは、これに違反する操作を拒否します。番号は INV- で始まります。'],['列:理由','なぜそのルールが要るかです。']]],
 [/^sec-pol-/,'方針',POL],
 [/^sec-ev-/,'出来事（イベント）',[['','業務の中で起きたことを、ほかの処理に知らせるための記録です。'],['列:公開','「する」なら、ほかのコンテキストにも知らせます。'],['列:項目','一緒に渡す内容です。']]],
 [/^sec-vo-compare$/,'値の規約の比較',[['','同じ名前の値を、コンテキストごとにどう書くかを並べた表です。'],['列:値オブジェクト','値の名前です。'],['列:コンテキスト','同じ値が、どのコンテキストにあるかです。'],['thead th:nth-child(3)','ここから右は、書き方の決まりです。同じ値の行で内容が違えば、渡すときに変換が要ります。']]],
 [/^sec-laws$/,'この案件だけの法則',[['','この案件のために追加した、コードの検査の規則です。'],['列:禁じること','コードに現れたら違反になる形です。'],['列:違反のときの問い','違反が見つかったときに、人が考えることです。']]],
 [/^sec-polestars$/,'手本コード',[['','真似てよいコードの手本です。新しいコードを書く前に、同じ種類の手本を読みます。']]],
 [/^feat-/,'機能仕様',[['','機能 1 つについて、することと合格の条件を書いた所です。'],['.why','何のための機能かです。'],['h3','この下に、要求が 1 つずつ並びます。']]],
 [/^req-/,'要求と受入基準',REQ.concat([['列:前提と操作','試す前の状態と、試すときに行うことです。'],['列:実際の結果（テストの記録）','テストを動かしたときに、実際に出た値です。左の「期待する結果」と見比べてください。'],['列:判定と根拠','合格か不合格かと、確かめたテストの名前です。テストのコードも開けます。']])],
 [/^sec-public$/,'外部に公開しているもの',[['','このシステムの外の人やプログラムが使うものの一覧です。ここを変えると、外に影響が出ます。'],['列:項目','公開しているもの 1 つずつの名前です。'],['列:データの型と内容','やり取りするデータが、どんな型で、何を表すかです。'],['列:変えるリスク','データを変えたときに、使う側で起きると想定したことです。変える前に読んでください。']]],
 [/^field-uses$/,'使っている外部の公開契約',[['','このシステムが利用している、外部の API などの一覧です。'],['行:提供元','提供している会社やソフトウェアです。'],['行:使うコンテキスト','この契約に依存しているコンテキストです。'],['行:依存する機能','この契約に依存している機能です。契約が変わると、影響を受けます。'],['行:変わったときの気づき方','提供元の変更で動かなくなったことを、どこで見つけるかです。'],['列:項目','使っている操作です。ここに無い操作は使っていません。']]],
 [/^field-environment$/,'環境契約',[['','このシステムが前提にしている、OS・コマンド・通信などの挙動の一覧です。'],['行:前提','環境がこう動く、と決めて作っていることです。'],['行:使う場面','動作・ビルド・テスト・リリースのうち、どこでこの前提が要るかです。'],['行:検証の手段','前提が今も成り立っているかを、どう確かめるかです。「手作業」は、人か AI が手順のとおりに確かめて残した結果です。'],['行:崩れたときに起きること','前提と違う動きになったときに、何が起きるかです。'],['列:状態','確かめた環境ごとの結果です。「崩れている」なら、直す必要があります。']]],
 [/^sheet-public$/,'外部に公開しているもの',[['','このシステムの外の人やプログラムが使うものの一覧です。名前を押すと、1 つずつの内容が開きます。']]],
 [/^sheet-uses$/,'使っている外部の公開契約',[['','このシステムが使っている、外部の API などの一覧です。名前を押すと、使っている操作が開きます。']]],
 [/^sec-ac-other/,'要求の無い受入基準',[['','どの要求にも結び付いていない、合格の条件です。']]],
 [/^chg-/,'変更要求',[['','稼働中の仕様の、何を、なぜ変えるかを書いた所です。'],['行:出典','変えるきっかけになった記録です。'],['行:影響する要素','この変更で見直す仕様の番号です。'],['行:理由','なぜ変えるかです。']]],
 [/^verify-receipt$/,'検証の結果',[['','テストを実行した結果の記録（受領証）です。人が書き写したものではなく、sdh コマンドが作ります。']]],
 [/^verify-evidence$/,'合格の根拠',[['','どのテストで合格と判断したかです。']]],
 [/^verify-notpass$/,'合格していない受入基準',[['','テストに通っていない条件です。0 件になるまで、完成とは言えません。']]],
 [/^verify-review$/,'AI レビューの記録',[['','コードを書いた AI とは別の AI が、仕様との食い違いを探した記録です。'],['列:指摘','直さずに残したものだけが出ます。'],['列:直さない理由','この理由でよいかを、人が見ます。']]],
 [/^q-evidence$/,'合格の根拠',[['','テストのときに実際に出た値です。期待した値と同じかを見ます。']]],
 [/^q-coverage/,'カバレッジ',[['','テストで実行されたコードの割合です。低い所は、テストで確かめていないコードが多い所です。']]],
 [/^q-lint$/,'静的解析',[['','コードを動かさずに読んで見つけた問題の一覧です。']]],
 [/^file-/,'原文に近い形',[['','決まった表の形が無いファイルを、そのまま並べたものです。左が項目の名前、右が値です。']]]
];
const PAGE=['この資料の見方',[
 ['.gcrumb','いま、どのページにいるかです。左の名前を押すと、最初のページに戻れます。'],
 ['.gstages','工程の切り替えです。左から順に、検査の範囲、業務の分け方、業務のルール、機能、テストの結果と、細かくなります。'],
 ['.gkinds','同じ工程の、資料の細かさの切り替えです。まず「概要」を読み、必要なときに「全文」を開きます。'],
 ['.gsearch','番号や用語で、すべてのページから探せます。「FEAT-0001」のような番号でも探せます。'],
 ['.gdoc','これから人が決めることだけを集めたページです。設計を知りたいだけなら、開かなくて構いません。'],
 ['.gmap','どこに何が書いてあるか迷ったら、ここを開きます。'],
 ['#terms','このページに出てくる用語の意味です。押すと開きます。'],
 ['dfn.t','点線の付いた用語にマウスを載せると、その場で意味が出ます。'],
 ['.idref','FEAT- や REQ- などの番号も、マウスを載せると、何のことかが出ます。'],
 ['.gq:not(.gq-page)','見出しや図の「？ 見方」を押すと、その部分の見方を、順番に説明します。']]];
const strip=id=>(id||'').replace(/^(field|strategy|model|feature|verify)--/,'');
const seen=e=>!!e&&e.getClientRects().length>0;
function scope(h){const lv=+h.tagName[1],o=[h];for(let e=h.nextElementSibling;e;e=e.nextElementSibling){const m=/^H([1-6])$/.exec(e.tagName);if(m&&+m[1]<=lv)break;o.push(e);}return o;}
const all=(sc,sel)=>{const o=[];sc.forEach(e=>{if(e.matches(sel))o.push(e);o.push(...e.querySelectorAll(sel));});return o;};
const txt=e=>[...e.childNodes].filter(n=>!(n.classList&&(n.classList.contains('dim')||n.classList.contains('gq')))).map(n=>n.textContent).join('').replace(/\s+/g,'').trim();
function find(sc,sel){
 if(!sel)return sc[0];
 if(sel==='行見出し')sel='tbody th';
 const m=/^(列|行):(.+)$/.exec(sel);
 if(!m){const a=all(sc.length>1?sc.slice(1):sc,sel);return a.find(seen)||a[0]||null;}
 const want=m[2].replace(/\s+/g,'');
 return all(sc,m[1]==='列'?'thead th':'tr>th:first-child').find(t=>txt(t)===want)||null;
}
let cur=null;
const hole=document.createElement('div');hole.className='gd-hole';
const box=document.createElement('div');box.className='gd-box';box.setAttribute('role','dialog');box.setAttribute('aria-modal','true');box.tabIndex=-1;
box.innerHTML='<div class="gd-h"><b></b><span></span></div><p></p><div class="gd-b"><button type="button" class="gd-x">終わる</button><button type="button" class="gd-p">◀ 前へ</button><button type="button" class="gd-n"></button></div>';
const q=s=>box.querySelector(s);
function rect(st){
 let r=st.el.getBoundingClientRect();let b={l:r.left,t:r.top,r:r.right,b:r.bottom};
 if(/^列:|^thead/.test(st.sel)){const t=st.el.closest('table').getBoundingClientRect();b.b=Math.min(t.bottom,b.b+260);}
 if(/^行:/.test(st.sel)){const t=st.el.parentElement.getBoundingClientRect();b={l:t.left,t:t.top,r:t.right,b:t.bottom};}
 const c=st.el.closest('.scroll');if(c&&st.el!==c){const s=c.getBoundingClientRect();b.l=Math.max(b.l,s.left);b.r=Math.min(b.r,s.right);}
 return b;
}
const DUR=460,ease=t=>t<.5?4*t*t*t:1-Math.pow(-2*t+2,3)/2;
let anim=0,at=null; // at＝いま描いている枠と説明の位置
function goal(){
 const b=rect(cur.steps[cur.i]),W=document.documentElement.clientWidth,H=innerHeight,p=6;
 const l=Math.max(2,b.l-p),t=Math.max(2,b.t-p),r=Math.min(W-2,b.r+p),d=Math.min(H-2,b.b+p),w=box.offsetWidth,h=box.offsetHeight;
 let y=d+10;if(y+h>H-8)y=t-h-10;if(y<8)y=H-h-12;
 return [l,t,Math.max(0,r-l),Math.max(0,d-t),Math.min(Math.max(8,l),W-w-8),Math.max(8,y)];
}
function draw(g){at=g;hole.style.cssText='left:'+g[0]+'px;top:'+g[1]+'px;width:'+g[2]+'px;height:'+g[3]+'px';box.style.left=g[4]+'px';box.style.top=g[5]+'px';}
function place(){if(cur&&!anim)draw(goal());}
function stopAnim(){if(anim)cancelAnimationFrame(anim);anim=0;hole.classList.remove('move');}
function move(y0){
 stopAnim();hole.classList.remove('hit');
 const y1=scrollY,to=goal();
 if(RM||!at){draw(to);return;}
 const from=at;let t0=0;scrollTo({top:y0,behavior:'instant'});draw(from);hole.classList.add('move');
 const step=now=>{if(!cur){anim=0;return;}if(!t0)t0=now;const k=Math.min(1,(now-t0)/DUR),e=ease(k);
  scrollTo({top:y0+(y1-y0)*e,behavior:'instant'});draw(from.map((v,i)=>v+(to[i]-v)*e));
  if(k<1){anim=requestAnimationFrame(step);}else{stopAnim();draw(goal());void hole.offsetWidth;hole.classList.add('hit');}};
 anim=requestAnimationFrame(step);
}
function leave(){if(cur&&cur.hot){cur.hot.dispatchEvent(new Event('pointerleave'));cur.hot=null;}}
function go(i){
 const y0=scrollY;leave();cur.i=i;const st=cur.steps[i],n=cur.steps.length;
 for(let p=st.el;p;p=p.parentElement)if(p.tagName==='DETAILS'&&p!==st.el)p.open=true;
 if(st.act==='click')st.el.click();
 q('.gd-h b').textContent=cur.title;q('.gd-h span').textContent=(i+1)+' / '+n;q('p').textContent=st.text;
 q('.gd-p').disabled=i===0;q('.gd-n').textContent=i===n-1?'✓ 終わる':'次へ ▶';
 const r=st.el.getBoundingClientRect();
 if(r.height>innerHeight*0.55)scrollTo({top:scrollY+r.top-70,behavior:'instant'});else st.el.scrollIntoView({block:'center',inline:'nearest',behavior:'instant'});
 if(st.act==='hover'){st.el.dispatchEvent(new Event('pointerenter'));cur.hot=st.el;}
 move(y0);
}
function end(){if(!cur)return;stopAnim();leave();const b=cur.btn,f=cur.fig;cur=null;hole.remove();box.remove();if(f){const a=f.querySelector('[data-go="0"]');if(a&&a.getAttribute('aria-pressed')!=='true')a.click();}b.focus({preventScroll:true});b.scrollIntoView({block:'nearest'});}
function start(btn,title,sc,defs,fig){
 if(cur)end();
 if(fig){const a=fig.querySelector('[data-go="0"]');if(a&&a.getAttribute('aria-pressed')!=='true')a.click();}
 const steps=[];defs.forEach(([sel,text,act])=>{const el=find(sc,sel);if(!el)return;const cl=el.closest('[data-cap]');if(!seen(el)&&!(cl||el.closest('details:not([open])')))return;steps.push({el,sel,text,act});});
 if(!steps.length)return;
 cur={i:0,steps,title,btn,fig,hot:null};document.body.append(hole,box);const r=btn.getBoundingClientRect();at=[r.left,r.top,r.width,r.height,Math.max(8,Math.min(r.left,document.documentElement.clientWidth-box.offsetWidth-8)),Math.max(8,Math.min(r.bottom+10,innerHeight-190))];go(0);box.focus({preventScroll:true});
}
q('.gd-x').onclick=end;q('.gd-p').onclick=()=>{if(cur&&cur.i>0)go(cur.i-1);};q('.gd-n').onclick=()=>{if(!cur)return;if(cur.i<cur.steps.length-1)go(cur.i+1);else end();};
document.addEventListener('keydown',e=>{if(!cur)return;
 if(e.key==='Escape'){e.preventDefault();end();}
 else if(e.key==='ArrowRight'||e.key==='ArrowLeft'){e.preventDefault();e.stopPropagation();const k=cur.i+(e.key==='ArrowRight'?1:-1);if(k>=0&&k<cur.steps.length)go(k);}
 else if(e.key==='Tab'){const f=[...box.querySelectorAll('button:not(:disabled)')],i=f.indexOf(document.activeElement);e.preventDefault();f[(i+(e.shiftKey?-1:1)+f.length)%f.length].focus();}
},true);
addEventListener('resize',place);addEventListener('scroll',place,{passive:true});
function button(title,run,cls){const b=document.createElement('button');b.type='button';b.className='gq'+(cls?' '+cls:'');b.textContent=cls?'？ この資料の見方':'？ 見方';b.setAttribute('aria-label','「'+title+'」の見方を、順番に説明する');b.title=b.getAttribute('aria-label');b.addEventListener('click',e=>{e.preventDefault();e.stopPropagation();run(b);});return b;}
M.querySelectorAll('figure[data-g]').forEach(f=>{const g=FIG[f.dataset.g];if(!g)return;const b=button(g[0],b=>start(b,g[0],[f],g[1],f));const bar=f.querySelector('.ibar');bar?bar.prepend(b):f.prepend(b);});
CARD.forEach(([sel,t,s])=>M.querySelectorAll(sel).forEach(f=>{if(f.dataset.g||f.querySelector('.gq'))return;f.prepend(button(t,b=>start(b,t,[f],s)));}));
M.querySelectorAll('h2,h3,h4').forEach(h=>{const id=strip(h.id);const g=id&&SEC.find(x=>x[0].test(id));if(g)h.append(button(g[1],b=>start(b,g[1],scope(h),g[2])));});
const top=M.querySelector('.gdocs');if(top)top.prepend(button(PAGE[0],b=>start(b,PAGE[0],[M],PAGE[1]),'gq-page'));
})();
