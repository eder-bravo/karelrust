#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
src="$PWD/target/preview/swift"
swiftc -parse-as-library -D JOURNEY_TEST -target arm64-apple-macos14.0 \
    -sdk "$(xcrun --sdk macosx --show-sdk-path)" -Xcc -fmodule-map-file="$src/karel_ffiFFI.modulemap" \
    "$src/karel_ffi.swift" apps/apple/{Karel,Practice,ChallengeProgram}.swift apps/apple/tests/JourneyTests.swift \
    target/debug/libkarel_ffi.a -o target/preview/test-journey
target/preview/test-journey
