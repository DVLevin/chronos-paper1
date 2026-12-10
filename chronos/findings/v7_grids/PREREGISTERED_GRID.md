# Pre-registered sweep grids — v7 post-F-15 follow-ups *(declared 2026-07-28, before any run)*

F-16 §4 states the discipline this file exists to satisfy: *a parameter is substrate, but a parameter
iterated until the population reads 500 and the predator guild reads 9% is behaviour design wearing a
config file.* The guard is to **declare the grid before running it and report the whole grid**,
including the settings that produce extinction or monoculture.

So: the grids below are fixed at declaration time. Whatever they return is the result. No cell is
added, dropped, or re-tuned after seeing an outcome; if a grid returns nothing usable, that is the
finding.

**Common:** binary rebuilt from source 2026-07-28 (rustc 1.96.0); anchors `212a0af86024aef6` /
`27cc692fac95d2d0` verified bit-identical with the v7 instruments on. Base config
`rules/exp_v6_patch_percept.toml` unless stated.

**Horizon:** 300k ticks, not 100k. F-15's whole lesson is that 100k cannot see this. (The Dx-6 grid
runs to 1M because its outcome measure *is* the extinction tick, which falls at 166k–262k.)

---

## Grid A — Dx-6: mutational meltdown as a competing explanation *(run first)*

F-16 §6 names this as the thing that would falsify F-16's own diagnosis. Chronos is asexual and spends
long stretches at 20–100 cells; declining genotype quality would produce the **same** demographic
signature (r<0 at low N) that F-16 attributed to a predator-driven Allee floor. The two are not
distinguishable from the data F-16 had.

- **Lever:** `mutation_scale` ∈ {1.0 *(control, = the published config)*, 0.5, 0.25}
- **Seeds:** {123, 7} — the earliest and latest dier (166.2k and 262.4k), so a shift is visible at both ends
- **Ticks:** 1,000,000
- **Cells:** 6 (2 of which, the `1.0` control, are already in hand as `v7_verify/`)

**Declared prediction.** If mutational meltdown contributes, halving the expressed mutation rate
**substantially delays extinction** (F-16 §6's own wording). I am pre-committing to a threshold so the
read is not retrofitted: *substantial* = extinction tick later by **≥50%** at `mutation_scale=0.5`, in
**both** seeds. Less than that, or one seed only, reads as "not the dominant mechanism."

**Confound to report either way.** `mutation_rate` is a heritable gene; `mutation_scale` scales its
*expression*, so selection can partly compensate by evolving the gene up. Every run reports realized
mean `mutation_rate` at 20k / 100k / and at the last live sample, so the achieved dose is visible
rather than assumed.

**What a null means.** A null does **not** rescue F-16's predator story — that rests on n=1 survivor
and stays a hypothesis. It only removes one competing explanation.

---

## Grid B — F-16 Fix 1: wide gardens, hard corridors

F-16 Fix 1: the 1M survivor's distinguishing feature is carrying capacity, not barrier geometry. The
pilot varied pitch at fixed gap and found pitch alone trades K against branching (`patch_period=120`
gave mean pop 1,787 but no split, valley 1.41). The untested region is **wide gardens with
narrow-but-hard corridors**, which needs the 2-D grid.

- **Levers:** `patch_period` ∈ {60 *(published)*, 90, 120} × `patch_gap` ∈ {4, 6 *(published)*, 9}
- **Held fixed:** `patch_dead_food = 0.2`, `patch_edge = 3`, `patch_warmup = 20000`, `size_perception_k = 1.0`
- **Seeds:** {7, 42}
- **Ticks:** 300,000
- **Cells:** 18

**Declared success criterion** (F-16 §5, unchanged): mean pop > 500 **and** CV < 0.5 **and** never
below 100 cells **and** a dual-counter split ≥ 2 that survives the F-15 viability floors.

**Reported regardless:** every cell, including extinctions and monocultures.

---

## Grid C — F-16 Fix 2: the price of predation

The 9%-vs-21–27% predator-load contrast is the sharpest signal in F-16, and also its weakest evidence
(n=1). Fix 2 changes the *energetics of attacking* — substrate — and reports whatever guild emerges.

**Two disciplines carried over explicitly.** (i) Substrate Law: set a price, report the guild. Do not
iterate `attack_cost` until the predator fraction reads 9%; that is designing the outcome. (ii) §5.2's
lesson, learned three times: **do not stack a soft cost on the hard lever** — so this runs as a 2-D
sweep *against* `size_perception_k`, not as an add-on at k=1.

- **Levers:** `attack_cost` ∈ {0.015 *(published)*, 0.030, 0.060} × `size_perception_k` ∈ {0, 1}
- **Seeds:** {7, 42}
- **Ticks:** 300,000
- **Cells:** 12

**Declared prediction.** A higher price of predation raises viability (smaller predator guild → lower
Allee floor) and, per §5.1, **cannot by itself create branching** — a frequency-blind cost is
frequency-blind. So the expected pattern is: viability improves along `attack_cost`, branching remains
governed by `size_perception_k`. If a predation price *both* rescues the population *and* strengthens
the split, that is a surprise to investigate, not a confirmation.

---

## Outcome measures (identical across grids)

Computed from the per-500-tick CSV by `analyze_grid.py`, all pre-declared:

| measure | definition |
|---|---|
| `extinct_tick` | first sample with pop = 0 (blank if alive at horizon) |
| `mean_pop`, `cv_pop` | over the post-warmup window (tick ≥ 20,000), live samples only |
| `min_pop` | minimum post-warmup population |
| `frac_below_100` | fraction of post-warmup samples under 100 cells (Allee exposure) |
| `pred_frac` | mean predators/pop over post-warmup samples with pop > 200 |
| `size_modes`, `gmm_size_k` | time-averaged over post-warmup samples (the published counters) |
| `size_std` | time-averaged trait spread — the F-15 spread floor is read against this |
| `split_floored` | the counters **after** the viability floors: `size_std ≥ 0.02` and `pop ≥ 100` |

**Floor justification (not chosen to make results pass).** `size_std ≥ 0.02`: the published healthy
phase peaks at 0.172 and the collapse ends at 0.0016, two orders apart; 0.02 sits ~8× below the healthy
value and ~12× above the collapsed one, i.e. in the empty gap between the two regimes rather than at
either edge. `pop ≥ 100`: the smallest sample for which a 1-D 3-component BIC fit has ≥ ~33
observations per component. Both are stated in the paper as *stipulated, then sensitivity-checked*, not
as tuned constants — Grid B/C results are reported at floors {0.01, 0.02, 0.04} so the verdict's
dependence on the choice is visible.

---

## Grid D — does the K–branching trade-off predict survival? *(declared 2026-07-28, after Grid A, before running)*

**Why this grid exists.** Not from the external review. It comes from a pattern in the published 8-seed
battery that we had recorded without interpreting: the four seeds that split on both counters are the four
**smallest** populations at 100k (68, 120, 185, 497) and the three seeds that do not split cleanly are the
three **largest** (875, 1274, 1852). The rank separation is complete. F-15 then showed all four splitters go
extinct. If the K-versus-branching trade-off is real, that is not a coincidence — it predicts that the
non-splitting, high-population seeds should be the ones that *survive*.

This is a genuine out-of-sample prediction: the outcome is already determined by seeds we have not run to
1M, and the direction was fixed before running.

- **Config:** `rules/exp_v6_patch_percept.toml`, unmodified (the published reporting config)
- **Seeds:** {5, 3, 11} — the borderline and the two ambiguous seeds, i.e. every survivor the battery did
  *not* count as a clean split. (Seed 77 is excluded: it dies before 100k in every battery, a founder
  fragility unrelated to this question.)
- **Ticks:** 1,000,000

**Declared prediction.** Under the trade-off reading, these three should survive markedly longer than the
four splitters (166k–262k), and at least one should be alive at 1M. Specifically, pre-committed: **median
extinction time for {5, 3, 11} exceeds 262,400** (the longest-lived splitter).

**What each outcome means.**
- *Prediction holds* → branching and persistence are genuinely in tension in this substrate, on evidence
  independent of the four-config control. It strengthens F-15's conclusion and makes the trade-off the
  paper's central substrate claim rather than an observation about one config.
- *All three die on the same schedule* → the trade-off reading is wrong, or at least not the whole story;
  the barrier kills every world regardless of carrying capacity, and the rank correlation in the battery is
  a coincidence of seed variation. That would matter, because it is the reading §5.6 currently leans on.
- *Mixed* → report as mixed. Three seeds cannot resolve much on their own; this is a directional check, not
  a powered test, and it will be reported as such.
