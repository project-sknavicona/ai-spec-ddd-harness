#!/usr/bin/env bash
# 配布する実行ファイル（libexec/sdh-<ターゲット>）を、1 台の Linux（WSL を含む）で 6 つのターゲット向けに作る。
#
# 作ったものは GitHub リリース v<バージョン> に置き、プラグインの bin/sdh が初めて動くときに取得する。
# libexec/ はコミットしない。通常は GitHub Actions（.github/workflows/build-dist.yml）が main で作る。
#
# 使い方：
#   scripts/build-dist.sh                         6 つすべてと、BUILD-INFO・SHA256SUMS を作る
#   scripts/build-dist.sh --target <ターゲット>   1 つだけ作る（BUILD-INFO は作らない）
#   scripts/build-dist.sh --info                  BUILD-INFO と SHA256SUMS だけを作る（6 つを集めた後に使う）
#   scripts/build-dist.sh --check                 libexec/ が今のソースから作ったものかを確認する
#
# 必要なもの：rustup・cargo、cargo-zigbuild、zig（pip install ziglang でよい）
set -eu
cd "$(dirname "$0")/.."

targets="x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm x86_64-apple-darwin aarch64-apple-darwin"
info=libexec/BUILD-INFO
sums=libexec/SHA256SUMS

fail() {
  echo "$*" >&2
  exit 1
}

# 実行ファイルの元になるソースの、コミット済みの内容を表す値。build-dist.yml の plan も同じ求め方をする
source_id() {
  git ls-tree HEAD src Cargo.toml Cargo.lock | git hash-object --stdin
}

require_committed_source() {
  if [ -n "$(git status --porcelain -- src Cargo.toml Cargo.lock)" ]; then
    fail "src/・Cargo.toml・Cargo.lock にコミットしていない変更があります。コミットしてから作ってください。"
  fi
}

check_libexec() {
  if ! grep -qxF "source: $(source_id)" "$info" 2>/dev/null; then
    fail "libexec/ が今のソースから作ったものではありません。scripts/build-dist.sh で再ビルドしてください。"
  fi
  echo "libexec/ は今のソースから作ったものです。"
}

# どのソースから作ったか（BUILD-INFO）と、bin/sdh が取得したファイルを確認するハッシュ値（SHA256SUMS）を書く
write_info() {
  {
    echo "version: $(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
    echo "commit: $(git rev-parse HEAD)"
    echo "source: $(source_id)"
  } > "$info"
  (cd libexec && sha256sum sdh-*) > "$sums"
}

# 引数のターゲット向けの実行ファイルを、libexec/ に作る
build() {
  local t exe
  for t in "$@"; do
    rustup target add "$t" >/dev/null
  done
  # zig のキャッシュが Windows のドライブの上（/mnt/c など）にあると、2 回目以降に AccessDenied で失敗することがある。
  # そのため一時フォルダーに置く。場所は SDH_ZIG_CACHE で変えられる
  local cache="${SDH_ZIG_CACHE:-${TMPDIR:-/tmp}/sdh-build-zig-$(id -u)}"
  mkdir -p "$cache" libexec
  export ZIG_GLOBAL_CACHE_DIR="$cache" ZIG_LOCAL_CACHE_DIR="$cache"
  # Windows の ARM64 は、libunwind を指定してリンクしないと _Unwind_Resume などが見つからずに失敗する
  export CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-C link-arg=-lunwind"
  for t in "$@"; do
    echo "== $t"
    cargo zigbuild --release --locked --target "$t"
    case "$t" in
      *windows*) exe=.exe ;;
      *) exe= ;;
    esac
    cp "target/$t/release/sdh$exe" "libexec/sdh-$t$exe"
  done
  chmod +x libexec/sdh-*
}

case "${1:-}" in
  --check)
    check_libexec
    ;;
  --info)
    require_committed_source
    write_info
    cat "$info" "$sums"
    ;;
  --target)
    require_committed_source
    # shellcheck disable=SC2086 # 空白で分けて 1 行に 1 つ書く
    if [ -z "${2:-}" ] || ! printf '%s\n' $targets | grep -qxF -- "$2"; then
      fail "ターゲットは次のどれかです：$targets"
    fi
    build "$2"
    ;;
  *)
    require_committed_source
    # shellcheck disable=SC2086 # 空白で分けて渡す
    build $targets
    write_info
    echo
    cat "$info"
    ls -l libexec/
    echo
    echo "できました。libexec/ はコミットしません。Actions が使えずにリリースを手で作るときは、次を実行します。"
    echo "  gh release create v\$(sed -n 's/^version: //p' $info) libexec/sdh-* $sums $info --target \$(git rev-parse HEAD)"
    ;;
esac
