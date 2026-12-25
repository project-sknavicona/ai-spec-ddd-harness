//! 実際にあるコマンドとオプションの一覧。

use std::collections::BTreeSet;

/// コマンドかサブコマンド 1 つと、使えるオプション。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntry {
    pub command: String,
    pub subcommand: Option<String>,
    /// `-` を除いた名前。
    pub options: BTreeSet<String>,
}

/// 文書の検査の基準にする一覧。呼び出す側が作って渡す。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandList {
    entries: Vec<CommandEntry>,
}

impl CommandList {
    pub fn new() -> CommandList {
        CommandList::default()
    }

    /// コマンドを加える。サブコマンドを省いて実行できるコマンドは、省いたときのオプションを渡す。
    pub fn command(self, command: &str, options: &[&str]) -> CommandList {
        self.with(command, None, options)
    }

    /// サブコマンドを加える。
    pub fn subcommand(self, command: &str, subcommand: &str, options: &[&str]) -> CommandList {
        self.with(command, Some(subcommand), options)
    }

    fn with(mut self, command: &str, subcommand: Option<&str>, options: &[&str]) -> CommandList {
        let options = options.iter().map(|o| o.to_string()).collect();
        self.entries.push(CommandEntry { command: command.into(), subcommand: subcommand.map(Into::into), options });
        self
    }

    pub fn entries(&self) -> &[CommandEntry] {
        &self.entries
    }

    /// コマンドの名前。
    pub fn names(&self) -> BTreeSet<&str> {
        self.entries.iter().map(|e| e.command.as_str()).collect()
    }

    pub fn has_command(&self, command: &str) -> bool {
        self.of(command).next().is_some()
    }

    /// サブコマンドのあるコマンドで、その名前のサブコマンドが無いか。
    pub fn lacks_subcommand(&self, command: &str, subcommand: &str) -> bool {
        let mut known = self.of(command).filter_map(|e| e.subcommand.as_deref()).peekable();
        known.peek().is_some() && !known.any(|s| s == subcommand)
    }

    /// オプションが使えるか。サブコマンドが分からなければ、そのコマンドのどれかで使えればよい。
    pub fn accepts(&self, command: &str, subcommand: Option<&str>, option: &str) -> bool {
        let exact = |e: &&CommandEntry| e.subcommand.as_deref() == subcommand;
        let known = self.of(command).any(|e| exact(&e));
        self.of(command).filter(|e| !known || exact(e)).any(|e| e.options.contains(option))
    }

    fn of<'a>(&'a self, command: &'a str) -> impl Iterator<Item = &'a CommandEntry> {
        self.entries.iter().filter(move |e| e.command == command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subcommand_decides_the_options() {
        let list = CommandList::new().command("story", &["root"]).subcommand("story", "tree", &["depth"]).subcommand("ci", "signoffs", &["base"]);
        assert!(list.accepts("story", Some("tree"), "depth") && !list.accepts("story", None, "depth"));
        // サブコマンドが必ず要るコマンドは、書いていなければ全部のオプションを認める
        assert!(list.accepts("ci", None, "base") && !list.accepts("ci", None, "depth"));
        assert!(list.lacks_subcommand("story", "tre") && !list.lacks_subcommand("story", "tree"));
        assert!(!CommandList::new().command("check", &[]).lacks_subcommand("check", "x"));
    }
}
