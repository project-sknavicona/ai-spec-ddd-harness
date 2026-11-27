package java

import (
	"strings"
	"testing"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	tt "github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/telescopetest"
)

// Java の読み取り：パッケージのフォルダーを部品にし、型の宣言・import の依存（層をまたぐもの）・テストと受入基準の結び付き・
// 実行時の結び付き（DI・リフレクション）の未観測を出す。
func TestObserve(t *testing.T) {
	root := tt.Write(t, map[string]string{
		"src/main/java/shop/ordering/domain/Order.java": `package shop.ordering.domain;

import java.util.List;
import shop.ordering.infra.OrderDao;

/** 注文 */
public class Order {
    private OrderDao dao;
    static class Line {}
}
`,
		"src/main/java/shop/ordering/domain/Money.java": "package shop.ordering.domain;\npublic record Money(long v) {}\n",
		"src/main/java/shop/ordering/infra/OrderDao.java": `package shop.ordering.infra;

import shop.ordering.domain.*;
import org.springframework.beans.factory.annotation.Autowired;

public class OrderDao {
    @Autowired Object x;
    void f() throws Exception { Class.forName("shop.X"); }
}
`,
		"src/test/java/shop/ordering/domain/OrderTest.java": `package shop.ordering.domain;

import org.junit.jupiter.api.*;

class OrderTest {
    // AC-0001-01
    @Test
    void places() {}

    @Test
    @DisplayName("AC-0001-02 と AC-0001-03")
    void rounds() {}

    @ParameterizedTest
    void ac_0001_04_param() {}

    void helper() {} // AC-0009-09 はテストではない
}
`,
	})
	sc := tt.Scope(root, []string{"src/**"}, "src/main/java/shop/ordering/domain/**=ordering/domain", "src/main/java/shop/ordering/infra/**=ordering/infrastructure", "src/test/java/**=ordering/test")
	facts, unread := Observe(sc, spec.Reader{Lang: "java", By: "telescope"}, "0.1.0")
	lines := tt.Lines(facts)
	tt.Has(t, lines, "is_unit", "src/main/java/shop/ordering/domain", "name=shop.ordering.domain", "layer=domain")
	tt.Has(t, lines, "declares_type", "src/main/java/shop/ordering/domain.Order", "name=Order")
	tt.Has(t, lines, "declares_type", "src/main/java/shop/ordering/domain.Money", "name=Money") // record も型
	// domain → infrastructure の依存（LAYER-DIRECTION の材料）。java.util の import は依存にしない
	tt.Has(t, lines, "depends_on", "src/main/java/shop/ordering/domain", "target=src/main/java/shop/ordering/infra", "to_layer=infrastructure")
	tt.None(t, lines, "depends_on", "target=java/util")
	// テスト：コメント・@DisplayName・小文字のメソッド名から ID を読む。@Test の無いメソッドは読まない
	tt.Has(t, lines, "tested_by", "AC-0001-01", "test=places")
	tt.Has(t, lines, "tested_by", "AC-0001-02", "test=rounds")
	tt.Has(t, lines, "tested_by", "AC-0001-03", "test=rounds")
	tt.Has(t, lines, "tested_by", "AC-0001-04", "test=ac_0001_04_param")
	tt.None(t, lines, "tested_by", "AC-0009-09")
	un := strings.Join(tt.Unread(unread), "\n")
	if !strings.Contains(un, "OrderDao.java の実行時の結び付き") || !strings.Contains(un, "@Autowired") {
		t.Errorf("DI・リフレクションの未観測がありません:\n%s", un)
	}
}

// 文字コード：Shift_JIS の指定があれば、日本語の名前のクラスも読める。
func TestObserveShiftJIS(t *testing.T) {
	src := []byte("package a.domain;\npublic class \x92\x8d\x95\xb6 {}\n") // 注文（Shift_JIS）
	root := tt.Write(t, map[string]string{"src/a/domain/X.java": string(src)})
	sc := tt.Scope(root, []string{"src/**"}, "src/a/domain/**=a/domain")
	facts, unread := Observe(sc, spec.Reader{Lang: "java", By: "telescope", Encoding: "shift_jis"}, "0.1.0")
	tt.Has(t, tt.Lines(facts), "declares_type", "name=注文")
	if len(unread) != 0 {
		t.Errorf("未観測があります：%v", tt.Unread(unread))
	}
}
