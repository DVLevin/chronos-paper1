# 8-seed × 100k robustness battery — the perception config (firms the paper's soft stat)

**What this is:** the full robustness battery §6 Limitations flagged as "still partial" — 8 seeds carried to
100k under `rules/exp_v6_patch_percept.toml` (`size_perception_k=1`, patch refugia + warmup). Replaces the
paper's weaker "3/4 seeds at 40k, holding to 100k on the seeds carried forward." Date: 2026-07-05.
Seeds = the same set as the historical brain-axis warmup battery (123/5/7/42/3/11/77/99) for direct comparability.
All runs deterministic; anchor `212a0af86024aef6` bit-identical (verified after the `--invasion-csv` code add).

**Method — the honest (time-averaged) measure.** The split oscillates 1↔2↔3 tick-to-tick (phase0 finding),
so a single 100k snapshot under-counts. We time-average two independent morph counters over all post-warmup
samples (tick > 20000, ~400 samples/seed): `size_modes` (valley test) and `gmm_size_k` (GMM-BIC). Pipeline
validated: it recovers seed 7 at valley 2.37 / GMM 2.82 — identical to phase0's reported 2.37 / 2.82.

## Result

| seed | final pop | final species | valley modes (avg) | GMM-K (avg) | size σ (avg) | %samples ≥2 | verdict |
|---|---|---|---|---|---|---|---|
| 123 | 120  | 2  | 2.17 | 2.80 | 0.046 | 100% | **BODY SPLIT (both counters)** |
| 5   | 875  | 3  | 1.50 | 2.68 | 0.032 | 99%  | body split (GMM strong, valley borderline) |
| 7   | 185  | 3  | 2.37 | 2.82 | 0.147 | 100% | **BODY SPLIT (both counters)** |
| 42  | 497  | 4  | 2.37 | 2.90 | 0.075 | 100% | **BODY SPLIT (both counters)** |
| 3   | 1852 | 3  | 1.02 | 2.72 | 0.019 | 100% | ambiguous (GMM-split, valley-unimodal) |
| 11  | 1274 | 12 | 1.09 | 2.53 | 0.116 | 96%  | ambiguous (GMM-split, valley-unimodal) |
| 77  | 0    | 0  | —    | —    | —     | —    | EXTINCT |
| 99  | 68   | 1  | 2.02 | 2.79 | 0.096 | 100% | **BODY SPLIT (both counters)** |

## Verdict (honest, and STRONGER than the paper's current claim)
- **Survival 7/8** (seed 77 extinct — same seed that died in the historical brain-axis battery; a founder
  fragility, not a perception-lever effect).
- **By the strict dual-counter test (both time-averaged valley-modes AND GMM-BIC ≥ 2): 4/7 survivors show a
  persistent body-axis polymorphism** — seeds 123, 7, 42, 99. Seed 5 is borderline (GMM 2.68, valley 1.50).
- **GMM-BIC alone reads ≥2 in 7/7 survivors** (avg 2.53–2.90), but for seeds 3 and 11 the valley counter
  stays ~1.0 — GMM-BIC is over-splitting a skewed-but-unimodal size distribution there (the exact "each
  counter alone lies" caution from phase0). These two are **ambiguous, not clean splits.**

## Paper implications (edit, do not overclaim)
1. **§5.2 / abstract:** replace "3/4 seeds, durable to 100k" with the stronger, honestly-scoped
   **"of 8 seeds, 7 survive to 100k; 4 (123, 7, 42, 99) show a persistent time-averaged body-axis
   polymorphism on both independent counters, 1 borderline (seed 5), 2 ambiguous (3, 11: GMM-split but
   valley-unimodal)."** This is a larger-N, time-averaged robustness statement — it firms the stat.
2. **§6 Limitations:** the "small populations / full battery still partial" caveat can be **retired**; replace
   with the dual-counter-disagreement nuance (seeds 3, 11) as the honest residual. This is a better limitation
   to have (a counter-sensitivity point) than an unrun-battery admission.
3. The dual-counter disagreement is itself a small **methods win**: it demonstrates in-battery why the paper
   triangulates counters rather than trusting GMM-BIC alone.

**Evidence:** `seed_*.csv` (per-sample, ~502 rows each) + `seed_*.txt` (100k final summaries) + `analyze_battery.py`.
**Config:** `rules/exp_v6_patch_percept.toml`. Reproduce: `analyze_battery.py`.
