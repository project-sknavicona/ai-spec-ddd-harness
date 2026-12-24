//! sdh contract：ファイルごとの約束を出す。判定はしない。

use std::io::Write;
use std::path::Path;

use super::contract_text::contract_text;
use super::{EXIT_OK, EXIT_USAGE};
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::json::{JsonValue, ToJson, pretty};
use crate::foundation::domain::path::relative_to;
use crate::gate::domain::file_contract::FileContract;
use crate::specification::application::load::load;

pub fn contract(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    match contracts(args, stderr) {
        Ok(shown) => {
            let _ = stdout.write_all(shown.as_bytes());
            EXIT_OK
        }
        Err(message) => {
            let _ = message.map(|m| writeln!(stderr, "{m}"));
            EXIT_USAGE
        }
    }
}

/// 標準出力に出す文字。1 つでも誤りがあれば、何も出さないよう Err にする。
/// Err の値は誤りの文。引数の読み取りが誤りを表示した後なら None。
fn contracts(args: &[String], stderr: &mut dyn Write) -> Result<String, Option<String>> {
    let options = CommandOptions::new("contract").text("root", ".", "リポジトリの根").text("format", "text", "出力の形（text / json）");
    let given = options.parse(args, stderr).ok_or(None)?;
    let format = given.text("format");
    if !matches!(format, "text" | "json") {
        return Err(Some(format!("--format は text か json です: {format}")));
    }
    if given.positional().is_empty() {
        return Err(Some("使い方: sdh contract [--format text|json] <ファイル>...（ファイルは根からの相対パスか、絶対パス）".into()));
    }
    let root = Path::new(given.text("root"));
    let loaded = load(root).map_err(|e| Some(format!("{e}。--root でリポジトリの根を指定してください")))?;
    let path_of = |file: &String| relative_to(root, file).ok_or_else(|| Some(format!("リポジトリの根の外のファイルです: {file}")));
    let paths: Vec<String> = given.positional().iter().map(path_of).collect::<Result<_, _>>()?;
    let contracts = paths.iter().map(|path| FileContract::collect(&loaded.spec, path));
    Ok(if format == "json" {
        // 0.9.19 と同じく、最後に改行を 2 つ書く
        pretty(&JsonValue::Array(contracts.map(|c| c.to_json()).collect())) + "\n"
    } else {
        contracts.map(|c| contract_text(&c)).collect::<Vec<_>>().join("\n")
    })
}
