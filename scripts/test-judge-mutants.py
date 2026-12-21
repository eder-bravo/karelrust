"""Verify that each deliberately broken rule makes the judge tests fail."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
mutations = [
    ("position", "=> position(at),", "=> None,"),
    ("direction", "=> direction(expected),", "=> None,"),
    ("return position", "violations.extend(position(start.0));", ""),
    ("return heading", "direction(start.1)", "None"),
    ("bag", "let actual = after.karel_bag();", "let actual = expected;"),
    ("pile", "=> beepers(at, count),", "=> None,"),
    ("moves", "Self::Moves => counters.moves", "Self::Moves => counters.turns"),
    ("instructions", "Self::Instructions => counters.language_instructions", "Self::Instructions => 0"),
    ("picks", "Self::Picks => counters.picks", "Self::Picks => counters.puts"),
    ("counter limit", "(actual > max)", "(false)"),
    ("preservation", 'first_changed_beepers(original.expect("preserved input"), after)', 'None'),
]


def check(work, baseline=False):
    env = os.environ.copy()
    env.update(CARGO_PROFILE_TEST_DEBUG="0", CARGO_TARGET_DIR=str(work / "target"))
    result = subprocess.run(
        ["cargo", "test", "--locked", "-p", "karel-core", "--test", "judge"],
        cwd=work, env=env, capture_output=True, text=True,
    )
    expected = "test result: ok." if baseline else "test result: FAILED."
    if (result.returncode == 0) != baseline or expected not in result.stdout:
        raise SystemExit(result.stderr + result.stdout + "Unexpected judge test result")


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        shutil.copy(root / name, work)
    for name in ("crates", "fixtures"):
        shutil.copytree(root / name, work / name)
    check(work, baseline=True)
    source = work / "crates/karel-core/src/language/judge.rs"
    original = source.read_text()
    for label, old, new in mutations:
        if original.count(old) != 1:
            raise SystemExit(f"Review mutation: {label}")
        source.write_text(original.replace(old, new))
        check(work)
        print("Detected", label, flush=True)
