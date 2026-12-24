//! コンテナの実行環境と curl をまねるスクリプト、VOICEVOX ENGINE の小さな配布物。

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use sdh::showcase::domain::voice_engine::VoiceEnvironment;

use super::super::support::Workspace;

/// まねるコマンドを置く場所。呼ばれたコマンドと引数を calls に残す。
pub struct FakeTools {
    folder: Workspace,
}

impl FakeTools {
    /// 何のコマンドも無い状態。
    pub fn none() -> FakeTools {
        let folder = Workspace::empty();
        folder.write("calls", "").write("bin/.keep", "").write("data/.keep", "").write("release/.keep", "");
        FakeTools { folder }
    }

    /// コマンドを足す。body は sh のスクリプト。$DIR は、印のファイルなどを置くフォルダー。
    pub fn with(self, name: &str, body: &str) -> FakeTools {
        let dir = self.folder.path().display();
        let text = format!("#!/bin/sh\nPATH=/usr/bin:/bin\nDIR='{dir}'\necho \"{name} $*\" >> \"$DIR/calls\"\n{body}\n");
        let path = format!("bin/{name}");
        self.folder.write(&path, text);
        std::fs::set_permissions(self.folder.join(&path), std::fs::Permissions::from_mode(0o755)).unwrap();
        self
    }

    /// info が失敗する実行環境。
    pub fn broken_runtime(self, name: &str) -> FakeTools {
        self.with(name, "exit 1")
    }

    /// 起動に成功する実行環境。run で印のファイル running を作り、stop と rm で消す。
    pub fn runtime(self, name: &str) -> FakeTools {
        self.with(name, "case \"$1\" in run) touch \"$DIR/running\";; stop|rm) rm -f \"$DIR/running\";; esac")
    }

    /// 配布物を返す curl。無いものを頼まれたら失敗する。
    pub fn curl(self) -> FakeTools {
        self.with(
            "curl",
            "for last; do :; done\nwhile [ $# -gt 1 ]; do [ \"$1\" = -o ] && out=$2; shift; done\ncase \"$last\" in *.7z.txt) from=list;; *) from=$(basename \"$last\");; esac\ncp \"$DIR/release/$from\" \"$out\"",
        )
    }

    /// 配布物を置く。parts は、一覧に書く分割ファイルの名前と内容。
    pub fn release(self, parts: &[(&str, &[u8])]) -> FakeTools {
        let names: Vec<&str> = parts.iter().map(|(name, _)| *name).collect();
        self.folder.write("release/list", names.join("\n"));
        for (name, content) in parts.iter().filter(|(name, _)| !name.contains(['/', '\\'])) {
            self.folder.write(&format!("release/{name}"), content);
        }
        self
    }

    pub fn environment(&self) -> VoiceEnvironment {
        VoiceEnvironment {
            url: String::new(),
            command_path: Some(self.folder.join("bin").into_os_string()),
            data_dir: Some(self.folder.join("data")),
            in_container: false,
        }
    }

    /// 起動している間だけある、印のファイル。
    pub fn running(&self) -> PathBuf {
        self.folder.join("running")
    }

    /// 起動した VOICEVOX ENGINE が終わるまで待つ。
    pub fn wait_until_stopped(&self) {
        let begin = Instant::now();
        while self.running().exists() {
            assert!(begin.elapsed() < Duration::from_secs(20), "VOICEVOX ENGINE が終わらない");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// 呼ばれたコマンドと引数。順に並ぶ。
    pub fn calls(&self) -> Vec<String> {
        let calls: Vec<String> = self.folder.read("calls").lines().map(str::to_string).collect();
        println!("実際: 実行したコマンド={calls:#?}");
        calls
    }

    /// 利用者のデータのフォルダーの中のファイル。
    pub fn data_files(&self) -> Vec<String> {
        let files = self.folder.files().into_iter().filter(|path| path.starts_with("data/") && !path.ends_with(".keep")).collect();
        println!("実際: 入れたファイル={files:?}");
        files
    }

    /// data の外も含めた、すべてのファイル。
    pub fn all_files(&self) -> Vec<String> {
        self.folder.files()
    }
}

/// 起動すると印のファイルを作り、停止を頼まれると消す、VOICEVOX ENGINE の実行ファイル。
pub fn engine_program(tools: &FakeTools) -> String {
    let running = tools.running().display().to_string();
    // 停止を頼まれなくても、30 秒で終わる
    format!(
        "#!/bin/sh\necho \"$*\" > '{running}'\ntrap \"rm -f '{running}'; exit 0\" TERM\nn=0\nwhile [ $n -lt 300 ]; do sleep 0.1; n=$((n+1)); done\n"
    )
}

/// 圧縮しない 7z。ファイル 1 つごとに 1 つの塊にする。
pub fn seven_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let packed: Vec<u8> = files.iter().flat_map(|(_, content)| content.to_vec()).collect();
    let sizes: Vec<u8> = files.iter().flat_map(|(_, content)| number(content.len())).collect();
    let count = number(files.len());
    let mut header = vec![0x01, 0x04];
    // 塊の位置と大きさ
    header.extend([vec![0x06, 0], count.clone(), vec![0x09], sizes.clone(), vec![0]].concat());
    // 塊の読み方（そのまま）と、元の大きさと CRC
    header.extend([vec![0x07, 0x0b], count.clone(), vec![0]].concat());
    files.iter().for_each(|_| header.extend([1, 1, 0]));
    header.extend([vec![0x0c], sizes, vec![0x0a, 1]].concat());
    files.iter().for_each(|(_, content)| header.extend(crc32(content).to_le_bytes()));
    // 塊の終わり、塊の中のファイル（1 つずつなので書くことが無い）、位置の終わり
    header.extend([0, 0x08, 0, 0]);
    // ファイルの名前（UTF-16）
    let names: Vec<u8> = files.iter().flat_map(|(name, _)| name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)).collect();
    header.extend([vec![0x05], count, vec![0x11], number(names.len() + 1), vec![0], names, vec![0, 0]].concat());

    let mut place = (packed.len() as u64).to_le_bytes().to_vec();
    place.extend((header.len() as u64).to_le_bytes());
    place.extend(crc32(&header).to_le_bytes());
    let start = [b"7z\xbc\xaf\x27\x1c\0\x04".to_vec(), crc32(&place).to_le_bytes().to_vec()].concat();
    [start, place, packed, header].concat()
}

/// 7z の可変長の数。
fn number(n: usize) -> Vec<u8> {
    match n {
        0..0x80 => vec![n as u8],
        0x80..0x4000 => vec![0x80 | (n >> 8) as u8, n as u8],
        _ => panic!("テストの配布物が大きすぎる: {n}"),
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |crc, b| (0..8).fold(crc ^ u32::from(*b), |c, _| (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())))
}
