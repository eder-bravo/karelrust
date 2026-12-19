#!/usr/bin/env bash
# Keep each mutable corpus separate from the checked-in regression seeds.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -x "$PWD/target/fuzz-tools/bin/cargo-fuzz" && -d "$PWD/target/fuzz-tools/rustup/toolchains" ]]; then
  export PATH="$PWD/target/fuzz-tools/bin:$PATH"
  export RUSTUP_HOME="$PWD/target/fuzz-tools/rustup"
fi
runs=${1:-25000}
seed=${2:-271828}
[[ $runs =~ ^[1-9][0-9]*$ && $seed =~ ^[1-9][0-9]*$ ]] || exit 2
for name in vm source xml json; do
  mkdir -p "fuzz/corpus/$name"
  cp fuzz/seeds/"$name"/* "fuzz/corpus/$name/"
  cargo +nightly fuzz run "$name" -- -seed="$seed" -runs="$runs" -max_len=4096 -timeout=10 -rss_limit_mb=2048
done
