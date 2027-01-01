//! 0.9.19 の後に変わった sdh check の出力。0.9.19 の記録に加えてから、今の出力と比べる（詳細 FEAT-0024-COMPAT の「置き換え」）。
//! 変わるのは次の 2 つ：環境契約が無いまま os/exec を使う例の警告（FEAT-0025-ENVIRONMENT）と、ID の形の誤りの文（課題 #90）。

/// os/exec を使う Go のコードがあり、環境契約が無い例。
const CASE: &str = "22-code-observation";

const MESSAGE: &str = "コンテキスト payment のコードがプロセスを起動しますが（os/exec）、動作で使う環境契約がありません。起動するコマンドの挙動が変わっても気づけません";
const QUESTION: &str = "起動するコマンドの、前提にしている挙動を、spec/field.yaml の environment_contracts に書きますか";

/// from は 1 か所だけにある。
fn replace_one(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "記録に {from:?} が 1 か所だけある");
    text.replace(from, to)
}

/// ID の形の誤りの文を、今の文にする。
pub fn form(record: &str) -> String {
    record.replace("-<4 桁以上の番号>。後ろに", "-<番号>。番号は、sdh new が付ける 8 文字か、4 桁以上の数字。後ろに")
}

/// sdh check --format json の出力 record に、警告 1 件を加え、形の誤りの文を直す。
pub fn json(case: &str, record: &str) -> String {
    if case != CASE {
        return form(record);
    }
    let finding = format!(
        r#"    {{
      "law": "ENV-DECLARED",
      "gap": "spec",
      "severity": "warning",
      "degree": 2,
      "strength": "verified",
      "message": "{MESSAGE}",
      "question": "{QUESTION}",
      "facts": [
        "F-5d00ec04684c59e3",
        "F-5d00ec04684c59e3"
      ],
      "trace": [
        "src/payment/application/runner.go:5"
      ]
    }}"#
    );
    replace_one(record, "    }\n  ],\n  \"unobserved\"", &format!("    }},\n{finding}\n  ],\n  \"unobserved\""))
}

/// sdh check --format text の出力 record に、警告 1 件を加える。
pub fn text(case: &str, record: &str) -> String {
    if case != CASE {
        return record.into();
    }
    let finding = format!("[警告] ENV-DECLARED src/payment/application/runner.go:5  {MESSAGE}\n  問い: {QUESTION}\n\n");
    replace_one(record, "\n未観測 3 件", &format!("\n{finding}未観測 3 件"))
}

/// sdh check --format sarif の出力 record に、規則 1 件と警告 1 件を加える。後ろの規則の番号は 1 つずつ増える。
pub fn sarif(case: &str, record: &str) -> String {
    if case != CASE {
        return record.into();
    }
    let rule = r#"            {
              "id": "ENV-DECLARED",
              "shortDescription": {
                "text": "プロセスを起動するコンテキストに、動作で使う環境契約があるか"
              }
            },
"#;
    let result = format!(
        r#"        }},
        {{
          "ruleId": "ENV-DECLARED",
          "ruleIndex": 1,
          "level": "warning",
          "message": {{
            "text": "{MESSAGE}\n問い：{QUESTION}"
          }},
          "locations": [
            {{
              "physicalLocation": {{
                "artifactLocation": {{
                  "uri": "src/payment/application/runner.go"
                }},
                "region": {{
                  "startLine": 5
                }}
              }}
            }}
          ],
          "properties": {{
            "gap": "spec",
            "degree": 2,
            "strength": "verified"
          }}
        }}
      ],
      "properties""#
    );
    let shifted: String = record.split_inclusive('\n').map(shift_rule_index).collect();
    let next = "            {\n              \"id\": \"GLOSSARY-CODE-NAME\"";
    let with_rule = replace_one(&shifted, next, &format!("{rule}{next}"));
    replace_one(&with_rule, "        }\n      ],\n      \"properties\"", &result)
}

/// ruleIndex の行なら、1 以上の番号を 1 つ増やす。
fn shift_rule_index(line: &str) -> String {
    let Some(number) = line.trim().strip_prefix("\"ruleIndex\": ").and_then(|n| n.strip_suffix(',')) else { return line.into() };
    match number.parse::<usize>().expect("規則の番号") {
        0 => line.into(),
        n => line.replace(number, &(n + 1).to_string()),
    }
}

/// 使い方の出力 record に、合議の 3 票と、リスクの容認（FEAT-0XAYH0KW-RISK）の違いを加える。
pub fn usage(title: &str, record: Vec<String>) -> Vec<String> {
    let replaced = |from: &str, to: &str| {
        assert_eq!(record.iter().filter(|l| l.contains(from)).count(), 1, "記録に {from:?} が 1 か所だけある");
        record.iter().map(|l| l.replace(from, to)).collect()
    };
    match title {
        "$ sdh help" => replaced("AI の合議（賛成派 2・中立 1・反対派 2）の票を検査し、過半数が賛成なら", "AI の合議（賛成派 1・中立 1・反対派 1）の票を検査し、2 票以上が賛成なら"),
        "$ sdh panel -h" => replaced("votes: 5 票", "votes: 3 票"),
        "$ sdh accept" => {
            let mut lines = record.clone();
            lines.extend(
                [
                    "2|　　　　　sdh accept --risk <内容> --at <位置> --level <レベル> --reason <理由> [--until <期限 YYYY-MM-DD>] [-y]",
                    "2|　　　　　sdh accept --list",
                    "2|　　　　　sdh accept --remove --risk <内容> --at <位置> [-y]",
                ]
                .map(String::from),
            );
            lines
        }
        "$ sdh accept -h" => {
            let mut lines = record.clone();
            lines.extend(
                [
                    "2|  -risk string",
                    "2|    \t容認するリスクの内容（sdh status に出る文）",
                    "2|  -level string",
                    "2|    \t容認する指摘のレベル（このレベルまで）",
                    "2|  -list",
                    "2|    \t容認したリスクの一覧を出す",
                    "2|  -remove",
                    "2|    \t容認したリスクを取り下げる",
                ]
                .map(String::from),
            );
            lines
        }
        _ => record,
    }
}
