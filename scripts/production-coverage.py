"""Count LLVM LCOV hits outside the trailing Rust unit test modules."""
import csv
from pathlib import Path
import re
import sys

writer = csv.writer(sys.stdout,lineterminator="\n")
writer.writerow(["source","lines_hit","lines","branches_hit","branches","line_pct","branch_pct"])
totals = [0]*4
root = Path("crates/karel-core/src").resolve()


def report(name, values):
    a,b,c,d = values
    writer.writerow([name,*values,round(a*100/b,2) if b else "",round(c*100/d,2) if d else ""])


for record in Path(sys.argv[1]).read_text().split("end_of_record"):
    source = re.search(r"^SF:(.+)$",record,re.M)
    if not source:
        continue
    path = Path(source.group(1)).resolve()
    relative = path.relative_to(root)
    lines = path.read_text().splitlines()
    # All unit test modules in the core follow the last production item.
    stop = lines.index("#[cfg(test)]")+1 if "#[cfg(test)]" in lines else len(lines)+1
    # LLVM may collapse BRDA counts at identical source locations. Use the
    # authoritative per-file totals. Conservatively charge every missed
    # line/branch to production even if the miss was in a unit test.
    vals = [int(re.search(rf"^{key}:(\d+)$", record, re.M)[1])
            for key in ("LH","LF","BRH","BRF")]
    for line in record.splitlines():
        if not line.startswith(("DA:","BRDA:")):
            continue
        if int(line.split(":",1)[1].split(",",1)[0]) >= stop:
            index = 2 if line.startswith("BRDA:") else 0
            vals[index] -= 1
            vals[index+1] -= 1
    assert all(v >= 0 for v in vals), relative
    report(relative, vals)
    totals = [a+b for a,b in zip(totals,vals)]
report("TOTAL",totals)
a,b,c,d=totals
if not b or not d or a*100 < b*95 or c*100 < d*90:
    sys.exit("Coverage below acceptance threshold")
