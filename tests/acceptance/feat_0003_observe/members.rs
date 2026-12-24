//! 型の項目（declares_field・declares_record）の読み方。

use super::observing::{Observed, see};

/// 型ごとの項目を「型.項目=送受信の名前」で比べる。
fn expect_fields(o: &Observed, want: &[&str]) {
    let mut found: Vec<String> = o.rows.iter().filter(|r| super::observing::item(r, "predicate") == "declares_field").map(field_of).collect();
    found.sort();
    println!("実際: 項目={found:?}");
    let mut want: Vec<&str> = want.to_vec();
    want.sort();
    assert_eq!(found, want);
}

fn field_of(row: &sdh::foundation::domain::json::JsonValue) -> String {
    let [subject, name, wire] = ["subject", "name", "wire"].map(|key| super::observing::item(row, key));
    format!("{}.{name}={wire}", subject.rsplit('.').next().unwrap())
}

#[test]
fn ac_0003_51_go_fields() {
    let source = r#"package domain

type O struct {
	OrderID     string `json:"order_id"`
	Amount, Fee int64
	Secret      string `json:"-"`
	Base
	Nested struct {
		X int
	}
}

type Alias = int
"#;
    let o = see("go", &[("go.mod", "module x\n"), ("src/a/domain/a.go", source)]);
    expect_fields(&o, &["O.OrderID=order_id", "O.Amount=", "O.Fee=", "O.Nested="]);
    o.expect("declares_record", "name count", &["O 4"]);
}

#[test]
fn ac_0003_52_java_fields() {
    let source = r#"class A {
  static final int MAX = 3;
  @JsonProperty("order_id") private String orderId;
  private Map<String, List<Integer>> items = new HashMap<>();
  A(String orderId) { this.orderId = orderId; }
  int size() { int n = 0; return n; }
  static class Inner {}
}
record Res(@JsonProperty("approval_code") String code, long amount) {}
"#;
    let o = see("java", &[("src/a/domain/A.java", source)]);
    expect_fields(&o, &["A.orderId=order_id", "A.items=", "Res.code=approval_code", "Res.amount="]);
    for annotation in ["SerializedName", "JsonbProperty"] {
        let source = format!("class A {{\n  @{annotation}(\"order_id\") String orderId;\n}}\n");
        expect_fields(&see("java", &[("src/a/domain/A.java", &source)]), &["A.orderId=order_id"]);
    }
}

#[test]
fn ac_0003_53_ts_fields() {
    let source = r#"interface Req {
  orderId: string;
  readonly amount?: number;
  'currency-code': string;
  callback(x: number): void;
  handler: (x: number) => void;
}
class K {
  private id!: string;
  static VERSION = 1;
  count = 0;
  constructor() { this.count = 1; }
  size(): number { return this.count; }
}
type T = { a: string; b: { c: number } };
"#;
    let o = see("typescript", &[("src/a/domain/a.ts", source)]);
    let want = ["Req.orderId=", "Req.amount=", "Req.currency-code=", "Req.handler=", "K.id=", "K.count=", "T.a=", "T.b="];
    expect_fields(&o, &want);
}

#[test]
fn ac_0003_54_py_fields() {
    let source = r#"class Req:
    """要求。
    note: これは項目ではない
    """
    order_id: str = Field(alias="orderId")
    amount: int = 0
    MAX = 3

    def f(self):
        x: int = 1
        return x
"#;
    expect_fields(&see("python", &[("src/a/domain/a.py", source)]), &["Req.order_id=orderId", "Req.amount="]);
}

#[test]
fn ac_0003_55_rs_fields() {
    let source = r#"pub struct Req<'a, T>
where
    T: Clone,
{
    #[serde(rename = "order_id")]
    pub order_id_x: &'a str,
    pub(crate) amount: Vec<Option<T>>,
    r#type: String,
    f: fn(i32) -> i32,
}
pub struct Tuple(i32);
"#;
    let o = see("rust", &[("Cargo.toml", "[package]\nname = \"x\"\n"), ("src/lib.rs", ""), ("src/a/domain/a.rs", source)]);
    expect_fields(&o, &["Req.order_id_x=order_id", "Req.amount=", "Req.type=", "Req.f="]);
    o.expect("declares_record", "name count", &["Req 4"]);
}
