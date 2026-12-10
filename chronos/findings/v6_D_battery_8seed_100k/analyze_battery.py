#!/usr/bin/env python3
"""Time-averaged body-split robustness across the 8-seed x 100k perception-config battery.
The honest measure per phase0: the split oscillates 1<->2<->3, so a single 100k snapshot
under-counts. We time-average size_modes (valley) and gmm_size_k (GMM-BIC) over post-warmup
samples (tick > patch_warmup=20000) and classify each seed's body-axis outcome."""
import csv, glob, os, statistics as st

WARMUP = 20000
COL = {"tick":0,"pop":1,"species":10,"size_std":27,"size_modes":37,"gmm_size_k":38}
SEEDS = [123, 5, 7, 42, 3, 11, 77, 99]
here = os.path.dirname(os.path.abspath(__file__))

def load(seed):
    p = os.path.join(here, f"seed_{seed}.csv")
    if not os.path.exists(p): return None
    rows = []
    with open(p) as f:
        r = csv.reader(f); next(r)
        for row in r:
            if len(row) < 39: continue
            rows.append(row)
    return rows

print(f"{'seed':>5} {'finalpop':>8} {'finalsp':>7} {'avg_modes':>9} {'avg_gmm':>8} {'avg_szstd':>9} {'%samples≥2':>10}  verdict")
print("-"*80)
split_seeds, extinct, unimodal = [], [], []
for s in SEEDS:
    rows = load(s)
    if not rows:
        print(f"{s:>5}  (no csv — still running or missing)"); continue
    post = [r for r in rows if int(r[COL['tick']]) > WARMUP]
    finalpop = int(rows[-1][COL['pop']]); finalsp = int(rows[-1][COL['species']])
    if finalpop == 0:
        print(f"{s:>5} {finalpop:>8} {finalsp:>7} {'-':>9} {'-':>8} {'-':>9} {'-':>10}  EXTINCT"); extinct.append(s); continue
    modes = [float(r[COL['size_modes']]) for r in post]
    gmm   = [float(r[COL['gmm_size_k']]) for r in post]
    szstd = [float(r[COL['size_std']]) for r in post]
    avg_modes, avg_gmm, avg_std = st.mean(modes), st.mean(gmm), st.mean(szstd)
    frac_ge2 = sum(1 for m,g in zip(modes,gmm) if m>=2 or g>=2)/len(post)
    # body split = persistent >=2-morph structure on the honest time-averaged measure
    is_split = avg_gmm >= 1.5 or avg_modes >= 1.5
    verdict = "BODY SPLIT" if is_split else "unimodal"
    if is_split: split_seeds.append(s)
    else: unimodal.append(s)
    print(f"{s:>5} {finalpop:>8} {finalsp:>7} {avg_modes:>9.2f} {avg_gmm:>8.2f} {avg_std:>9.4f} {frac_ge2*100:>9.0f}%  {verdict}")

n_surv = 8 - len(extinct)
print("-"*80)
print(f"survival: {n_surv}/8 (extinct: {extinct or 'none'})")
print(f"body split (time-averaged): {len(split_seeds)}/{n_surv} survivors  -> seeds {split_seeds}")
print(f"unimodal survivors: {unimodal}")
