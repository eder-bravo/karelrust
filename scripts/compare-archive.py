"""Compare two builds against the external OMI 2022/23 archive."""
import argparse
import csv
from pathlib import Path
import subprocess
import sys

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("archive", type=Path)
parser.add_argument("before", type=Path)
parser.add_argument("after", type=Path)
args = parser.parse_args()
pairs = sorted(
    f"{source}\t{case}\n"
    for year in ("2022", "2023")
    for source in (args.archive.resolve() / year).glob("OMIPS*/*/solutions/solution.k[jp]")
    for case in (source.parent.parent / "cases").glob("*.in")
)
if len(pairs) != 741 or len({p.split("\t")[0] for p in pairs}) != 27:
    sys.exit("Expected 27 solutions and 741 maps. Check the archive revision.")
manifest = "".join(pairs).encode()
writer = csv.writer(sys.stdout, lineterminator="\n")
cases = ["put_100k", "pick_100k", "empty_cell", "empty_bag", "wall_100x101"]
writer.writerow(["round", "version", "total_ns", *cases])
expected = None
builds = [("base", args.before), ("candidate", args.after)]
for number in range(1, 8):
    for label, path in builds if number % 2 else reversed(builds):
        run = subprocess.run([path / "perf_archive"], input=manifest, capture_output=True)
        if run.returncode:
            sys.exit(run.stderr.decode(errors="replace")[-1024:])
        reports = run.stdout.splitlines()
        if len(reports) != len(pairs):
            sys.exit("Incomplete archive run")
        if expected is None:
            expected = reports
        for pair, a, b in zip(pairs, expected, reports):
            if a != b:
                sys.exit(f"Different reports for {pair}")
        total, unit = run.stderr.splitlines()[-1].split()
        if unit != b"total_ns":
            sys.exit("Missing archive total")
        batches = subprocess.check_output([path / "perf_batches"], text=True)
        times = dict(csv.reader(batches.splitlines()))
        writer.writerow([number, label, int(total), *(int(times[key]) for key in cases)])
