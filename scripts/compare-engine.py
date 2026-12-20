"""Compare two or three directories containing release builds of wall_cost and perf_language."""
import argparse
import csv
import math
from pathlib import Path
import random
import statistics
import subprocess
import sys


def measurements(directory, bench):
    if bench == "perf_classroom":
        lines = subprocess.check_output([directory / bench], text=True, stderr=subprocess.PIPE)
        samples = {}
        for case, _, execution, total in csv.reader(lines.splitlines()):
            samples.setdefault(f"classroom_{case}", []).append(int(execution))
            samples.setdefault(f"classroom_{case}_total", []).append(int(total))
        return {key: statistics.median(times) for key, times in samples.items()}
    lines = subprocess.check_output([directory / bench], text=True).splitlines()
    if bench == "perf_language":
        return {row["case"]: int(row["median_ns"]) for row in csv.DictReader(lines)}
    rows = [dict(item.split("=") for item in line.split()) for line in lines]
    return {
        f"navigation_{row['side']}_{row['walls']}": int(row["vm_ns"])
        for row in rows
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--classroom", action="store_true", help="also measure perf_classroom")
    parser.add_argument("--reference", type=Path, help="additional baseline directory")
    parser.add_argument("--rounds", type=int, default=11)
    parser.add_argument("--seed", type=int, default=271828)
    parser.add_argument("--pairs", type=Path, help="write raw paired samples and report Holm-adjusted p-values")
    args = parser.parse_args()
    if args.reference and args.pairs:
        parser.error("--pairs requires exactly two builds")
    if args.rounds < 1:
        parser.error("rounds must be positive")
    rng = random.Random(args.seed)
    directories = [args.before, args.after]
    if args.reference is not None:
        directories.insert(0, args.reference)
    samples = [{} for _ in directories]
    benches = ["perf_language", "wall_cost"]
    if args.classroom:
        benches.append("perf_classroom")
    for _ in range(args.rounds):
        for i in rng.sample(range(len(directories)), len(directories)):
            for bench in benches:
                for case, ns in measurements(directories[i], bench).items():
                    samples[i].setdefault(case, []).append(ns)
    before, after = samples[-2:]
    if not before or any(row.keys() != after.keys() for row in samples):
        raise ValueError("different or empty benchmark sets")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    extra = []
    adjusted = {}
    if args.pairs:
        extra = ["non_ties", "sign_p", "holm_p"]
        tests = {}
        with args.pairs.open("w", newline="") as out:
            pairs = csv.writer(out, lineterminator="\n")
            pairs.writerow(["case", "round", "before_ns", "after_ns"])
            for name in sorted(before):
                values = list(zip(before[name], after[name]))
                pairs.writerows((name, i, x, y) for i, (x, y) in enumerate(values, 1))
                n = sum(x != y for x, y in values)
                wins = sum(x > y for x, y in values)
                tail = sum(math.comb(n, k) for k in range(min(wins, n - wins) + 1))
                tests[name] = (n, min(1, 2 * tail / (2 ** n)))
        bound = 0
        for rank, name in enumerate(sorted(tests, key=lambda k: tests[k][1])):
            n, p = tests[name]
            bound = min(1, max(bound, p * (len(tests) - rank)))
            adjusted[name] = [n, p, bound]
    if args.reference is None:
        writer.writerow(["case", "before_ns", "after_ns", "change_pct", "faster_rounds", "rounds", *extra])
    else:
        writer.writerow(["case", "reference_ns", "before_ns", "after_ns", "vs_reference_pct",
                         "vs_before_pct", "faster_than_reference", "faster_than_before", "rounds"])
    for name in sorted(before):
        rows = [sample[name] for sample in samples]
        if any(len(row) != args.rounds for row in rows):
            raise ValueError(f"incomplete benchmark: {name}")
        medians = [statistics.median(row) for row in rows]
        changes = [round(100 * (medians[-1] / x - 1), 2) if x else None for x in medians[:-1]]
        wins = [sum(j < i for i, j in zip(row, rows[-1])) for row in rows[:-1]]
        writer.writerow([name, *medians, *changes, *wins, args.rounds, *adjusted.get(name, [])])


if __name__ == "__main__":
    main()
