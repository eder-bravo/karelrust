"""Audit known snapshot divergences separately from strict compatibility."""
import argparse
import csv
import json
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"


def outcome(xml):
    return ET.fromstring(xml).find("./programas/programa").attrib["resultadoEjecucion"]


def signature(path):
    case = json.loads(path.read_text())
    if case["error"] != "ReKarel/Rust mismatch" or path.stem != str(case["seed"]):
        raise ValueError(f"Unexpected failure in {path}")
    row = case["row"]
    report = row["report"]
    return [
        str(case["seed"]), str(case["ic"]), str(report["counters"]["language_instructions"]),
        str(len(ET.fromstring(case["expected"]).findall(".//snapshot"))),
        str(len(report["captures"])), outcome(case["expected"]), outcome(row["actual"]),
    ]


def check(since):
    with (ROOT / "docs/diferencias-capturas.csv").open(newline="") as stream:
        rows = list(csv.reader(stream))[1:]
    reference = {int(row[0]): row for row in rows}
    paths = (TARGET / "differential/snapshots").glob("*.json")
    actual = {int(p.stem): signature(p) for p in paths if p.stat().st_mtime_ns >= since}
    changed = sorted(k for k in actual.keys() | reference.keys() if actual.get(k) != reference.get(k))
    if changed or len(rows) != len(reference):
        raise SystemExit(f"Revisá las diferencias de capturas en las semillas {changed}")
    print(f"Coinciden las {len(actual)} filas históricas de diferencias de capturas.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--since", type=Path, help="reuse results newer than a marker created before the complete run")
    args = parser.parse_args()
    if args.since:
        check(args.since.stat().st_mtime_ns)
    else:
        with tempfile.NamedTemporaryFile(dir=TARGET) as marker:
            result = subprocess.run(
                ["node", "scripts/differential.cjs", "10000", "1", "snapshots"],
                cwd=ROOT, stdout=subprocess.PIPE, text=True, check=False,
            )
            print(result.stdout)
            if result.returncode != 1 or "passed: 9686," not in result.stdout or "failed: 314," not in result.stdout:
                raise SystemExit("La campaña estricta cambió o quedó incompleta.")
            check(Path(marker.name).stat().st_mtime_ns)
