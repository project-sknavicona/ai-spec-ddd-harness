//! VOICEVOX の処理が使う環境の値を、環境変数と OS から読む。

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::showcase::domain::voice_engine::VoiceEnvironment;

/// 今の環境の値。
pub fn current() -> VoiceEnvironment {
    from_variables(&|name| std::env::var_os(name))
}

/// 環境変数を読む手段を渡して、環境の値を作る。
pub fn from_variables(variable: &dyn Fn(&str) -> Option<OsString>) -> VoiceEnvironment {
    VoiceEnvironment {
        // UTF-8 でない値は、無いものとして扱う
        url: variable("VOICEVOX_URL").and_then(|url| url.into_string().ok()).unwrap_or_default(),
        command_path: None,
        data_dir: data_dir(variable),
        // podman と docker が、コンテナの中に置くファイル
        in_container: ["/run/.containerenv", "/.dockerenv"].iter().any(|mark| Path::new(mark).exists()),
    }
}

/// 利用者のデータのフォルダー。
fn data_dir(variable: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if cfg!(windows) {
        return variable("LOCALAPPDATA").map(PathBuf::from);
    }
    let given = variable("XDG_DATA_HOME").filter(|dir| !dir.is_empty()).map(PathBuf::from);
    given.or_else(|| Some(Path::new(&variable("HOME")?).join(".local").join("share")))
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn data_dir_prefers_xdg() {
        let with = |xdg: Option<&str>, home: Option<&str>| {
            let value = |v: Option<&str>| v.map(OsString::from);
            data_dir(&|name| if name == "HOME" { value(home) } else { value(xdg) })
        };
        assert_eq!(with(Some("/x"), Some("/h")), Some("/x".into()));
        assert_eq!(with(Some(""), Some("/h")), Some("/h/.local/share".into()));
        assert_eq!(with(None, None), None);
    }
}
