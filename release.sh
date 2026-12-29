#!/bin/bash
# Builds the files to publish into dist/. Build paths are rewritten so no user or folder name ends up in the program.
set -euo pipefail
cd "$(dirname "$0")"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
C="$(cygpath -m "${CARGO_HOME:-$HOME/.cargo}")"; R="$(cygpath -m "$(rustc --print sysroot)")"; P="$(cygpath -m "$PWD")"
map() { printf '"--remap-path-prefix=%s=%s","--remap-path-prefix=%s=%s",' "$1" "$2" "${1//\//\\\\}" "$2"; }
F="[$(map "$C" cargo)$(map "$R" rust)$(map "$P" skill-deck)]"
cargo build --release --message-format short --config "target.x86_64-pc-windows-msvc.rustflags=$F"
if grep -aiq "$(basename "$HOME")" target/release/skill-deck.exe; then echo "The program still contains the user name"; exit 1; fi
rm -rf dist; mkdir dist
cp target/release/skill-deck.exe dist/SkillDeckSetup.exe
(cd dist && sha256sum -b *.exe > SHA256SUMS.txt && echo "$V" && cat SHA256SUMS.txt)
