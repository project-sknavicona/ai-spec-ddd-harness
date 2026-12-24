//! sdh migrate：spec/ の YAML の形式を、この版の sdh コマンドが読める版に移す。--dry-run なら書き換えない。

use std::sync::LazyLock;

use regex::Regex;

use super::flags::Flags;
use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, Io, VERSION, root_of};
use crate::spec::schema::FORMAT_VERSION;
use crate::util::{join, walk_files};

/// ある種類の形式を、版 from から from+1 へ移す手順。
/// 形式を変えるときは版を上げ、ここに手順を足す（02 の「形式の版」）。旧い版から順に当てていく。
struct Migration {
    kind: &'static str,
    from: &'static str,
    apply: fn(&str) -> Result<String, String>,
}

/// 移す手順の一覧。今の形式の版は 1 だけなので、まだ無い。
const MIGRATIONS: &[Migration] = &[];

static RE_FORMAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^format:\s*sdh/([a-z-]+)@([0-9]+)\s*$").unwrap());

pub fn cmd_migrate(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("migrate");
    fs.string("root", ".", "リポジトリの根").bool("dry-run", "書き換えずに、移すファイルを示すだけ");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let dry = fs.flag("dry-run");
    let mut files = vec![];
    walk_files(&root.join("spec"), &|_| false, &mut files);
    let mut files: Vec<String> = files.into_iter().filter(|f| f.ends_with(".yaml")).map(|f| format!("spec/{f}")).collect();
    files.sort();
    let (mut moved, mut newer) = (0, 0);
    let current: u64 = FORMAT_VERSION.parse().unwrap_or(0);
    for rel in files {
        let p = join(&root, &rel);
        let Ok(mut content) = std::fs::read_to_string(&p) else { continue };
        let Some(m) = RE_FORMAT.captures(&content) else { continue };
        let (kind, ver) = (m[1].to_string(), m[2].to_string());
        if ver == FORMAT_VERSION {
            continue;
        }
        if ver.parse::<u64>().unwrap_or(0) > current {
            let _ = writeln!(io.stdout, "{rel}：形式 sdh/{kind}@{ver} は、このバージョンの sdh コマンド（{VERSION}）より新しいバージョンです。sdh コマンドを新しくしてください");
            newer += 1;
            continue;
        }
        let mut changed = false;
        for mg in MIGRATIONS {
            if mg.kind == kind && mg.from == ver {
                match (mg.apply)(&content) {
                    Ok(out) => {
                        content = out;
                        changed = true;
                    }
                    Err(e) => {
                        let _ = writeln!(io.stderr, "{rel}：移せません: {e}");
                        return EXIT_FAIL;
                    }
                }
            }
        }
        if !changed {
            let _ = writeln!(io.stdout, "{rel}：形式 sdh/{kind}@{ver} を移す手順がありません");
            newer += 1;
            continue;
        }
        moved += 1;
        if dry {
            let _ = writeln!(io.stdout, "{rel}：移します");
            continue;
        }
        if let Err(e) = std::fs::write(&p, content) {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
        let _ = writeln!(io.stdout, "{rel}：移しました");
    }
    if moved == 0 && newer == 0 {
        let _ = writeln!(io.stdout, "移すファイルはありません（すべて今の形式のバージョンです）");
    }
    if newer > 0 { EXIT_FAIL } else { EXIT_OK }
}
