"""Check the audit tables against per-round measurements and exact source versions."""
import csv
import hashlib
import math
from pathlib import Path
import statistics
import subprocess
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
            if label in ("final", "transferencias"):
                raise SystemExit(f"Regresión por revisar en {name}")
            print("Señal histórica", label, name)
    print(label, rounds * len(samples), "pares verificados")


def manifest(name):
    entries = {}
    for line in (root / "docs" / (name + ".sha256")).read_text().splitlines():
        expected, path = line.split("  ", 1)
        require(path not in entries, path)
        entries[path] = expected
    return entries


def main():
    original = manifest("auditoria")
    current = manifest("transferencias")
    require(original.keys() <= current.keys(), "Faltan archivos de referencia")
    for path, expected in current.items():
        require(hashlib.sha256((root / path).read_bytes()).hexdigest() == expected,
                f"El archivo cambió desde la revisión. Revisá {path}")
    revision = "1a54b2a5a93227a23d64341754695aea95045413"
    historical = {}
    available = subprocess.run(["git", "cat-file", "-e", revision], cwd=root,
                               stderr=subprocess.DEVNULL).returncode == 0
    if not available:
        print("Sin el commit original, solo se verifican las fuentes actuales y las tablas.")
    for path, expected in original.items():
        if current[path] == expected:
            continue
        require(not path.startswith("docs/"), f"Cambió la tabla histórica {path}")
        if available:
            data = subprocess.check_output(["git", "show", f"{revision}:{path}"], cwd=root)
            require(hashlib.sha256(data).hexdigest() == expected, path)
            historical[path] = data.decode()
    rules = rows("reglas-auditoria")
    for rule in rules:
        path = rule["file"]
        text = (root / path).read_text()
        signature = f'fn {rule["test"]}('
        require(signature in text, rule["test"])
        if available:
            lines = historical.get(path, text).splitlines()
            require(lines[int(rule["line"]) - 1].strip().startswith(signature), rule["test"])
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
    for label in ("auditoria", "transferencias"):
        *sources, total = rows("cobertura-" + label)
        for field in ("lines_hit", "lines", "branches_hit", "branches"):
            require(sum(int(r[field]) for r in sources) == int(total[field]), field)
        for group, threshold in (("lines", .95), ("branches", .90)):
            require(int(total[group + "_hit"]) / int(total[group]) >= threshold, group)
    judge = rows("mutaciones-juez")
    require(len({m["mutation"] for m in judge}) == len(judge) == 30, "Mutaciones del juez")
    require(Counter(m["result"] for m in judge) == {"caught": 25, "unviable": 5},
            "Revisá los resultados del juez")
    archive = rows("archivo-transferencias")
    require(len(archive) == 14 and {(int(r["round"]), r["version"]) for r in archive}
            == {(i, v) for i in range(1, 8) for v in ("base", "candidate")}, "Archivo OMI")
    require(all(int(v) > 0 for r in archive for k, v in r.items() if k != "version"),
            "Tiempos inválidos del archivo OMI")
    bridge = rows("puente-transferencias")
    require(len(bridge) == 18 and {(int(r["round"]), r["mode"]) for r in bridge}
            == {(i, m) for i in range(1, 10) for m in ("json", "incremental")}, "Puente")
    require(all(int(r["steps"]) == 825 and int(r["ns"]) > 0 for r in bridge), "Pasos del puente")
    benchmark("transferencias", 50)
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
