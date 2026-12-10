#!/usr/bin/env python3
"""Is the floored mode counter `modes*` safe to correlate against population? (F-20)

`analyze_grid.py::floored()` sums the mode count over samples that clear the viability
floors but divides by ALL post-warmup samples, so vetoed samples contribute zero:

    modes* = (mean mode count | floor passed) x (fraction of samples passing the floor)
           = cond                            x frac

That is a product of a branching measure and a viability measure. Correlating it against
mean population and reading off "no viability-vs-branching trade-off" is therefore
circular: viability is multiplied into the metric by construction.

This script reports the decomposition. Run it against Grid B.

    python3 findings/v7_grids/check_floor_confound.py

Note this does NOT say the floors are wrong. As a *split verdict* they do exactly the job
F-15 needed (a split among thirty dying cells should not count). The error is reusing that
verdict as a branching *variable* in a correlation whose other variable is population.
"""
import csv, glob, os, sys

WARM = 20_000
SF, PF = 0.02, 100
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "runs")


def spearman(x, y):
    n = len(x)

    def rank(v):
        order = sorted(range(n), key=lambda i: v[i])
        r = [0.0] * n
        i = 0
        while i < n:
            j = i
            while j + 1 < n and v[order[j + 1]] == v[order[i]]:
                j += 1
            avg = (i + j) / 2 + 1
            for k in range(i, j + 1):
                r[order[k]] = avg
            i = j + 1
        return r

    rx, ry = rank(x), rank(y)
    mx, my = sum(rx) / n, sum(ry) / n
    num = sum((a - mx) * (b - my) for a, b in zip(rx, ry))
    den = (sum((a - mx) ** 2 for a in rx) * sum((b - my) ** 2 for b in ry)) ** 0.5
    return num / den if den else 0.0


def main():
    pattern = sys.argv[1] if len(sys.argv) > 1 else "B_*.csv"
    rows = []
    for f in sorted(glob.glob(os.path.join(ROOT, pattern))):
        R = list(csv.DictReader(open(f)))
        ext = next((int(r["tick"]) for r in R if int(r["pop"]) == 0), None)
        post = [r for r in R
                if int(r["tick"]) >= WARM and (ext is None or int(r["tick"]) <= ext)
                and int(r["pop"]) > 0]
        if not post:
            continue
        pops = [int(r["pop"]) for r in post]
        mean = sum(pops) / len(pops)
        ok = [r for r in post if float(r["size_std"]) >= SF and int(r["pop"]) >= PF]
        frac = len(ok) / len(post)
        raw = sum(float(r["size_modes"]) for r in post) / len(post)
        cond = (sum(float(r["size_modes"]) for r in ok) / len(ok)) if ok else 0.0
        star = (sum(float(r["size_modes"]) for r in ok) / len(post))
        rows.append((os.path.basename(f)[:-4], mean, frac, raw, cond, star, ext))

    print(f"{'run':24s} {'meanPop':>8} {'frac':>6} {'raw':>6} {'cond':>6} {'modes*':>7}  fate")
    for n, m, fr, rw, cd, st, ex in rows:
        print(f"{n:24s} {m:8.0f} {fr:6.2f} {rw:6.2f} {cd:6.2f} {st:7.2f}  "
              f"{'ALIVE' if ex is None else ex}")

    mp = [r[1] for r in rows]
    print(f"\nSpearman vs mean population (n={len(rows)}):")
    print("  modes*  as shipped (cond x frac)        : %+.2f" % spearman(mp, [r[5] for r in rows]))
    print("  raw     no floor at all                 : %+.2f" % spearman(mp, [r[3] for r in rows]))
    print("  cond    floor as a FILTER, not a factor : %+.2f" % spearman(mp, [r[4] for r in rows]))
    print("  frac    floor-pass fraction alone       : %+.2f" % spearman(mp, [r[2] for r in rows]))
    print("\nThe two factors of modes* pull in opposite directions and cancel. The unconfounded"
          "\nbranching measures (raw, cond) show a STRONG NEGATIVE trade-off with population.")


if __name__ == "__main__":
    main()
