//! sdh コマンドの入口。処理は src/entry/ に任せる。

fn main() {
    std::process::exit(sdh::entry::start());
}
