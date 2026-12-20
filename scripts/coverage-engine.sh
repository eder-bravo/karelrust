#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -d target/fuzz-tools/rustup/toolchains ]]; then
  export RUSTUP_HOME="$PWD/target/fuzz-tools/rustup"
fi
bin="$(rustc +nightly --print sysroot)/lib/rustlib/$(rustc +nightly -vV | awk '/^host:/ {print $2}')/bin"
out="$PWD/target/coverage-engine"
mkdir -p "$out"
raw=$(mktemp -d "$out/run.XXXXXX")
trap 'rm -rf "$raw"' EXIT
export CARGO_TARGET_DIR="$out/build" LLVM_PROFILE_FILE="$raw/%m-%p.profraw"
export RUSTFLAGS="-Cinstrument-coverage -Zcoverage-options=branch"
cargo +nightly test --locked --workspace --lib --tests --message-format=json >"$out/messages"
python3 - "$out/messages" <<'PY' >"$out/objects"
import json, sys
for line in open(sys.argv[1]):
    if not line.startswith("{"): continue
    a=json.loads(line)
    if a.get("executable") and a["profile"]["test"]:
        print(a["executable"])
PY
args=()
while IFS= read -r f; do args+=(-object "$f"); done <"$out/objects"
"$bin/llvm-profdata" merge -sparse "$raw" -o "$out/tests.profdata"
common=("${args[@]}" -instr-profile="$out/tests.profdata" -ignore-filename-regex='(/\.cargo/|/rustc/|/target/|/tests/|/examples/)')
"$bin/llvm-cov" report "${common[@]}" -sources "$PWD"/crates/karel-core/src/*.rs "$PWD"/crates/karel-core/src/language/*.rs | tee "$out/report"
"$bin/llvm-cov" export "${common[@]}" -sources "$PWD"/crates/karel-core/src/*.rs "$PWD"/crates/karel-core/src/language/*.rs >"$out/results.json"
"$bin/llvm-cov" show "${common[@]}" -show-branches=count -sources "$PWD"/crates/karel-core/src/*.rs "$PWD"/crates/karel-core/src/language/*.rs >"$out/lines"
"$bin/llvm-cov" export "${common[@]}" -format=lcov -sources "$PWD"/crates/karel-core/src/*.rs "$PWD"/crates/karel-core/src/language/*.rs >"$out/tests.lcov"
python3 scripts/production-coverage.py "$out/tests.lcov" | tee "$out/production.csv"
