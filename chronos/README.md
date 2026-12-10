# Chronos — the simulation code

A deterministic artificial-life world. The experimenter designs the dish: a toroidal world with
regional physics, an energy economy, a genome structure, mutation and selection. Cells carry an
evolvable sense→act controller (topology and weights both evolve), a body, and a metabolism.
No fitness function and no assigned task.

## Build and run

```bash
cd chronos
cargo build --release
./target/release/chronos --seed 123 --ticks 20000 --check                                  # determinism gate
./target/release/chronos --seed 123 --ticks 20000 --rules rules/exp_v6_patch_percept.toml   # the paper's reporting config
cargo run -p chronos_view --release -- --seed 123                                          # optional live viewer
```

Viewer keys: `space` pause · `.` step · `=`/`-` speed · click to inspect a cell · `R` reload rules ·
`1`–`5` switch layers (life, energy field, hazard, regions, species).

## Layout

```
crates/chronos_core/src/   the deterministic core (pure std, no external dependencies)
  rng.rs      seeded PRNG
  fixed.rs    Q16.16 fixed-point helpers and the integer trig table
  genome.rs   genome and evolving-topology controller (evaluate, mutate, crossover)
  morph.rs    body morphology
  types.rs    cells, world DNA, statistics
  world.rs    configuration, world state and the tick
crates/chronos_cli/        `chronos`, the headless runner (--check, --csv, --invasion, ...)
crates/chronos_view/       `chronos_view`, an optional macroquad viewer (read-only)
rules/                     the configurations used in the paper (TOML, no recompile needed)
findings/                  the evidence the paper cites; see findings/v7_MANIFEST.md
```

Only the viewer has external dependencies (macroquad). The core and the headless runner build offline.

## Determinism

Same seed + same rules ⇒ the same world, bit for bit, on a given platform. `--check` runs the world twice
and compares hashes. Positions and the trig table use Q16.16 fixed point, but the controller's `tanh`, the
metabolic `powf` and the seasonal `sin` are 32-bit floating-point calls into the platform's maths library,
so world-hashes differ between platforms. See the top-level README and `paper/REPRODUCE.md`.
