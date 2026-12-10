# Reproducing *"A Reason to Be Rare"*

One command per claim. Every number in §5 of [the paper](chronos.pdf) is produced by something
on this page. Where a claim's artifact is committed you can also check it without running anything.

**Read this first, because two of the paper's own findings are traps for a reproducer:**

- **Horizon.** §5.1–§5.3 and §5.5 verdicts are called at **100k ticks**; §5.4's ablations at **40k**;
  §5.6 at **1M**. Reading a verdict at the wrong horizon gives a different and wrong answer — that is
  §4.6's argument, and it caught us inside our own verification pass.
- **Statistic.** The end-of-run `size hist` line is a **snapshot**. §4.1 argues snapshots lie and §4.2
  time-averages every counter over the ~400 post-warmup samples. Tables in §5.2 and §5.6 are
  time-averages read from the CSV, not from the terminal's last block. Post-warmup means `tick ≥ 20000`.

## 0. Build and verify the anchors

```bash
cd chronos
cargo build --release
cargo test --release          # 29 tests
```

Nothing below is trustworthy unless these two hashes match. Every instrument in this paper is pure
observation, and this is the check that enforces it.

```bash
./target/release/chronos --seed 123 --ticks 20000 --rules rules/world.toml                --check
#   -> 212a0af86024aef6
./target/release/chronos --seed 123 --ticks 20000 --rules rules/exp_v6_patch_percept.toml --check
#   -> 27cc692fac95d2d0
```

These two hashes hold on the reference platform, macOS on Apple silicon, and were verified from fresh source
builds on rustc 1.96.0 and 1.98.1. On other platforms the hashes differ; see *Known limits* at the end. §5.6's extinctions were additionally reproduced
tick-for-tick across a toolchain change; see `chronos/findings/v7_verify/`.

## 1. The configurations

Every experimental config is a **one-key delta** from the reporting config
`rules/exp_v6_patch_percept.toml`. To see exactly what an arm changes:

```bash
keys() { grep -E '^[a-z_]+ *=' "$1" | sed 's/ *#.*//' | sort; }
diff <(keys rules/exp_v6_patch_percept.toml) <(keys rules/exp_v6_ablate_photoglut_x10.toml)
```

| config | the one key | used by |
|---|---|---|
| `exp_v6_patch_percept.toml` | — (the reporting config, k = 1) | §5.2–§5.6 |
| `exp_v6_ablate_k0.toml` | `size_perception_k` → 0.0 | §5.2 dose-response |
| `exp_v6_ablate_k2.toml` | `size_perception_k` → 2.0 | §5.2 dose-response |
| `exp_v6_ablate_maxage_x10.toml` | `max_age` → 30000 | §5.4 |
| `exp_v6_ablate_photoglut_x10.toml` | `photo_gain` → 2.2 | §5.4 |
| `exp_v6_ablate_brain_0012.toml` | `brain_cost` → 0.0012 | §5.5 |
| `exp_v6_ablate_brain_0014.toml` | `brain_cost` → 0.0014 | §5.5 |

The reporting config sets the §4.2 viability floors (`mode_spread_floor = 0.02`,
`mode_pop_floor = 100`), so running it reproduces the paper's verdicts rather than the unfloored ones.
The floors are pure reporting; both anchors are bit-identical with them on.

## 2. §5.2 — the dose-response and the eight-seed battery

The dose-response must fail on **both** sides. Time-average the counters; do not read the snapshot.

```bash
for cfg in exp_v6_ablate_k0 exp_v6_patch_percept exp_v6_ablate_k2; do
  ./target/release/chronos --seed 7 --ticks 100000 --every 500 \
      --rules rules/$cfg.toml --csv /tmp/${cfg}_s7_100k.csv
done
```

Then average `size_modes` and `gmm_size_k` over `tick >= 20000`. Expected, and matching
`chronos/findings/v7_ablation_regen/RESULTS.md`:

| arm | valley (avg) | GMM-K (avg) | verdict (valley ≥ 2 **and** GMM ≥ 2) |
|---|---|---|---|
| k = 0 | 1.85 | 2.82 | no split |
| k = 1 | 2.36 | 2.82 | **split** (pop 185, σ 0.147 — the §5.2 table row) |
| k = 2 | 1.26 | 2.70 | no split |

The eight-seed battery is the same command over seeds `123 7 42 99 5 3 11 77`.

## 3. §5.3 — the invasion assay and its negative control

The keystone. A pure-CLI experiment that leaves the anchor untouched.

```bash
./target/release/chronos --seed 7 --ticks 100000 --rules rules/exp_v6_patch_percept.toml \
    --invasion size --rebound 20000 --invasion-csv /tmp/invasion_size.csv
```

Read: the rare morph grows when rare and **returns to coexistence**; the intermediate goes extinct
when rare (the fitness valley); the monoculture control fixates. Coexistence-return rather than mere
rebound is the criterion — mere rebound is what produced the false positive of §4.4.

## 4. §5.4 — the ablations *(40k, seed 7)*

```bash
for cfg in exp_v6_patch_percept exp_v6_ablate_maxage_x10 exp_v6_ablate_photoglut_x10; do
  ./target/release/chronos --seed 7 --ticks 40000 --every 200 \
      --rules rules/$cfg.toml --csv /tmp/${cfg}_s7_40k.csv
done
```

| run | pop | death age | size range | modes | GMM-K | σ | verdict |
|---|---|---|---|---|---|---|---|
| baseline | 364 | 5 | 0.74..1.35 | 3 | 3 | 0.1907 | BODY SPLIT |
| `max_age` ×10 | 528 | 4 | 1.52..1.92 | 2 | 3 | 0.1045 | BODY SPLIT |
| `photo_gain` ×10 | 2,016 | 9 | 1.48..1.68 | 1 | 2 | 0.0405 | **NO SPLIT** |

The glut is the D-060 regression case: valley 1 against GMM-BIC 2 in 2,016 cells. Under a
single-counter rule it would print `BODY SPLIT` for the ablation whose result is that the split
erodes. The verdict requires the counters to agree, so it correctly reads no split.

## 5. §5.5 — the brain-cost ablation *(both horizons matter)*

```bash
for cfg in exp_v6_patch_percept exp_v6_ablate_brain_0012 exp_v6_ablate_brain_0014; do
  for t in 40000 100000; do
    ./target/release/chronos --seed 7 --ticks $t --every 500 --rules rules/$cfg.toml
  done
done
```

| `brain_cost` | pop @40k | brain range @40k | pop @100k |
|---|---|---|---|
| 0.0010 | 364 | 76..107 | 185 |
| 0.0012 | 150 | 108..117 | **extinct** |
| 0.0014 | **extinct** | — | extinct |

Run both horizons. `0.0012` survives 40k and does not survive 100k, and an earlier version of this
table recorded it as a survivor for that reason.

## 6. §5.6 — the bounded transient *(1M)*

The four reported seeds, ~10 minutes of wall clock total:

```bash
for s in 123 7 42 99; do
  ./target/release/chronos --seed $s --ticks 1000000 --every 500 \
      --rules rules/exp_v6_patch_percept.toml --csv findings/v7_verify/seed_${s}.csv
done
```

Expected extinction ticks: **166,200 / 262,400 / 215,600 / 168,400** for seeds 123 / 7 / 42 / 99.

The four-configuration control (`findings/v7_extinction_control/`, configs committed alongside) and
the three pre-registered grids (`findings/v7_grids/`) reproduce with:

```bash
./findings/v7_grids/run_grid.sh
python3 findings/v7_grids/analyze_grid.py            # scores exactly what PREREGISTERED_GRID.md declares
python3 findings/v7_grids/check_floor_confound.py    # F-20: why modes* must not be correlated with population
```

The wider grid that tested whether the capacity–branching trade-off generalizes is in `findings/v7_gridE/`
(configs in `findings/v7_gridE/configs/`, pre-registration in `findings/v7_grids/PREREGISTERED_GRID_E.md`,
per-run and per-geometry summaries in `gridE_run_summary.csv` and `gridE_geometry_summary.csv`).

`PREREGISTERED_GRID.md` fixes the grids, success criteria and predictions **before** execution;
`RESULTS.md` reports the whole grid, extinctions and monocultures included.

## 7. What is committed and what regenerates

See [`../chronos/findings/v7_MANIFEST.md`](../chronos/findings/v7_MANIFEST.md). The rule: committed if
the paper cites it, manifested with a regeneration command if superseded or out of scope. The configs
are the evidence; the CSVs are a convenience.

## Known limits of this reproduction

- **Determinism is per platform.** The anchors and every expected number on this page are for macOS on Apple
  silicon. The controller's `tanh`, the metabolic `powf` and the seasonal `sin` call the platform's floating-point
  maths library, so other platforms diverge bit-wise. On Linux x86-64 (rustc 1.97.0), `--check` passes and the 29
  tests pass, but the anchors read `a975d2d12b47996a` and `79e63f34d6ab9c86`; §5.6's seed 99 still goes extinct,
  by tick 206,000 instead of 168,400. Other seeds and claims have not yet been checked on a second platform.
- §5.3's invasion morph proxy is a static-median threshold (§6, "Instrument residuals").
- The superseded `v7_durability_1M/` directory is not included; its regeneration command is in the manifest.
