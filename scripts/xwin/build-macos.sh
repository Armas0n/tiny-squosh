#!/bin/sh
set -eu

cd "$(dirname "$0")/../.."
TINYSQUOSH_LLVM_BIN="$(brew --prefix llvm)/bin"
lld_bin="$(brew --prefix lld)/bin"
export TINYSQUOSH_LLVM_BIN
export PATH="$PWD/scripts/xwin:$TINYSQUOSH_LLVM_BIN:$lld_bin:$PATH"
export XWIN_CACHE_DIR="${XWIN_CACHE_DIR:-$PWD/.local/xwin}"
export CI=true
exec bun run tauri build --ci --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
