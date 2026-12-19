#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17}"
export PATH="$JAVA_HOME/bin:$PATH"
sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
tools="$sdk/build-tools/36.1.0"
android="$sdk/platforms/android-36/android.jar"
ndk="${ANDROID_NDK_HOME:-$sdk/ndk/29.0.14206865}"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android26-clang"
# Use the Kotlin compiler shipped with the local Gradle distribution.
libs=("$HOME"/.gradle/wrapper/dists/gradle-9.2.0-bin/*/gradle-9.2.0/lib)
compiler="${KOTLIN_COMPILER_LIB:-${libs[0]}}"
stdlib="$compiler/kotlin-stdlib-2.2.20.jar"
out="$PWD/target/preview"
mkdir -p "$out/kotlin" "$out/apk/lib/arm64-v8a"
cargo build --locked -p karel-ffi --features bindgen-cli
target/debug/uniffi-bindgen generate --library target/debug/libkarel_ffi.dylib --language kotlin --no-format --out-dir "$out/kotlin"
cargo build --locked -p karel-ffi --target aarch64-linux-android
cp target/aarch64-linux-android/debug/libkarel_ffi.so "$out/apk/lib/arm64-v8a"
if [[ ! -f "$out/jna.aar" ]]; then
    curl -fsSL https://repo.maven.apache.org/maven2/net/java/dev/jna/jna/5.17.0/jna-5.17.0.aar -o "$out/jna.aar"
fi
echo "4dbeffffa665d97ad5aa7eee297531d3c841a86716ab7f774fd6956422b3cf38  $out/jna.aar" | shasum -a 256 -c -
unzip -p "$out/jna.aar" classes.jar > "$out/jna.jar"
unzip -p "$out/jna.aar" jni/arm64-v8a/libjnidispatch.so > "$out/apk/lib/arm64-v8a/libjnidispatch.so"
java -cp "$compiler/*" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler -no-stdlib -no-reflect -jvm-target 17 \
    -classpath "$stdlib:$android:$out/jna.jar" -d "$out/karel.jar" \
    "$out/kotlin/uniffi/karel_ffi/karel_ffi.kt" apps/android/KarelActivity.kt
"$tools/d8" --min-api 26 --lib "$android" --output "$out/apk" "$out/karel.jar" "$stdlib" "$out/jna.jar"
scripts/brand-assets.sh "$out/android-assets" android "$out/android-res"
"$tools/aapt2" compile --dir "$out/android-res" -o "$out/icons.zip"
"$tools/aapt2" link -A "$out/android-assets" "$out/icons.zip" --manifest apps/android/AndroidManifest.xml -I "$android" -o "$out/base.apk"
(cd "$out/apk" && zip -q "$out/base.apk" classes*.dex lib/arm64-v8a/*.so)
"$tools/zipalign" -f 4 "$out/base.apk" "$out/aligned.apk"
if [[ ! -f "$out/preview.jks" ]]; then
    keytool -genkeypair -keystore "$out/preview.jks" -alias preview -keyalg RSA -validity 3650 \
        -storepass android -keypass android -dname "CN=Karel local preview"
fi
"$tools/apksigner" sign --ks "$out/preview.jks" --ks-pass pass:android --out "$out/Karel.apk" "$out/aligned.apk"
"$tools/apksigner" verify "$out/Karel.apk"
echo "$out/Karel.apk"
