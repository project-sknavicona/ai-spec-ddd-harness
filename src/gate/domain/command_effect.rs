//! Bash のコマンドの語から分かること：書き込み先・フォルダーの移動・人だけが使う sdh のコマンド。

use super::shell::ShellCommand;
use crate::foundation::domain::path::{base, clean, is_absolute, to_slash};

/// 人の端末でしか実行できない sdh のコマンド。
const HUMAN_ONLY: [&str; 7] = ["examine", "approve", "accept", "restart", "undo", "delegate", "complete"];

/// 人だけが使う sdh のコマンドを実行するなら、拒否する理由。sdh の直後の語で見分け、使い方を見るだけの実行は除く。
pub fn human_only_refusal(command: &ShellCommand) -> Option<String> {
    let [program, name, arguments @ ..] = command.words.as_slice() else { return None };
    let is_sdh = matches!(base(&to_slash(program)), "sdh" | "sdh.exe");
    // ほかの引数が一緒にあれば、使い方の表示とはみなさない。引数の読み方の違いで、審査・承認が実行されないようにするため
    let asks_usage = matches!(arguments, [only] if matches!(only.as_str(), "--help" | "-h"));
    (is_sdh && HUMAN_ONLY.contains(&name.as_str()) && !asks_usage).then(|| {
        format!("sdh {name} は人の端末でしか実行できません。AI のセッションからは実行しないでください。人に、端末で実行するよう依頼してください")
    })
}

/// `cd` か `pushd` なら、folder から移動した先のフォルダー。移動先を書いていなければ None。
pub fn moved_folder(command: &ShellCommand, folder: &str) -> Option<String> {
    let (name, arguments) = command.words.split_first()?;
    let to = arguments.iter().find(|a| !a.starts_with('-')).filter(|_| name == "cd" || name == "pushd")?;
    Some(if is_absolute(to) { clean(&to_slash(to)) } else { clean(&format!("{folder}/{}", to_slash(to))) })
}

/// 書き換えると語から分かるファイルかフォルダー。`>` の行き先が先に並ぶ。
pub fn write_targets(command: &ShellCommand) -> Vec<String> {
    let mut targets = command.redirects.clone();
    let Some((program, arguments)) = command.words.split_first() else { return targets };
    let program = program.rsplit('/').next().unwrap_or(program);
    if program == "dd" {
        targets.extend(arguments.iter().filter_map(|a| a.strip_prefix("of=")).map(str::to_string));
        return targets;
    }
    let files: Vec<String> = arguments.iter().filter(|a| !a.starts_with('-')).cloned().collect();
    match program {
        "tee" | "touch" | "truncate" | "rm" | "rmdir" | "mkdir" | "unlink" | "shred" => targets.extend(files),
        "cp" | "install" | "ln" | "rsync" => targets.extend(files.split_last().filter(|(_, from)| !from.is_empty()).map(|(to, _)| to.clone())),
        "mv" => {
            if let Some((to, from)) = files.split_last().filter(|(_, from)| !from.is_empty()) {
                targets.push(to.clone());
                // 移動元からもファイルが無くなる
                targets.extend_from_slice(from);
            }
        }
        "sed" | "perl" | "ruby" if arguments.iter().any(|a| a.starts_with("-i") || a == "--in-place" || a.starts_with("--in-place=")) => {
            let has_script_option = arguments.iter().any(|a| matches!(a.as_str(), "-e" | "-f" | "--expression" | "--file"));
            // オプションで渡していなければ、始めの引数は書き換えの式
            targets.extend(files.into_iter().skip(usize::from(!has_script_option)));
        }
        _ => {}
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::domain::shell::read_commands;

    #[test]
    fn targets_of_each_command() {
        for (line, want) in [
            ("tee -a a b > c", vec!["c", "a", "b"]),
            ("cp -r a b c", vec!["c"]),
            ("cp a", vec![]),
            ("/bin/mv a b c", vec!["c", "a", "b"]),
            ("sed -i s/a/b/ f g", vec!["f", "g"]),
            ("sed -i.bak -e s/a/b/ f", vec!["s/a/b/", "f"]),
            ("sed s/a/b/ f", vec![]),
            ("dd if=a of=b", vec!["b"]),
            ("cat a", vec![]),
        ] {
            assert_eq!(write_targets(&read_commands(line)[0]), want, "{line}");
        }
    }

    /// 出力の向け先に隠しても、人だけが使うコマンドの実行を見つける。
    #[test]
    fn human_only_in_redirects() {
        for line in ["true >&$(sdh approve model)", "true >&`sdh approve model`", "true > $(sdh approve model)"] {
            assert!(read_commands(line).iter().any(|c| human_only_refusal(c).is_some()), "{line}");
        }
    }

    #[test]
    fn folder_moves() {
        let moved = |line: &str| moved_folder(&read_commands(line)[0], "/r/x");
        assert_eq!(moved("cd ../y").as_deref(), Some("/r/y"));
        assert_eq!(moved("pushd -n /z/").as_deref(), Some("/z"));
        assert_eq!(moved("cd"), None);
        assert_eq!(moved("ls a"), None);
    }
}
