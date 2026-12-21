#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
dest=${1:-mac}
out="$PWD/target/preview"
src="$out/swift"
case "$dest" in
    ios) sdk=iphonesimulator; triple=arm64-apple-ios17.0-simulator; lib=target/aarch64-apple-ios-sim/debug; bundle="$out/ios/Karel.app"; folder="$bundle"; exe="$folder" ;;
    mac) sdk=macosx; triple=arm64-apple-macos14.0; lib=target/debug; bundle="$out/mac/Karel.app"; folder="$bundle/Contents"; exe="$folder/MacOS" ;;
    *) echo "Use mac or ios"; exit 1 ;;
esac
mkdir -p "$exe" "$src"
cargo build --locked -p karel-ffi --features bindgen-cli
target/debug/uniffi-bindgen generate --library target/debug/libkarel_ffi.dylib --language swift --no-format --out-dir "$src"
if [[ "$dest" = ios ]]; then cargo build --locked -p karel-ffi --target aarch64-apple-ios-sim; fi
if [[ "$dest" = mac ]]; then
    scripts/brand-assets.sh "$folder/Resources" mac "$out/mac"
    icon='<key>CFBundleIconFile</key><string>Karel.icns</string>'
else
    scripts/brand-assets.sh "$folder" ios
    icon='<key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array><string>AppIcon60x60</string></array></dict></dict>'
fi
cat > "$folder/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
$icon
<key>CFBundleIdentifier</key><string>com.ederbravo.karel.preview</string>
<key>CFBundleName</key><string>Karel</string>
<key>CFBundleExecutable</key><string>Karel</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>0.1</string>
<key>UILaunchScreen</key><dict/>
<key>UIDeviceFamily</key><array><integer>1</integer></array>
<key>UIApplicationSceneManifest</key><dict><key>UIApplicationSupportsMultipleScenes</key><false/></dict>
</dict></plist>
PLIST
sources=(apps/apple/Karel.swift)
if [[ "$dest" = mac ]]; then
    sources+=(apps/apple/Practice.swift apps/apple/Journey.swift)
else
    sources+=(apps/apple/FirstChallenge.swift apps/apple/ChallengeProgram.swift apps/apple/ChallengeEditor.swift)
fi
SDKROOT="$(xcrun --sdk "$sdk" --show-sdk-path)" swiftc -parse-as-library -D DEBUG -target "$triple" -sdk "$(xcrun --sdk "$sdk" --show-sdk-path)" -Xcc -fmodule-map-file="$src/karel_ffiFFI.modulemap" "$src/karel_ffi.swift" "${sources[@]}" "$lib/libkarel_ffi.a" -o "$exe/Karel"
codesign -fs - "$bundle"
echo "$bundle"
