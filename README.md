# Chronos — code and data for *A Reason to Be Rare*

This repository holds the code, configurations and evidence behind the paper

> **A Reason to Be Rare: Negative Frequency-Dependence as a Condition for Radiation in a Minimal Artificial Life World**
> Dmytro Levin, 2026. arXiv: *link added on announcement.* The full text is in [`paper/chronos.pdf`](paper/chronos.pdf).

Chronos is a deterministic energy-physics world with no assigned task and no fitness function. Cells carry an
evolvable sense→act controller. The paper shows that an ancestral population splits into coexisting body forms
only when the world imposes negative frequency-dependence, confirms the split with a rare-morph invasion assay and
a monoculture control, and then reports that the split is a bounded transient: run to 1M ticks, every reported
world goes extinct.

This is a frozen snapshot of the code as it was when the paper's results were produced. Later development
of Chronos is not included.

## Reproduce

```bash
# Rust: https://rustup.rs
cd chronos
cargo build --release
./target/release/chronos --seed 123 --ticks 20000 --rules rules/world.toml                --check   # -> 212a0af86024aef6
./target/release/chronos --seed 123 --ticks 20000 --rules rules/exp_v6_patch_percept.toml --check   # -> 27cc692fac95d2d0
```

Then follow [`paper/REPRODUCE.md`](paper/REPRODUCE.md): one command per claim, with the expected numbers.
Read its two warnings first (verdicts are called at different horizons, and counters are time-averaged).

## Determinism and platforms

Chronos is bit-reproducible **on a given platform**: the same seed and rules give the same world-hash, and
`--check` verifies this by running the world twice. The paper's exact numbers come from the reference platform,
macOS on Apple silicon, where both anchors above reproduce across compiler versions.

Other platforms follow different trajectories. The controller's `tanh`, the metabolic `powf` and the seasonal
`sin` are 32-bit floating-point calls into the platform's maths library, whose last-bit rounding differs between
systems. On Linux x86-64 (rustc 1.97.0), `--check` passes and all 29 tests pass, but the anchors read
`a975d2d12b47996a` and `79e63f34d6ab9c86`, and §5.6's seed 99 goes extinct by tick 206,000 rather than at
168,400. So on other platforms the exact numbers will differ; whether every qualitative result holds there has
been checked for that one seed only.

## What is here

```
chronos/            the simulator (Rust): core, headless runner, optional viewer, configurations
chronos/findings/   the evidence the paper cites; start with findings/v7_MANIFEST.md
paper/              the paper (PDF and LaTeX source) and REPRODUCE.md
```

The pre-registrations in `chronos/findings/v7_grids/` are kept exactly as written before their runs,
including the grid whose predictions failed (`v7_gridE/`).

## Licence and citation

Code: MIT (see `LICENSE`). Please cite the paper; `CITATION.cff` has the details.
