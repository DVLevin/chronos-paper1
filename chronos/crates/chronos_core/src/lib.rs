//! Chronos City — deterministic artificial-life core (the primordial soup).
//!
//! Zero external dependencies, pure std. We design the substrate (World DNA,
//! the genome's structure, energy, mutation, selection); the organisms design
//! themselves. Same seed + same rules = same world.

pub mod fixed;
pub mod genome;
pub mod morph;
pub mod rng;
pub mod types;
pub mod world;

pub use fixed::{fx_cos, fx_mul, fx_sin, Fx};
pub use genome::{brain_eval, crossover, mutate, parse_genomes, Brain, Conn, Genome};
pub use morph::{Morphology, Part, MAX_PARTS};
pub use rng::Rng;
pub use types::{
    Cell, CellView, Sample, Stats, WorldDNA, FEED_NONE, FEED_PHOTO, FEED_PREDATION, FEED_SCAVENGE,
    NO_PARENT,
};
pub use world::{
    count_modes, dip_stat, dip_test, gmm_bic_k, split_verdict, valley_depth, Config, PatchStat, World,
};
