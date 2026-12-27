//! go.mod の読み取り。

/// go.mod の module のパス。`module ( … )` の形と、行末のコメントも読む。無ければ空。
pub fn module_path(go_mod: &str) -> String {
    let unquoted = |text: &str| text.trim_matches(['"', '`']).to_string();
    let mut in_group = false;
    for line in go_mod.strip_prefix('\u{feff}').unwrap_or(go_mod).lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        if in_group && !line.is_empty() {
            return unquoted(line);
        }
        let Some(rest) = line.strip_prefix("module").filter(|r| r.starts_with([' ', '\t', '(', '"', '`'])) else { continue };
        match rest.trim() {
            "(" => in_group = true,
            path => return unquoted(path),
        }
    }
    String::new()
}
