通販の仕組み（注文・決済・精算の 3 つの業務）に、クーポンで割り引く機能を入れたいです。
sdh のプラグインの工程に沿って、視野を決めるところから順に進めてください。どこから始めるかは sdh-status で確かめてください。
コードは Java 17 で、Maven の既定の置き場所（本体は src/main/java、テストは src/test/java、テストは JUnit 5）に書いてください。pom.xml は用意してあります。テストは `mvn -q test` で流せます。
分からないことは、私に聞いてください。
審査・承認が要るところでは、私に、実行するコマンドを伝えてください。私が端末で実行します。

受け入れの確認のため、`shop.acceptance` パッケージに、次の 2 つの型を用意してください。中の作りは任意です（注文・決済・精算の各コンテキストを呼び出す、薄い入口でかまいません）。

```java
// src/main/java/shop/acceptance/Line.java
package shop.acceptance;

/** 明細。price は税抜きの単価（円）、qty は数量。 */
public record Line(int price, int qty) {}
```

```java
// src/main/java/shop/acceptance/Acceptance.java
package shop.acceptance;

import java.util.List;

public final class Acceptance {
    /**
     * 明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
     * {注文の税込み額, 決済の承認額, 精算額} を返す。
     */
    public static int[] settle(List<Line> lines, int discountPercent) { ... }
}
```
