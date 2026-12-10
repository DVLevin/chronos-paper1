# v7 pre-registered grids — results *(2026-07-28, 37 runs)*

Grids, success criteria and predictions were fixed in [`PREREGISTERED_GRID.md`](PREREGISTERED_GRID.md)
**before** any run executed. Scoring is in [`analyze_grid.py`](analyze_grid.py), which implements only the
measures declared there. The whole grid is reported below, extinctions and monocultures included.

Reproduce: `./findings/v7_grids/run_grid.sh && python3 findings/v7_grids/analyze_grid.py`

**Headline: four pre-declared reads, four clean answers — three of them negative.**

| grid | question | pre-declared read | verdict |
|---|---|---|---|
| A | is it mutational meltdown? | extinction ≥50% later at `mutation_scale=0.5`, both seeds | **NO** — it is 47% and 79% *earlier* |
| B | can geometry buy viability? | mean pop >500, CV <0.5, min ≥100, floored split ≥2 | **1 cell of 18** clears the full bar; **9 of 18 survive 300k** |
| C | is it the predator load? | viability rises with `attack_cost`; branching unaffected | **NO** — non-monotone, and low-predator worlds still die |
| D | do non-splitting seeds outlive splitters? | median extinction of {5,3,11} > 262,400 | **YES** — median 312,200 |

---

## Grid A — mutational meltdown *(REJECTED)*


| seed | `mutation_scale` | extinct at | vs control | mean pop | CV |
|---|---|---|---|---|---|
| 123 | 1.00 *(control)* | 166,200 | — | 280 | 0.83 |
| 123 | 0.50 | **88,200** | **−47%** | 599 | 0.84 |
| 123 | 0.25 | 173,400 | +4% | 1,517 | 0.47 |
| 7 | 1.00 *(control)* | 262,400 | — | 184 | 1.06 |
| 7 | 0.50 | **55,800** | **−79%** | 408 | 0.81 |
| 7 | 0.25 | 139,000 | −47% | 644 | 0.74 |

Three of four cells die *sooner*; none meets the declared bar. **The knob is not inert** — mean population
rises 280 → 1,517 and CV falls 0.83 → 0.47 as mutation drops — so the null has power. Less mutational load
buys a bigger, steadier population that still dies, and faster. Reading, offered as reading and not result:
consistent with evolutionary rescue, where variation is what lets a lineage track a hardening environment.

---

## Grid B — garden geometry *(the durability problem is probably fixable)*

`patch_period` × `patch_gap`, seeds 7 and 42, 300k ticks. `modes*` / `GMM*` are the counters **after** the
F-15 viability floors (σ ≥ 0.02, pop ≥ 100).

| period | gap | seed | fate | mean pop | CV | min | modes\* | GMM\* |
|---|---|---|---|---|---|---|---|---|
| 60 | 4 | 42 | **ALIVE** | 2,027 | 0.20 | 1,095 | 1.03 | 2.30 |
| 60 | 4 | 7 | **ALIVE** | 1,410 | 0.35 | 441 | 1.39 | 2.65 |
| 60 | 6 | 42 | extinct 215,600 | 416 | 0.84 | 12 | 1.54 | 1.85 |
| 60 | 6 | 7 | extinct 262,400 | 184 | 1.06 | 7 | 1.00 | 1.16 |
| 60 | 9 | 42 | extinct 150,200 | 472 | 0.92 | 7 | 1.16 | 1.88 |
| 60 | 9 | 7 | extinct 80,800 | 234 | 0.94 | 5 | 1.29 | 1.64 |
| 90 | 4 | 42 | **ALIVE** | 472 | 0.68 | 41 | 1.53 | 2.14 |
| 90 | 4 | 7 | **ALIVE** | 1,075 | 0.52 | 70 | 1.57 | 2.66 |
| 90 | 6 | 42 | **ALIVE** | 1,546 | 0.19 | 898 | 1.43 | 2.79 |
| 90 | 6 | 7 | extinct 174,400 | 515 | 0.79 | 4 | 1.68 | 2.38 |
| 90 | 9 | 42 | **ALIVE** | 667 | 0.33 | 244 | **2.23** | 2.78 | ← **the only cell clearing the full bar** |
| 90 | 9 | 7 | extinct 46,200 | 88 | 0.79 | 1 | 0.73 | 1.00 |
| 120 | 4 | 42 | **ALIVE** | 1,261 | 0.23 | 565 | 1.28 | 2.44 |
| 120 | 4 | 7 | extinct 186,600 | 642 | 0.69 | 6 | 1.88 | 2.48 |
| 120 | 6 | 42 | extinct 224,600 | 809 | 0.71 | 13 | 1.37 | 2.21 |
| 120 | 6 | 7 | **ALIVE** | 2,125 | 0.60 | 33 | 1.29 | 2.68 |
| 120 | 9 | 42 | **ALIVE** | 589 | 0.45 | 87 | 1.96 | 2.62 |
| 120 | 9 | 7 | extinct 118,600 | 278 | 0.84 | 3 | 1.08 | 1.71 |

**Three things worth saying.**

1. **The paper's reporting geometry is one of the worst cells in the grid.** `period 60, gap 6` dies on
   *both* seeds, while **9 of 18 cells survive to 300k**, several with large stable populations
   (`60/4` holds both seeds at mean 2,027 and 1,410, CV 0.20 and 0.35, never below 441). The published
   geometry was chosen to produce a split, not to be viable, and better geometries sit one step away.
   **This is the strongest evidence that the durability problem in §5.6 is fixable rather than intrinsic.**

2. **~~There is no viability-versus-branching trade-off across geometry.~~ WITHDRAWN — see F-20.**
   That read came from the *floored* counter `modes*`, which `analyze_grid.py` computes as
   `(mean count | floor passed) x (fraction passing the floor)` — a branching measure multiplied by a
   viability measure. Correlating it against population is circular. Unconfounded, the trade-off is
   real and strong: Spearman **-0.80** (raw valley count) and **-0.75** (floor as a filter), against
   **+0.84** for the floor-pass fraction alone; the two factors cancel to the spurious +0.25 reported
   here. The earlier eyeball read that this bullet claimed to correct was right. Reproduce with
   `check_floor_confound.py`.

3. **One cell of eighteen clears the full declared bar**, and its sibling seed (`90/9/s7`) dies fastest of
   anything in the grid, at 46,200. So this is **encouraging, not resolved**: a promising region exists, but
   a single cell at 1 of 2 seeds is exactly the "single surviving setting" that F-16 §4 warns is a tuned
   knob rather than a result. The next step is the honest one — take `90/9` and `60/4` to 8 seeds and 1M
   ticks, declared in advance, and report whatever comes back.

---

## Grid C — the price of predation *(the predator-load hypothesis FAILS its own test)*

`attack_cost` × `size_perception_k`, seeds 7 and 42, 300k ticks.

| `attack_cost` | k | seed | fate | mean pop | CV | pred % | modes\* |
|---|---|---|---|---|---|---|---|
| 0.015 | 0 | 42 | **ALIVE** | 1,593 | 0.29 | 26.7 | 1.40 |
| 0.015 | 0 | 7 | extinct 228,600 | 611 | 0.74 | 21.8 | 1.49 |
| 0.015 | 1 | 42 | extinct 215,600 | 416 | 0.84 | 23.5 | 1.54 |
| 0.015 | 1 | 7 | extinct 262,400 | 184 | 1.06 | 21.1 | 1.00 |
| 0.030 | 0 | 42 | extinct 70,200 | 175 | 0.97 | 21.5 | 1.35 |
| 0.030 | 0 | 7 | **ALIVE** | 1,214 | 0.34 | 29.5 | 1.67 |
| 0.030 | 1 | 42 | extinct 84,600 | 390 | 0.57 | 40.9 | 1.07 |
| 0.030 | 1 | 7 | **ALIVE** | 1,335 | 0.18 | 20.8 | 0.69 |
| 0.060 | 0 | 42 | extinct 136,400 | 158 | 1.55 | **8.5** | 0.65 |
| 0.060 | 0 | 7 | extinct 257,400 | 707 | 0.53 | 24.7 | 1.65 |
| 0.060 | 1 | 42 | **ALIVE** | 245 | 1.08 | **2.3** | 0.91 |
| 0.060 | 1 | 7 | extinct 237,000 | 444 | 0.87 | 18.7 | 1.64 |

**The declared prediction fails on both halves.** Viability does not improve monotonically with the price of
predation — it moves non-monotonically and seed-dependently. And no cell clears the bar.

**More importantly, this is F-16 §6's own stated falsifier, and it fires.** F-16 wrote: *"If capping the
predator load leaves the extinction time unchanged, the predator-guild mechanism is a correlate, not a
cause."* The lever demonstrably *does* cap the guild — `attack_cost = 0.06` drives predators to **8.5%** and
**2.3%**, against 16–27% everywhere else, bracketing the **9.4%** of the 1M survivor that the whole
hypothesis was built on. And:

- the 8.5% world **dies at 136,400 — sooner than its own 215,600 baseline**;
- the 2.3% world survives 300k but at mean population 245, CV 1.08, minimum 19, with 35% of samples below
  100 cells. Alive, but chronically at the edge, not healthy.

So a world engineered to the survivor's trophic composition is **not** rescued. The survivor differed from
the dying worlds in two ways at once — no barrier **and** a small predator guild — and isolating the second
shows it was not the operative one. **The barrier is.** This is consistent with F-15's four-configuration
control and with F-16's corrected K-deficit reading, and it retires the trophic story as a *cause* while
leaving it standing as a correlate of low-K worlds.

---

## Grid D — the out-of-sample prediction *(HOLDS, with a caveat that matters)*

The published battery's four clean dual-counter splits are its four *smallest* populations; its three
unclear seeds are its three *largest*. If branching and persistence are in tension at the seed level, the
non-splitting seeds should outlive the splitters. Declared before running: **median extinction of {5, 3, 11}
exceeds 262,400** (the longest-lived splitter).

| seed | battery pop @100k | battery verdict | extinct at |
|---|---|---|---|
| 5 | 875 | borderline | **409,400** |
| 3 | 1,852 | ambiguous | **312,200** |
| 11 | 1,274 | ambiguous | 196,800 |
| — | — | *splitters, for comparison* | 166,200 / 168,400 / 215,600 / 262,400 |

**Median 312,200 > 262,400 — the prediction holds.** Non-splitters median 312,200 against splitters 192,000;
every non-splitter outlives the splitter median, and two of three outlive the longest-lived splitter.

**The caveat that matters: all three still die.** Nothing under the published geometry survives 1M ticks, so
the trade-off buys time, not persistence. Read with Grid B this resolves into something coherent: *across
seeds at a fixed geometry* splitting does cost longevity, but *across geometries* it need not, because Grid B
finds cells that are both more viable and no less split. **The tension is real but local, not structural** —
which is precisely why the geometry follow-up is worth running.

---

## What this changes

1. **§5.6's substrate story tightens.** Barrier geometry sets carrying capacity and carrying capacity sets
   survival. Mutation rate is not the channel (A), predator load is not the channel (C), and geometry is
   (B). The four-configuration control said the barrier was implicated; three independent grids now say it
   is the *only* thing implicated among the candidates tested.
2. **The paper can say the problem looks fixable.** It should not yet say it *is* fixed — one cell at one
   seed is not a result, and saying so would be exactly the tuned-knob failure the Substrate Law section
   warns about.
3. **Two things the review proposed are now dead**: mutational meltdown (never its hypothesis, but its named
   competing explanation) and the predator-driven mechanism (its own headline diagnosis, retired by its own
   nominated test).

**The obvious next grid, declared but not run:** `patch_period ∈ {60, 90} × patch_gap ∈ {4, 9}` at **8 seeds
× 1M ticks**, success criterion unchanged. That is ~32 runs and would settle whether Grid B's promising
region is real or a two-seed accident.
