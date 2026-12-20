#!/usr/bin/env bash
# Compile the same core integration tests as modules in one test binary.
# This avoids relinking six test executables for every mutation.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$PWD/target/audit/tools/bin:$PATH"
out="$PWD/target/audit/${CAMPAIGN:-full}"
mkdir -p "$out"
scratch=$(mktemp -d "$out/work.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
tar -cf - Cargo.toml Cargo.lock rust-toolchain.toml crates fixtures fuzz/seeds | tar -C "$scratch" -xf -
cd "$scratch"
lib=crates/karel-core/src/lib.rs
echo '#[cfg(test)] extern crate self as karel_core;' >>"$lib"
for test in crates/karel-core/tests/*.rs; do
  file=$(basename "$test")
  echo "#[cfg(test)] #[path=\"../tests/$file\"] mod audit_${file%.rs};" >>"$lib"
done
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_NET_OFFLINE=true
export RUST_TEST_THREADS=2 CARGO_INCREMENTAL=1
# Forward fail-fast only to libtest. No unstable flags for the compiler.
if [[ "${FAST_TESTS:-0}" == 1 ]]; then
  cat >"$scratch/runner" <<'RUN'
#!/usr/bin/env bash
if [[ "${SKIP_XML_VOLUME:-0}" == 1 ]]; then
  set -- "$@" --skip nodes_limit_matches_roxmltree_exact_boundary
fi
exec env RUSTC_BOOTSTRAP=1 "$@" -Z unstable-options --fail-fast
RUN
  chmod +x "$scratch/runner"
  key=$(rustc -vV | awk '/^host:/ {print toupper($2)}' | tr '-' '_')
  export "CARGO_TARGET_${key}_RUNNER=$scratch/runner"
  export RUST_TEST_THREADS=1
fi
cargo mutants -p karel-core --cargo-arg=--lib --cargo-arg=--locked \
  -j "${MUTATION_JOBS:-4}" --timeout 30 --output "$out" --no-shuffle "$@"
