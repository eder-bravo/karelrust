#!/bin/bash
# Run from an Apple Silicon Mac or Linux. Cargo produces a standalone optimized
# harness using its own dependency paths, including alternate target roots.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/engine
mkdir -p "$out"
cargo build --locked --release -p karel-core --example perf_language --example perf_classroom
target/release/examples/perf_classroom > "$out/classroom.csv"
target/release/examples/perf_language > "$out/perf.csv"
cat "$out/perf.csv"
