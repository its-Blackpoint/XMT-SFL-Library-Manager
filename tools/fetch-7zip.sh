#!/usr/bin/env bash
# Lädt die offiziellen 7-Zip-Konsolenprogramme (github.com/ip7z/7zip) als Sidecar nach
# src-tauri/binaries. Wird vor jedem Build gebraucht (Tauri prüft externalBin beim Kompilieren).
# macOS: Apple Silicon + Intel, Linux: x86-64. Windows: tools/fetch-7zip.ps1
set -euo pipefail
VER=26.06
V=${VER/./}
BASE="https://github.com/ip7z/7zip/releases/download/$VER"
DIR="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/binaries"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$DIR"

fetch() { # Archiv  Programm-im-Archiv  Ziel-Triple
  curl -fsSL -o "$TMP/$1" "$BASE/$1"
  rm -rf "$TMP/x" && mkdir -p "$TMP/x"
  tar -xf "$TMP/$1" -C "$TMP/x"
  install -m 755 "$TMP/x/$2" "$DIR/7zz-$3"
  cp "$TMP/x/License.txt" "$DIR/7-Zip-License.txt"
  echo "7-Zip $VER → binaries/7zz-$3"
}

case "$(uname -s)" in
  Darwin)
    fetch "7z$V-mac.tar.xz" 7zz aarch64-apple-darwin
    fetch "7z$V-mac-x64.tar.xz" 7zz x86_64-apple-darwin
    ;;
  Linux)
    # 7zzs = statisch gelinkt, läuft unabhängig von der glibc-Version
    fetch "7z$V-linux-x64.tar.xz" 7zzs x86_64-unknown-linux-gnu
    ;;
  *)
    echo "Unter Windows bitte tools/fetch-7zip.ps1 verwenden" >&2
    exit 1
    ;;
esac
