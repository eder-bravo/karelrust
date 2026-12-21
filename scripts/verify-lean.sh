#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -x "$PWD/target/lean-tools/bin/lean" ]]; then
  export ELAN_HOME="$PWD/target/lean-tools"
  export PATH="$ELAN_HOME/bin:$PATH"
fi
mkdir -p target
out=$(mktemp -d "$PWD/target/proofs.XXXXXX")
trap 'rm -rf "$out"' EXIT
(
  cd verification
  export LEAN_PATH="$out"
  lean -DwarningAsError=true -o "$out/Rotation.olean" Rotation.lean
  lean -DwarningAsError=true -o "$out/Engine.olean" Engine.lean
  lean -DwarningAsError=true -o "$out/Transfers.olean" Transfers.lean
  lean -DwarningAsError=true -o "$out/Compiler.olean" Compiler.lean
  lean -DwarningAsError=true --run Vectors.lean > "$out/lean.txt"
)
cargo run --quiet --locked --release -p karel-core --example formal_vectors > "$out/rust.txt"
diff -u "$out/lean.txt" "$out/rust.txt"
echo "Lean y Rust coinciden en $(wc -l < "$out/rust.txt" | tr -d ' ') casos."
