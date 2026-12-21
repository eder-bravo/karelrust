#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
src="$PWD/target/measure-bridge"
mkdir -p "$src"
cargo build --locked -p karel-ffi --features bindgen-cli
cargo build --locked --release -p karel-ffi
target/debug/uniffi-bindgen generate --library target/debug/libkarel_ffi.dylib \
    --language swift --no-format --out-dir "$src" >&2
swiftc -O -parse-as-library -D JOURNEY_TEST -target arm64-apple-macos14.0 \
    -Xcc -fmodule-map-file="$src/karel_ffiFFI.modulemap" "$src/karel_ffi.swift" \
    apps/apple/{Karel,ChallengeProgram}.swift scripts/bridge/Measure.swift \
    target/release/libkarel_ffi.a -o "$src/measure"
"$src/measure"
