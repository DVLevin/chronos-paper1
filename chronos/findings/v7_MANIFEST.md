# Evidence for the paper — what is included, what regenerates

One rule: **included if the paper cites it; listed with a regeneration command if it is superseded.**
The configurations are the evidence; the CSVs are a convenience. Every run here can be regenerated from
its seed and configuration (see `paper/REPRODUCE.md`).

## Included

| directory | what it supports |
|---|---|
| `v6_D_battery_8seed_100k/` | §5.2: the eight-seed battery at 100k ticks. |
| `v6_D_invasion_pertick/` | §5.3: the rare-morph invasion assay and its monoculture control. |
| `v7_valley_regen/` | §5.3: regenerated runs for the two fitness-valley claims. |
| `v7_ablation_regen/` | §5.2 dose-response, §5.4 ablations and §5.5 brain-cost table, regenerated from the one-key-delta configs in `rules/exp_v6_ablate_*.toml`. |
| `v7_verify/` | §5.6: the four 1M-tick runs (seeds 123, 7, 42, 99), reproduced tick-for-tick from a fresh source build on a newer compiler. |
| `v7_extinction_control/` | §5.6: the four-configuration control (perception off, softer barrier, no barrier) that implicates the patch barrier. |
| `v7_grids/` | §5.6: the pre-registered follow-up grids. `PREREGISTERED_GRID.md` fixed the grids and predictions before any run; `RESULTS.md` reports every cell, extinctions and monocultures included. `PREREGISTERED_GRID_E.md` does the same for the wider grid. |
| `v7_gridE/` | §5.6: the wider pre-registered grid (5 × 4 factorial of `patch_period` × `patch_gap`, seeds 7 and 42, 300k ticks, 40 runs). **A negative result:** the capacity–branching trade-off seen in the first sweep did not replicate across geometries. Included because a pre-registration that ships only the sweeps that confirmed something is selective reporting. Per-run and per-geometry summaries: `gridE_run_summary.csv`, `gridE_geometry_summary.csv`. |

## Not included (superseded, regenerable)

| directory | regenerate with |
|---|---|
| `v7_durability_1M/` | The original 1M-tick finding, made with an older pre-built binary; superseded by `v7_verify/` (same configuration, same seeds, same numbers). `for s in 123 7 42 99; do ./target/release/chronos --seed $s --ticks 1000000 --every 500 --rules rules/exp_v6_patch_percept.toml --csv findings/v7_durability_1M/seed_${s}_1M.csv; done` |

**Reading order for §5.6:** `v7_verify/` → `v7_extinction_control/` → `v7_grids/` → `v7_gridE/`.

**Determinism.** Every run is bit-reproducible on the reference platform (macOS on Apple silicon) from its
seed and configuration, against the anchors `212a0af86024aef6` (`rules/world.toml`) and `27cc692fac95d2d0`
(`rules/exp_v6_patch_percept.toml`). Other platforms produce different world-hashes; see the top-level README.

**Labels inside the evidence files.** The pre-registrations and result notes were written during the work
and are kept unedited, so they refer to entries in the author's lab notebook: F-15 is the 1M-tick extinction
finding (§5.6); F-16 a proposed "predator-driven Allee floor" diagnosis that the grids then tested and
rejected; F-17 the mutation-rate test (§5.6); F-18 the GMM-BIC sample-size artifact (§4.2); F-19 the
barrier-geometry carrying-capacity result (§5.6); F-20 the viability-floor artifact (§5.6, instrument
paragraph); D-059 and D-060 the two missing-artifact gaps and their repair in `v7_ablation_regen/`.
