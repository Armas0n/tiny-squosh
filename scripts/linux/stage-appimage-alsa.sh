#!/bin/sh
set -eu

staged=target/appimage-libs/libasound.so.2
# Tauri runs this hook for every Linux package. Only AppImage requires the file.
if ! libdir=$(pkg-config --variable=libdir alsa); then
  rm -f "$staged"
  echo 'AppImage packaging requires libasound2-dev on Debian/Ubuntu.' >&2
  exit 0
fi

mkdir -p target/appimage-libs
install -m 644 "$libdir/libasound.so.2" "$staged"
