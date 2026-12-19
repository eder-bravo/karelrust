"""Validate both the original solutions and the native translations against ReKarel-TestSuite."""
import pathlib
import subprocess
import sys
import tempfile
from collections import Counter

root = pathlib.Path(__file__).resolve().parents[1]
suite = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else root / "target/engine/reference"
runner = root / "target/release/karel-cli"
errors = Counter()
passed = Counter()
samples = {}


def check(source, test, label):
    result = subprocess.run(
        [runner, "run", source, test, "--expected", test.with_suffix(".out")],
        capture_output=True, text=True, timeout=20,
    )
    if result.returncode:
        name = (test.parent.parent.name, label)
        errors[name] += 1
        samples.setdefault(name, (test.name, result.stderr[:240]))
    else:
        passed[label] += 1


with tempfile.TemporaryDirectory() as scratch:
    for group, files in (("problems", ("solution.kp", "solution.kj")), ("rte", ("code.kcode",))):
        folders = sorted((suite / group).glob("*/cases"))
        if not folders:
            raise RuntimeError(f"Missing {group} in {suite}")
        for folder in folders:
            tests = sorted(folder.glob("*.in"))
            if not tests:
                raise RuntimeError(f"No cases in {folder}")
            for filename in files:
                src = folder.parent / filename
                for case in tests:
                    check(src, case, filename)
                if group == "problems":
                    target = "java" if filename == "solution.kp" else "pascal"
                    translated = pathlib.Path(scratch) / ("translated." + target)
                    translated.write_bytes(subprocess.check_output([runner, "format", src, target]))
                    for case in tests:
                        check(translated, case, "translated " + target)
for name, count in errors.items():
    print(name, count, *samples[name])
print("Passed", dict(passed), "Total", sum(passed.values()), "Failed", sum(errors.values()))
sys.exit(int(bool(errors)))
