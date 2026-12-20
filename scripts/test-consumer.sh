#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out="$PWD/target/audit/consumer"
mkdir -p "$out/src"
cp scripts/consumer/main.rs "$out/src/"
cat >"$out/Cargo.toml" <<'TOML'
[package]
name="engine-consumer"
version="0.0.0"
edition="2024"
[workspace]
[dependencies]
karel-core={path="../../../crates/karel-core"}
serde_json="1"
TOML
cp Cargo.lock "$out/Cargo.lock"
for arch in aarch64 x86_64; do
  target="$arch-apple-darwin"
  cargo build --offline --manifest-path "$out/Cargo.toml" --release --target "$target"
  "$out/target/$target/release/engine-consumer" >"$out/$arch.jsonl"
  test "$(wc -l <"$out/$arch.jsonl")" -eq 4096
done
cmp "$out/aarch64.jsonl" "$out/x86_64.jsonl"
echo "4096 informes idénticos en ARM64 y x86_64."
