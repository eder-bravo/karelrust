#!/usr/bin/env bash
# Separate writable corpora keep parallel libFuzzer workers independent.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/audit
out=$(mktemp -d "$PWD/target/audit/campaign.XXXXXX")
echo "$out"
cargo build --locked --release -p karel-core --example differential
if [[ -d target/fuzz-tools/rustup ]]; then
  export PATH="$PWD/target/fuzz-tools/bin:$PATH" RUSTUP_HOME="$PWD/target/fuzz-tools/rustup"
fi
host=$(rustc +nightly -vV | awk '/^host:/ {print $2}')
for target in vm json source xml; do
  cargo +nightly fuzz build "$target"
done
pids=()
for i in 0 1 2 3; do
  node scripts/differential.cjs 25000 $((12501+25000*i)) standard >"$out/diff$i.log" 2>&1 &
  pids+=("$!")
done
for target in vm json source xml; do
  mkdir -p "fuzz/corpus/$target"
  workers=1
  if [[ "$target" == vm ]]; then workers=5; fi
  for ((i=0;i<workers;i++)); do
    dir="$out/corpus/$target$i"
    mkdir -p "$dir"
    "fuzz/target/$host/release/$target" "$dir" "fuzz/seeds/$target" "fuzz/corpus/$target" \
      -artifact_prefix="$out/" -seed=$((91375+i)) -runs=$((2500000/workers)) \
      -max_len=4096 -timeout=10 -rss_limit_mb=2048 >"$out/fuzz-$target$i.log" 2>&1 &
    pids+=("$!")
  done
done
failed=0
for pid in "${pids[@]}"; do
  wait "$pid" || failed=1
done
if (( failed )); then echo "Check logs in $out" >&2; exit 1; fi
grep -h '^Done ' "$out"/fuzz-*.log
grep -h 'passed:\|failed:' "$out"/diff*.log
