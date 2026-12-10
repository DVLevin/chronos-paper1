//! Cell + World DNA data types for the primordial-soup substrate.

use crate::genome::Genome;

/// Sentinel `parent_id` for seed cells (no parent — the soup's first generation).
pub const NO_PARENT: u32 = u32::MAX;

/// An organism. A reactive blob: position, energy, age, a genome, and the
/// brain's activation state (which carries memory across ticks). Plus a light
/// lineage record (parent + birth tick) so phylogeny is reconstructable.
#[derive(Clone, Debug)]
pub struct Cell {
    pub id: u32,
    pub parent_id: u32, // NO_PARENT for seeds — the lineage primitive (P0-B)
    pub birth_tick: u64,
    pub birth_x: f32, // v5/G — where this cell was born; net displacement from here distinguishes
    pub birth_y: f32, //        true MIGRATION (travels far) from thrashing-in-place (mean |v| can't)
    pub x: f32,
    pub y: f32,
    pub energy: f32,
    // v6 / Stage D — the SECOND metabolic currency (diet→brain). Photosynthesis yields only energy;
    // eating (predation/scavenge) yields protein. Under the lever, brain + learning upkeep is charged
    // in protein, so a pure autotroph cannot fund an elaborated brain (stays simple/sessile) while a
    // hunter funds cognition with meat. Somatic; 0 at the anchor (lever off) → bit-identical.
    pub protein: f32,
    pub age: u32,
    pub alive: bool,
    pub signal: f32,
    pub speed: f32, // |velocity| realized this tick — read by the predation contest (P0-A)
    pub vx: f32,    // realized velocity this tick (direction) — read by the integration detector
    pub vy: f32,
    pub last_gain: f32, // energy gained from feeding last tick — read by kin as a teacher-success cue (affordance C)
    pub lineage: u32,   // founder-lineage tag, INHERITED unchanged (never mutates) → descent-kin vs colour-kin (mimicry detector)
    pub last_feed: u8, // what it ATE this tick: 0 photo · 1 predation · 2 scavenge · 3 nothing (v3 — role is behavior)
    pub genome: Genome,
    // v6 lever #2 (mass plasticity) — SOMATIC size: the current, realized body mass. Starts at
    // genome.size (the heritable BIRTH BASELINE) and flexes within life via OUT_GROW when
    // mass_plasticity is on. NOT inherited — a newborn starts at its own genome.size. ALL physics
    // reads (photo, upkeep, predation, perception, radius, energy cap) use THIS realized size; the
    // RADIATION instruments stay on genome.size (the genotype). mass_plasticity=0 → size never moves
    // from genome.size → every physics read is exactly today's → anchor bit-identical.
    pub size: f32,
    pub act: Vec<f32>, // brain activations (length = genome.brain.n_nodes)
    // within-life plasticity (affordance B) — somatic, NOT inherited (reset at birth):
    pub plastic: Vec<f32>,   // learned weight overlay per connection (effective w = c.w + plastic[k])
    pub elig: Vec<f32>,      // eligibility trace per connection (recent pre×post activity)
    pub prev_energy: f32,    // energy at the start of the previous tick → reward = energy − prev_energy
    pub species: u16,  // assigned for stats / colouring only
    // affordance D — multicellularity (D1):
    pub bonds: Vec<u32>,   // ids of cells this one is adhered to (symmetric, persistent across ticks)
    pub adhere_expr: f32,  // CAM expression THIS tick = adhesion gene × max(0, OUT_ADHERE) (transient)
    pub cluster: u32,      // connected-component id over the bond graph (recomputed each tick, stats/viewer)
    // v5/G1b.2 — per-receptor leaky-memory state (EMA), parallel to genome.brain.receptors.
    // Somatic, NOT inherited (a newborn has no memories) — reset at birth like `plastic`/`act`.
    pub recv_ema: Vec<f32>,
    // v6 Phase 2.6 — the cost of cognition (somatic, reset at birth):
    pub pred: f32,         // last tick's prediction of THIS tick's food_here (from the predict node)
    pub surprise_ema: f32, // leaky-average prediction error → scales the per-tick cognition cost
}

/// Feeding-mode codes for `Cell::last_feed` — trophic role measured as behavior.
pub const FEED_NONE: u8 = 3;
pub const FEED_PHOTO: u8 = 0;
pub const FEED_PREDATION: u8 = 1;
pub const FEED_SCAVENGE: u8 = 2;

impl Cell {
    pub fn new(id: u32, parent_id: u32, birth_tick: u64, x: f32, y: f32, energy: f32, genome: Genome) -> Self {
        let n = genome.brain.n_nodes;
        let nc = genome.brain.conns.len();
        let nr = genome.brain.receptors.len();
        let birth_size = genome.size; // somatic size starts at the genotype's birth baseline
        Cell {
            id,
            parent_id,
            birth_tick,
            birth_x: x,
            birth_y: y,
            x,
            y,
            energy,
            protein: 0.0, // v6/D — starts empty; filled only by eating (anchor lever-off keeps it 0)
            age: 0,
            alive: true,
            signal: 0.0,
            speed: 0.0,
            vx: 0.0,
            vy: 0.0,
            last_gain: 0.0,
            lineage: 0,
            last_feed: FEED_NONE,
            genome,
            size: birth_size, // realized = birth baseline until OUT_GROW remodels it (lever on)
            act: vec![0.0; n],
            plastic: vec![0.0; nc], // born with a clean slate — learned weights are not inherited
            elig: vec![0.0; nc],
            prev_energy: energy,
            species: 0,
            bonds: Vec::new(),
            adhere_expr: 0.0,
            cluster: id,
            recv_ema: vec![0.0; nr],
            pred: 0.0,
            surprise_ema: 0.0,
        }
    }
}

/// One trait-over-time sample (P0-B). The core records these every
/// `sample_every` ticks; CLI exports them to CSV, the viewer plots them live.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub tick: u64,
    pub pop: u32,
    pub producers: u32,  // fed by photosynthesis this tick (behavior, not gene)
    pub predators: u32,  // fed by eating live prey this tick
    pub scavengers: u32, // fed on carrion this tick
    pub mean_size: f32,
    pub mean_attack: f32,
    pub mean_membrane: f32,
    pub mean_brain: f32,
    pub mean_learning: f32, // mean learning_rate gene (affordance B)
    pub species: u32,
    pub predations: u64,
    pub integration: f32, // mean Φ-proxy integration index Λ over alive cells (affordance A)
    pub mimicry: f32,     // fraction of colour-kin adjacencies that are CROSS-lineage (tag mimicry/convergence)
    // affordance D — multicellularity (D1):
    pub bonded_frac: f32, // fraction of alive cells that are in a multi-cell cluster (≥2 bonded)
    pub mean_cluster: f32,// mean size of clusters with ≥2 cells
    pub max_cluster: u32, // largest cluster size this sample
    pub struct_integ: f32,// structural integration Σ (D3) — sees sessile organisms that motion-Λ misses
    // v6 / Stage C — modular morphology instruments (pure observation; 0 at the root-only anchor).
    pub mean_parts: f32,        // mean active parts per body (does morphology evolve at all?)
    pub bodied_frac: f32,       // fraction of cells with ≥1 part (decline-able: should fall where parts don't pay)
    pub mean_sensor_range: f32, // mean evolved sensor extent over active sensors (the COSTED reach — does it grow?)
    // v5 / G1a — spatial structure: how much the population is MOVING (baseline motility readout,
    // before evolvable senses; rises if the traveling-season optimum makes tracking pay).
    pub mean_speed: f32,  // mean |velocity| over alive cells this sample
    // v5/G — mean toroidal distance from birthplace → true MIGRATION (≈0 sessile, tens if travelling).
    pub mean_disp: f32,
    // v6 / individuality arc — the instrument layer (D + A baselines). Pure observation.
    // D baseline (radiation / monoculture collapse): the `lineage` tag is inherited and NEVER
    // mutates, so "collapse to a single dominant lineage" is literally measurable.
    pub lineage_eff: f32,  // effective # of coexisting lineages = Hill q=2 (inverse-Simpson) over lineage tags
    pub lineage_dom: f32,  // largest lineage fraction (→1.0 = monoculture collapse)
    pub ecotype_eff: f32,  // effective # of EMERGENT guilds (last_feed × motility bins, inverse-Simpson)
    pub ecotype_dom: f32,  // largest guild fraction
    // A baseline (the r-strategist wall): cumulative mean realized lifespan / season length.
    // Expect ≪ 0.03 today (cells live <3% of a season → nothing higher can emerge — F-8).
    pub lifespan_ratio: f32,
    // v6 / body-plan variance — distinguishes "one generalist doing 3 jobs" (all std ≈ 0,
    // a monomorphic body) from "≥2 coexisting specialists" (std > 0). Population std of the
    // costed body-plan genes. ecotype_eff (trophic behavior) can't tell these apart; this can.
    pub attack_std: f32,
    pub membrane_std: f32,
    pub size_std: f32,
    // v6 / Stage D (diet→brain) — brain-size bimodality is the radiation signature for this lever:
    // brainless autotrophs (complexity ≈ minimal) vs brainy hunters (large) → high brain_std.
    pub brain_std: f32,
    pub mean_protein: f32,
    // v6/D (#3) — brain-KIND count: separated peaks in the global brain-size histogram (valley test).
    // The genome-distance species labeler is too coarse to see a brain-only split; this counts it.
    pub brain_modes: u32,
    // v6/D (#2) — per-patch-type time series, so we can see WHEN/WHERE divergence forms, not just
    // the final state. Index 0/1/2 = the active patch scheme (off: lean/mid/lush · on: dead/edge/intr).
    pub patch_pop: [u32; 3],
    pub patch_modes: [u32; 3],
    // v6/D PHASE 0 (instrument upgrade, D-044) — rigorous radiation readouts, all pure observation.
    pub size_modes: u32,    // valley-based mode count on the SIZE axis (per sample → time-averaged)
    pub gmm_size_k: u32,    // BIC-selected Gaussian-mixture component count on size (principled morph count)
    pub gmm_brain_k: u32,   // BIC-selected mixture count on brain complexity
    // Median-split group counts → the FREQUENCY-DEPENDENCE proxy: track each putative morph's count
    // over time; if the rare group grows faster (per-capita) it's negative-freq-dependent = REAL
    // radiation, not frozen drift. (Cheap v1 of the invasion assay — split standing variation at the
    // median; the gold-standard injection assay is the Phase-0.2 follow-up.)
    pub size_lo: u32,       // cells with size below the population median
    pub size_hi: u32,
    pub brain_lo: u32,      // cells with brain complexity below median
    pub brain_hi: u32,
    // v6 lever #2 (mass plasticity) — realized-size dynamics. A SEPARATE microscope from the
    // genotype size instruments above (mean_size/size_std/size_modes stay on genome.size = the
    // heritable body-plan radiation). These read the PHENOTYPE: do bodies flex within life, and does
    // the OUT_GROW wiring survive? All pure observation → 0/anchor when the lever is off.
    pub mean_realized_size: f32, // mean realized cell.size (vs mean_size = mean genome.size birth baseline)
    pub realized_spread: f32,    // mean |cell.size − genome.size| → how far bodies move off their birth size
    pub grow_wired_frac: f32,    // fraction of cells with an allocated + wired OUT_GROW node (decline-ability readout)
}

/// A light read-only view used to sense neighbours without aliasing the
/// mutable cell list during a tick.
#[derive(Clone, Copy, Debug)]
pub struct CellView {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub cr: f32,
    pub cg: f32,
    pub cb: f32,
    pub membrane: f32,
    pub signal: f32,
    pub last_gain: f32, // last tick's feeding gain — a teacher-success cue for kin learners (affordance C)
}

/// World DNA — the partly-evolvable, *regional* physics. Different regions are
/// "unfair in different ways", which (with low mobility) drives divergence.
#[derive(Clone, Copy, Debug)]
pub struct WorldDNA {
    pub energy_richness: f32,    // cap of the energy field here
    pub regrow: f32,            // how fast the field refills
    pub harshness: f32,         // seasonal swing
    pub toxicity: f32,          // ambient hazard
    pub mutation_radiation: f32, // scales Life-DNA mutation locally
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub births: u64,
    pub deaths: u64,
    pub predations: u64,
    pub species: u32,
    pub max_brain: u32,
    pub propagules: u64, // affordance D (D3) — total propagules shed by full clusters (organism reproduction)
    // v6 / Stage A baseline — cumulative sum of age-at-death over ALL deaths (starvation/age + predation).
    // Deterministic accumulator (no RNG); lifespan_ratio = (death_age_sum / deaths) / year_len.
    pub death_age_sum: u64,
}
