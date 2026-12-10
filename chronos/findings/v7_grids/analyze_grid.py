#!/usr/bin/env python3
"""Score the pre-registered v7 grids exactly as PREREGISTERED_GRID.md declares them.

Every measure here was fixed before the runs executed. The point of a separate script is that the
scoring cannot drift toward the answer: run it, print the whole grid, including the cells that die.

Usage:  python3 findings/v7_grids/analyze_grid.py [A|B|C|D]     (default: all)
"""
import csv, glob, math, os, re, sys

WARM = 20_000
ROOT = os.path.dirname(os.path.abspath(__file__))
RUNS = os.path.join(ROOT, "runs")

# Declared success criterion (F-16 §5), unchanged from the pre-registration.
SUCCESS = dict(mean_pop=500, cv_max=0.5, min_pop=100)
FLOORS = (0.02, 100)          # adopted spread / population floors
FLOOR_SENSITIVITY = (0.01, 0.02, 0.04)


def load(path):
    with open(path) as fh:
        return list(csv.DictReader(fh))


def score(rows):
    """All measures from PREREGISTERED_GRID.md §'Outcome measures'."""
    T = [(int(r["tick"]), int(r["pop"])) for r in rows]
    extinct = next((t for t, p in T if p == 0), None)
    post = [r for r in rows
            if int(r["tick"]) >= WARM and (extinct is None or int(r["tick"]) <= extinct)
            and int(r["pop"]) > 0]
    if not post:
        return dict(extinct=extinct, mean_pop=0, cv=0, min_pop=0, below100=1.0,
                    pred=float("nan"), modes=0, gmm=0, sd=0, slope=0, split=False, n=0)
    pops = [int(r["pop"]) for r in post]
    mean = sum(pops) / len(pops)
    cv = (sum((p - mean) ** 2 for p in pops) / len(pops)) ** 0.5 / mean if mean else 0
    # OLS trend — the assumption-free density-dependence read (F-16). Binned per-capita growth is
    # biased in a fluctuating series; the trend is not.
    ts = [int(r["tick"]) for r in post]
    mt, mp = sum(ts) / len(ts), mean
    den = sum((t - mt) ** 2 for t in ts)
    slope = (sum((t - mt) * (p - mp) for t, p in zip(ts, pops)) / den * 1000) if den else 0
    heavy = [r for r in post if int(r["pop"]) > 200]
    pred = (sum(int(r["predators"]) / int(r["pop"]) for r in heavy) / len(heavy)
            if heavy else float("nan"))

    def floored(sf, pf):
        ok = [r for r in post
              if float(r["size_std"]) >= sf and int(r["pop"]) >= pf]
        if not ok:
            return 0.0, 0.0
        # vetoed samples contribute zero, so the average is over ALL post-warmup samples
        vm = sum(float(r["size_modes"]) for r in ok) / len(post)
        gm = sum(float(r["gmm_size_k"]) for r in ok) / len(post)
        return vm, gm

    vm, gm = floored(*FLOORS)
    return dict(extinct=extinct, mean_pop=mean, cv=cv, min_pop=min(pops),
                below100=sum(1 for p in pops if p < 100) / len(pops), pred=pred,
                modes=vm, gmm=gm,
                sd=sum(float(r["size_std"]) for r in post) / len(post),
                slope=slope, split=(vm >= 2 and gm >= 2), n=len(post),
                sens={sf: floored(sf, FLOORS[1]) for sf in FLOOR_SENSITIVITY})


def passes(s):
    """The pre-declared success criterion: viable AND a floored dual-counter split."""
    return (s["extinct"] is None and s["mean_pop"] > SUCCESS["mean_pop"]
            and s["cv"] < SUCCESS["cv_max"] and s["min_pop"] >= SUCCESS["min_pop"]
            and s["split"])


def main():
    want = (sys.argv[1].upper() if len(sys.argv) > 1 else None)
    files = sorted(glob.glob(os.path.join(RUNS, "*.csv")))
    groups = {}
    for f in files:
        g = os.path.basename(f)[0]
        groups.setdefault(g, []).append(f)

    for g in sorted(groups):
        if want and g != want:
            continue
        print(f"\n{'='*104}\nGRID {g}   ({len(groups[g])} runs)\n{'='*104}")
        print(f"{'run':26s} {'extinct':>9} {'meanPop':>8} {'CV':>5} {'minPop':>7} "
              f"{'<100':>6} {'pred%':>6} {'slope/1k':>9} {'modes*':>7} {'GMM*':>6} {'PASS':>5}")
        for f in sorted(groups[g]):
            s = score(load(f))
            name = os.path.basename(f)[:-4]
            ext = str(s["extinct"]) if s["extinct"] else "ALIVE"
            pred = "—" if math.isnan(s["pred"]) else f"{s['pred']*100:5.1f}"
            print(f"{name:26s} {ext:>9} {s['mean_pop']:8.0f} {s['cv']:5.2f} {s['min_pop']:7.0f} "
                  f"{s['below100']*100:5.0f}% {pred:>6} {s['slope']:+9.2f} "
                  f"{s['modes']:7.2f} {s['gmm']:6.2f} {'YES' if passes(s) else '·':>5}")
        winners = [os.path.basename(f)[:-4] for f in sorted(groups[g]) if passes(score(load(f)))]
        print(f"\n  Cells meeting the declared criterion "
              f"(alive, mean>500, CV<0.5, min>=100, floored split>=2): "
              f"{winners if winners else 'NONE'}")


if __name__ == "__main__":
    main()
