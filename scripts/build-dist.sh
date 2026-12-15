#!/usr/bin/env bash
# 配る実行ファイル（libexec/sdh-<ターゲット>。Linux・Windows・macOS の、x86_64 と ARM64 の 6 つ）を、1 台の Linux（WSL を含む）からまとめて作る。
# マーケットプレイスから入れた人は Rust を持たないので、libexec/ をコミットしておく。
# ふだんは GitHub Actions（.github/workflows/build-dist.yml）が、ターゲットごとに並べて作り、ブランチにコミットする。
# 手元で作るときは、このスクリプトを引数なしで実行する。
#
# 要るもの：rustup・cargo、cargo-zigbuild（cargo install --locked cargo-zigbuild）、
#           zig（pip install ziglang など。cargo-zigbuild が見つける）
#
# 使い方（リポジトリの根で）：
#   scripts/build-dist.sh           作る
#   scripts/build-dist.sh --check   libexec/ が今のソースから作ったものかを確かめる（作り直し忘れの検出）
#   scripts/build-dist.sh --target <ターゲット>   1 つのターゲットだけを作る（Actions の matrix が使う）
#   scripts/build-dist.sh --info    libexec/BUILD-INFO だけを書く（Actions が 6 つをそろえた後に使う）
set -eu
cd "$(dirname "$0")/.."

targets="x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm x86_64-apple-darwin aarch64-apple-darwin"
info=libexec/BUILD-INFO

# 実行ファイルに入るソース（src/・Cargo.toml・Cargo.lock）の、コミット済みの内容の指紋
source_id() {
  git ls-tree HEAD src Cargo.toml Cargo.lock | git hash-object --stdin
}

if [ "${1:-}" = "--check" ]; then
  want="source: $(source_id)"
  if ! grep -qxF "$want" "$info" 2>/dev/null; then
    echo "libexec/ が今のソースから作ったものではありません。scripts/build-dist.sh で作り直してください。" >&2
    exit 1
  fi
  echo "libexec/ は今のソースから作ったものです。"
  exit 0
fi

write_info() {
  version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
  {
    echo "version: $version"
    echo "commit: $(git rev-parse HEAD)"
    echo "source: $(source_id)"
  } > "$info"
}

if [ -n "$(git status --porcelain -- src Cargo.toml Cargo.lock)" ]; then
  echo "src/・Cargo.toml・Cargo.lock にコミットしていない変更があります。コミットしてから作ってください。" >&2
  exit 1
fi

if [ "${1:-}" = "--info" ]; then
  write_info
  cat "$info"
  exit 0
fi

if [ "${1:-}" = "--target" ]; then
  if [ -z "${2:-}" ] || ! printf '%s\n' $targets | grep -qxF "$2"; then
    echo "ターゲットは次のどれかです：$targets" >&2
    exit 1
  fi
  targets="$2"
fi

for t in $targets; do
  rustup target add "$t" >/dev/null
done

# zig のキャッシュは、既定の置き場所（koya の中）や、WSL から見た Windows のドライブ（/mnt/c・/d など）の上だと、
# 2 回目以降に結果を置けず AccessDenied で失敗することがある（ホームが Windows のドライブの上にある環境もある）。
# 既定は一時フォルダー（/tmp）の中にする。SDH_ZIG_CACHE で変えられる
zig_cache="${SDH_ZIG_CACHE:-${TMPDIR:-/tmp}/sdh-build-zig-$(id -u)}"
mkdir -p "$zig_cache"
export ZIG_GLOBAL_CACHE_DIR="$zig_cache" ZIG_LOCAL_CACHE_DIR="$zig_cache"
# Windows の ARM 版（gnullvm）は、例外処理の部品（libunwind）を明示してリンクしないと、_Unwind_Resume などが見つからず失敗する
export CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-C link-arg=-lunwind"

mkdir -p libexec
for t in $targets; do
  echo "== $t"
  cargo zigbuild --release --locked --target "$t"
  case "$t" in
    *windows*) cp "target/$t/release/sdh.exe" "libexec/sdh-$t.exe" ;;
    *) cp "target/$t/release/sdh" "libexec/sdh-$t" ;;
  esac
done
chmod +x libexec/sdh-*

# 1 つだけ作ったときは、BUILD-INFO を書かない（6 つがそろっていないため）
if [ "${1:-}" = "--target" ]; then
  exit 0
fi

write_info

echo
cat "$info"
ls -l libexec/
echo
echo "できました。libexec/ をコミットしてください（実行の権限ごと入ります）。"
