"""Check the audit tables against per-round measurements and exact source versions."""
import csv
import hashlib
import math
from pathlib import Path
import statistics
from collections import Counter, defaultdict

root = Path(__file__).resolve().parents[1]


def rows(name):
    with (root / "docs" / (name + ".csv")).open(newline="") as stream:
        return list(csv.DictReader(stream))


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def benchmark(label, rounds):
    samples = defaultdict(list)
    for row in rows("pares-" + label):
        name = row["case"]
        require(int(row["round"]) == len(samples[name]) + 1, name)
        samples[name].append((float(row["before_ns"]), float(row["after_ns"])))
    table = rows("rendimiento-" + label)
    require(len(samples) == len(table) == len({r["case"] for r in table}) == 35, label)
    tests = []
    for row in table:
        name = row["case"]
        pairs = samples[name]
        require(len(pairs) == int(row["rounds"]) == rounds, name)
        a, b = map(statistics.median, zip(*pairs))
        require((a, b) == (float(row["before_ns"]), float(row["after_ns"])), name)
        require(round(100 * (b / a - 1), 2) == float(row["change_pct"]), name)
        wins = sum(x > y for x, y in pairs)
        losses = sum(x < y for x, y in pairs)
        n = wins + losses
        require(wins == int(row["faster_rounds"]) and n == int(row["non_ties"]), name)
        tail = sum(math.comb(n, k) for k in range(min(wins, losses) + 1))
        p = min(1.0, 2 * tail / 2**n)
        require(math.isclose(p, float(row["sign_p"])), name)
        tests.append((p, name, row, b / a))
    adjusted = 0
    for i, (p, name, row, ratio) in enumerate(sorted(tests)):
        adjusted = max(adjusted, min(1.0, (len(table) - i) * p))
        require(math.isclose(adjusted, float(row["holm_p"])), name)
        if ratio > 1.03 and adjusted < 0.05:
            if label == "final":
                raise SystemExit(f"Regresión por revisar en {name}")
            print("Señal histórica", label, name)
    print(label, rounds * len(samples), "pares verificados")


def main():
    for line in (root / "docs/auditoria.sha256").read_text().splitlines():
        expected, name = line.split("  ", 1)
        require(hashlib.sha256((root / name).read_bytes()).hexdigest() == expected,
                f"El archivo cambió desde la auditoría. Revisá {name}")
    rules = rows("reglas-auditoria")
    for rule in rules:
        lines = (root / rule["file"]).read_text().splitlines()
        signature = lines[int(rule["line"]) - 1].strip()
        require(signature.startswith(f'fn {rule["test"]}('), rule["test"])
    print(len(rules), "referencias de pruebas localizadas")
    mutations = rows("mutaciones-auditoria")
    ids = {(r["file"], r["line"], r["column"], r["mutation"]) for r in mutations}
    counts = Counter(r["result"] for r in mutations)
    require(len(ids) == len(mutations), "Mutaciones duplicadas")
    require(set(counts) <= {"caught", "missed", "unviable", "timeout"}, "Estado desconocido")
    require(all(r["review"] for r in mutations if r["result"] in {"missed", "timeout"}),
            "Falta revisión de una mutación")
    score = counts["caught"] / (len(ids) - counts["unviable"])
    print(counts, f"{score:.2%}")
    require(score >= .90, "Detección inferior al 90 %")
    *sources, total = rows("cobertura-auditoria")
    for field in ("lines_hit", "lines", "branches_hit", "branches"):
        require(sum(int(r[field]) for r in sources) == int(total[field]), field)
    for group, threshold in (("lines", .95), ("branches", .90)):
        require(int(total[group + "_hit"]) / int(total[group]) >= threshold, group)
    benchmark("auditoria", 25)
    benchmark("confirmacion", 50)
    benchmark("intermedio", 25)
    benchmark("final", 50)
    iphone_runs = defaultdict(list)
    for row in rows("memoria-iphone-auditoria"):
        iphone_runs[int(row["run_cycles"])].append(row)
    require(set(iphone_runs) == {500_000, 2_500_000}, "Faltan corridas del iPhone")
    for cycles, samples in sorted(iphone_runs.items()):
        require([int(row["cycles"]) for row in samples] == list(range(0, cycles + 1, 10_000)),
                f"Cadencia incompleta para {cycles} ciclos")
        times = [int(row["elapsed_ms"]) for row in samples]
        require(times[0] >= 0 and all(b > a for a, b in zip(times, times[1:])),
                f"Tiempos inválidos para {cycles} ciclos")
        require(all(int(row[key]) > 0 for row in samples for key in ("resident_bytes", "footprint_bytes")),
                f"Lectura de memoria inválida para {cycles} ciclos")
    print(sum(map(len, iphone_runs.values())), "muestras de memoria de iPhone verificadas")


if __name__ == "__main__":
    main()
