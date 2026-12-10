# Pre-registered Grid E — separating corridor width from habitat area *(declared 2026-07-29, before any run)*

## Why this grid exists

Grid B established that capacity and branching trade against each other (population vs morph count,
Spearman −0.95 at the geometry level, n=9). It could **not** say *which* geometric quantity drives it,
because the two candidates were not separated: garden area fraction in that grid is a deterministic
function of the same two knobs as corridor width (`gap`), so Spearman(gap, garden) ≈ −0.80 and the two
appear as mirror images of one axis. An earlier draft of the SLOSS export claimed the design separated
isolation from area. It did not, and that claim has been retracted.

This grid is built to identify them.

## Design — 5 × 4 factorial, `patch_period` × `patch_gap`

- `patch_period` ∈ {30, 45, 60, 90, 120}
- `patch_gap` ∈ {3, 6, 9, 12}
- Seeds {7, 42}. Ticks 300,000. Base config `rules/exp_v6_patch_percept.toml` (`size_perception_k=1`).
- 20 cells × 2 seeds = **40 runs.**

**The identification property.** `gap` and `per` are *exactly orthogonal* by construction
(Spearman = 0.000), while true garden fraction is a smooth function of both (range 0.348–0.931). Holding
one derived quantity constant is impossible with only two knobs — every iso-area contour moves the edge
fraction instead — so this grid instead spans the surface and estimates **partial** effects by regression.
That is the correct answer to a two-knob identification problem.

**Garden fraction is computed exactly, not from a formula.** `((per−gap)/per)²` is wrong on a 200×150
torus because the period does not tile the grid evenly (it overstates area by 0.023–0.055). All areas here are computed by a NumPy
re-implementation of the world's `patch_class(x, y, period, gap, edge)` logic (read from
`crates/chronos_core/src/world.rs`), evaluated over every one of the 200x150 = 30,000 food-grid cells.
The Rust function itself was not executed for this purpose, so the port is an unverified
re-implementation; cross-checking it against a Rust dump is a cheap open task.

## Declared analysis, fixed before running

Primary: **partial Spearman** of morph count on `gap` controlling for garden fraction, and on garden
fraction controlling for `gap` (residual-on-residual, geometry level, n=20 with seeds averaged as
replicates). Same pair for mean population.

Secondary: OLS on standardized predictors, `outcome ~ gap + garden`, reporting both coefficients with CIs.

Unit of analysis is the **geometry (n=20)**, not the run. Seeds are replicates and are averaged; treating
40 runs as independent would inflate significance, an error made in the first version of this analysis.

Outcome measures, unchanged from `PREREGISTERED_GRID.md`: mean population and CV over post-warmup
pre-extinction samples; time-averaged `size_modes` (valley) and `gmm_size_k`; extinction tick; and the
§4.2 viability floors (`mode_spread_floor=0.02`, `mode_pop_floor=100`) reported **separately** rather than
folded into the count — per §5.6, a floored count is a verdict and cannot also serve as a branching
variable in a comparison against viability.

## Declared predictions

1. **Capacity–branching trade-off replicates** on the larger grid: negative rank correlation between mean
   population and morph count. *(Grid B: −0.95, n=9.)*
2. **Corridor width has a positive partial effect on branching** with area controlled — i.e. isolation, not
   merely habitat loss, drives divergence. This is the SLOSS-relevant claim and the reason for the grid.
3. **Garden area has a positive partial effect on population** with corridor width controlled.

**What a null means.** If the partial effect of `gap` vanishes once area is controlled, then the trade-off
is an *area* effect and the SLOSS framing must be stated in those terms instead — habitat amount, not
configuration. That is a publishable answer and it is the one Fahrig's "habitat amount hypothesis" would
predict. Either way the result is reported; no cell is added, dropped or re-tuned after seeing outcomes.

**Anticipated confound, reported not hidden.** Edge-of-garden fraction is strongly collinear with `per`
(Spearman −0.98) and cannot be separated from it in this design. Any effect attributed to `per` may be an
edge effect. Stated in advance; the grid cannot resolve it.
