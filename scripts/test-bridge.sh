#!/usr/bin/env bash
# macOS host test. Uses the Kotlin compiler and JNA in the Android Gradle distribution.
set -euo pipefail
cd "$(dirname "$0")/.."
dir="$PWD/target/bridge"
src="$dir/swift"
cargo build --locked -p karel-ffi --features bindgen-cli
for lang in swift kotlin; do
  target/debug/uniffi-bindgen generate --library target/debug/libkarel_ffi.dylib \
    --language "$lang" --no-format --out-dir "$dir/$lang"
done
swiftc -parse-as-library -Xcc -fmodule-map-file="$src/karel_ffiFFI.modulemap" \
  "$src/karel_ffi.swift" scripts/bridge/Smoke.swift target/debug/libkarel_ffi.a -o "$dir/swift-check"
"$dir/swift-check" >"$dir/swift.json"
export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17}"
export PATH="$JAVA_HOME/bin:$PATH"
cached=("${GRADLE_USER_HOME:-$HOME/.gradle}"/wrapper/dists/gradle-9.2.0-bin/*/gradle-9.2.0/lib)
libs="${GRADLE_LIB:-${cached[0]}}"
cp="$libs/kotlin-stdlib-2.2.20.jar:$libs/plugins/jna-5.17.0.jar"
java -cp "$libs/*" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect \
  -jvm-target 17 -classpath "$cp" -d "$dir/smoke.jar" \
  "$dir/kotlin/uniffi/karel_ffi/karel_ffi.kt" scripts/bridge/Smoke.kt
java -Djna.library.path="$PWD/target/debug" -cp "$dir/smoke.jar:$cp" SmokeKt >"$dir/kotlin.json"
test -s "$dir/swift.json"
diff -u "$dir/swift.json" "$dir/kotlin.json"
echo "Swift y Kotlin completaron 1000 ciclos cada uno y coincidieron en el informe de muestra."
