//! テストの結果の名前の `#` の前（go のパッケージ・JUnit のクラス名）が、テストのファイルと合うか。

const SCRIPTS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// 結果の名前 name が、ファイル file のテストのものか。package は、go のテストのパッケージのパス（分からなければ空）。
/// `#` の前が無い結果と、ファイルを表さない書き方（jest-junit の題など）は、見分けられないので合うとみなす。
pub fn is_in_file(name: &str, file: &str, package: &str) -> bool {
    let Some((class, _)) = name.rsplit_once('#').filter(|(class, _)| !class.is_empty()) else { return true };
    let (path, extension) = file.rsplit_once('.').unwrap_or((file, ""));
    match extension {
        "go" => {
            let class: Vec<&str> = class.split('/').collect();
            let folder: Vec<&str> = path.rsplit_once('/').map_or(vec![], |(folder, _)| folder.split('/').collect());
            // JUnit のクラス名は、パッケージの後ろの部分だけのことがある
            if package.is_empty() { is_tail(&class, &folder) } else { package.split('/').collect::<Vec<_>>().ends_with(&class) }
        }
        "java" | "py" => {
            let path: Vec<&str> = path.split('/').collect();
            let class: Vec<&str> = class.split(['.', '/', '$']).collect();
            // クラス名の後ろには、入れ子のクラスの名前が続くことがある
            (1..=class.len()).any(|end| Some(&class[end - 1]) == path.last() && is_tail(&class[..end], &path))
        }
        extension if SCRIPTS.contains(&extension) => {
            // 「Node.js」のように終わる題を、ファイルのパスと取り違えない
            let looks_like_path = !class.contains(char::is_whitespace) && ["/", ".test.", ".spec."].iter().any(|part| class.contains(part));
            let is_path = looks_like_path && class.rsplit_once('.').is_some_and(|(_, extension)| SCRIPTS.contains(&extension));
            !is_path || is_tail(&class.split('/').collect::<Vec<_>>(), &file.split('/').collect::<Vec<_>>())
        }
        _ => true,
    }
}

/// 片方が、もう片方の後ろの部分か。
fn is_tail(a: &[&str], b: &[&str]) -> bool {
    a.ends_with(b) || b.ends_with(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_of_another_file_is_not_used() {
        for (name, file, package, want) in [
            ("TestX", "a/x_test.go", "m/a", true),
            ("m/a#TestX", "a/x_test.go", "m/a", true),
            ("a#TestX", "a/x_test.go", "m/a", true),
            ("m/b/domain#TestX", "a/domain/x_test.go", "m/a/domain", false),
            ("m/a/domain#TestX", "back/a/domain/x_test.go", "m/a/domain", true),
            ("m/b/domain#TestX", "a/domain/x_test.go", "", false),
            ("m/a/domain#TestX", "a/domain/x_test.go", "", true),
            ("m#TestX", "x_test.go", "m", true),
            ("m/a#TestX", "x_test.go", "m", false),
            ("a.XTest#link", "src/test/java/a/XTest.java", "", true),
            ("a.XTest$Inner#link", "src/test/java/a/XTest.java", "", true),
            ("b.XTest#link", "src/test/java/a/XTest.java", "", false),
            ("a.OtherXTest#link", "src/test/java/a/XTest.java", "", false),
            ("tests.test_x.TestC#test_a", "back/tests/test_x.py", "", true),
            ("tests.test_y#test_a", "tests/test_x.py", "", false),
            ("src/x.test.ts#a", "front/src/x.test.ts", "", true),
            ("src/y.test.ts#a", "src/x.test.ts", "", false),
            ("src/y.test.tsx#a", "src/x.test.ts", "", false),
            ("画面 開く#開く", "src/x.test.ts", "", true),
            ("runs on Node.js#runs on Node.js", "src/x.test.ts", "", true),
            ("Node.js#a", "src/x.test.ts", "", true),
            ("y.test.ts#a", "x.test.ts", "", false),
        ] {
            assert_eq!(is_in_file(name, file, package), want, "{name} {file}");
        }
    }
}
