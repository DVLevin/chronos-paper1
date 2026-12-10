//! Life DNA: the cell genome + its evolved brain (topology and weights).
//!
//! We design the genome's *structure*, the mutation operators, and the
//! tradeoffs — never the behavior. The brain starts minimal and grows by
//! mutation only when complexity pays (it costs energy). Recurrence gives
//! evolved memory for free.
//!
//! v3 (D-026): there is NO `diet` gene. A cell is a **body-plan** —
//! `size` (mass/strength/cost/photo-penalty), `attack` (weaponry), `membrane`
//! (defense). Trophic role (producer / predator / scavenger) is an *emergent
//! behavior over the body*, decided by the brain's `eat` output and resolved by
//! physics, not a trophic identity assigned at birth.

use crate::fixed::{fx_from_f32, FX_ONE};
use crate::morph::{Morphology, Part, MAX_PARTS, MAX_SENSOR_RANGE, PT_SENSOR};
use crate::rng::Rng;

// --- brain I/O layout (fixed menu of senses + acts; the WIRING is evolved) ---
// Inputs (0..N_SENSORS): 0 bias · 1 energy · 2 age · 3 food_here · 4 food_dx
//   5 food_dy · 6 hazard_dx · 7 hazard_dy · 8 other_dx · 9 other_dy
//   10 other_dist · 11 other_size_rel · 12 other_colordiff · 13 other_signal · 14 crowding
pub const N_SENSORS: usize = 15;
// Outputs: 0 move_x · 1 move_y · 2 eat · 3 mate · 4 split · 5 signal · 6 adhere
pub const N_ACTIONS: usize = 7;
pub const N_IO: usize = N_SENSORS + N_ACTIONS;

pub const OUT_MOVE_X: usize = N_SENSORS;
pub const OUT_MOVE_Y: usize = N_SENSORS + 1;
pub const OUT_EAT: usize = N_SENSORS + 2;
pub const OUT_MATE: usize = N_SENSORS + 3;
pub const OUT_SPLIT: usize = N_SENSORS + 4;
pub const OUT_SIGNAL: usize = N_SENSORS + 5;
pub const OUT_ADHERE: usize = N_SENSORS + 6; // affordance D — the cell's CAM-expression drive (active adhesion regulation)

#[derive(Clone, Debug)]
pub struct Conn {
    pub from: u16,
    pub to: u16,
    pub w: f32,
    pub enabled: bool,
}

// --- v5 / Affordance G: the FREE evolvable sensorium ("we design physics, not perception") ---
// A receptor is an UNLABELED tap onto a raw physical field the world already computes. The brain
// gets a number with no meaning attached; what it means is read off post-hoc (phase G2). Receptors
// evolve by the SAME NEAT machinery as the brain (add / perturb / toggle), cost upkeep (decline-able),
// and are seeded EMPTY (founders are near-blind on the free channel; the 15 given senses are the
// innate baseline this extends). Each receptor owns one input node index in the brain.
pub const N_FIELDS: u8 = 4; // 0=energy · 1=carrion · 2=occupancy · 3=toxicity (G1b.1 spatial; interior+temporal come in G1b.2)

#[derive(Clone, Debug)]
pub struct Receptor {
    pub node: u16,  // the brain input-node index this receptor drives (set externally each tick, never tanh'd)
    pub field: u8,  // which physical field it taps (0..N_FIELDS) — UNLABELED to the brain
    pub dx: f32,    // spatial sample offset from the cell (tiles; bounded to receptor_max_radius)
    pub dy: f32,
    pub gain: f32,  // linear transform on the raw reading
    // v5/G1b.2 — TEMPORAL depth. tau=0 → output the instantaneous reading (a spatial sense, G1b.1).
    // tau→1 → output a leaky-memory EMA of the reading (a "memory of the field" at timescale ~1/(1−tau)).
    // The brain can wire a now-sense (tau=0) against a then-sense (high tau) → an emergent change-detector
    // / clock. This is what makes a "season sense" reachable without handing the cell a calendar.
    pub tau: f32,
    pub enabled: bool, // the decline path: a disabled receptor reads 0 and costs nothing
}

#[derive(Clone, Debug)]
pub struct Brain {
    pub n_nodes: usize,
    pub conns: Vec<Conn>,
    pub receptors: Vec<Receptor>, // v5/G: evolvable input taps (empty = near-blind, the founder default)
}

impl Brain {
    /// Count of enabled receptors — what the per-receptor upkeep cost is charged on (decline-able).
    pub fn active_receptors(&self) -> usize {
        self.receptors.iter().filter(|r| r.enabled).count()
    }
}

impl Brain {
    pub fn complexity(&self) -> usize {
        self.n_nodes + self.conns.iter().filter(|c| c.enabled).count()
    }
    pub fn minimal(rng: &mut Rng) -> Self {
        let mut conns = Vec::new();
        for out in N_SENSORS..N_IO {
            let k = rng.range_i(1, 3);
            for _ in 0..k {
                let from = rng.below(N_SENSORS) as u16;
                conns.push(Conn { from, to: out as u16, w: rng.range_f(-1.0, 1.0), enabled: true });
            }
        }
        Brain { n_nodes: N_IO, conns, receptors: Vec::new() } // near-blind on the free channel — receptors grow only if they pay
    }
}

/// One synchronous update; `act` carries activations across ticks so recurrent
/// connections are memory. `plastic` is the per-cell **learned** weight overlay
/// (affordance B) — effective weight = innate `c.w` + `plastic[k]`. Pass an empty
/// slice (or all-zeros) for a non-learning brain. Learned overlay is somatic and
/// NOT inherited (offspring start at plastic = 0).
pub fn brain_eval(
    brain: &Brain,
    act: &mut [f32],
    inputs: &[f32],
    plastic: &[f32],
    recv_vals: &[f32],
    sensor_drives: &[(u16, f32)],
) {
    for i in 0..N_SENSORS {
        act[i] = inputs[i];
    }
    // v5/G: drive each ENABLED receptor's input node from its (already-sampled) field reading.
    // These nodes are external inputs like sensors — set here, NOT tanh'd below. A disabled
    // receptor's node falls through to the tanh loop (no incoming conns → reads ~0).
    let mut is_input = vec![false; brain.n_nodes];
    for i in 0..N_SENSORS { is_input[i] = true; }
    for (j, r) in brain.receptors.iter().enumerate() {
        if r.enabled {
            let nd = r.node as usize;
            act[nd] = recv_vals.get(j).copied().unwrap_or(0.0);
            is_input[nd] = true;
        }
    }
    // v6 Stage C: drive each active SENSOR PART's input node from its (already-sampled) cone
    // reading — an external input exactly like a receptor. Empty when the body is root-only →
    // bit-identical to the pre-morphology brain.
    for &(node, val) in sensor_drives {
        let nd = node as usize;
        if nd < act.len() {
            act[nd] = val;
            is_input[nd] = true;
        }
    }
    let mut sums = vec![0.0f32; brain.n_nodes];
    for (k, c) in brain.conns.iter().enumerate() {
        if c.enabled {
            let w = c.w + plastic.get(k).copied().unwrap_or(0.0);
            sums[c.to as usize] += act[c.from as usize] * w;
        }
    }
    for n in N_SENSORS..brain.n_nodes {
        if !is_input[n] {
            act[n] = sums[n].tanh();
        }
    }
}

#[derive(Clone, Debug)]
pub struct Genome {
    /// Body mass. The master axis (D-026): photosynthesis income ∝ surface
    /// (`size^(2/3)`) but upkeep ∝ volume (`size`), so a big body cannot live on
    /// sun and must hunt; it also overpowers smaller prey and is harder to eat.
    pub size: f32,
    pub col_r: f32,
    pub col_g: f32,
    pub col_b: f32,
    pub membrane: f32, // defense (costs upkeep)
    /// Predatory weaponry — *independent of size* so a small fast assassin can
    /// exist beside a big bruiser. Gates predation (weaponless ⇒ can't kill) and
    /// costs upkeep, so producers evolve it toward 0.
    pub attack: f32,
    pub basal: f32,
    pub split_threshold: f32,
    pub mutation_rate: f32,
    /// Within-life plasticity gain (affordance B). 0 = a fixed brain; >0 = the
    /// brain learns during life via reward-modulated Hebbian updates (reward =
    /// energy change). Evolvable; costs a little upkeep so it pays only when adaptive.
    pub learning_rate: f32,
    /// Affordance D — cell-adhesion-molecule (CAM) expression CAPACITY. The brain's
    /// `OUT_ADHERE` output regulates how much of this is expressed each tick; the gene
    /// caps it. Costs upkeep only when expressed, so a solo lineage stops expressing
    /// (decline-able). 0 = a cell that never adheres.
    pub adhesion: f32,
    /// Affordance D — CAM TYPE (homophilic key). Two cells can bond only if their keys
    /// match within `bind_tol` (cadherin-style like-binds-like). Slow-mutating, so a
    /// lineage shares a key → clusters are kin groups; convergence by a non-kin = mimicry.
    pub adhesion_key: f32,
    pub brain: Brain,
    /// v6 Stage C — modular morphology. A fixed-capacity part-set + heading. Default is
    /// the root-only body (no parts) → bit-identical to the pre-morphology substrate.
    /// Parts mutate (Stage 1+) only when the `morphology` config knob is on, appended
    /// LAST in `mutate` so the off-state draws no RNG (the same anchor-safety pattern as
    /// the free sensorium). Not yet hashed — an empty body produces no world state.
    pub morph: Morphology,
    /// v6 Stage C — base index of this lineage's reserved block of MAX_PARTS brain input nodes for
    /// sensor parts (0 = not yet allocated). Fixed once at first part-grow so part churn can't
    /// inflate the brain (the bounded-complexity fix). Inherited; reset only at the root.
    pub morph_base: u16,
    /// v6 Phase 2.6 — the evolved PREDICTION node (0 = not allocated). When cognition is on, a
    /// lineage reserves one brain node whose activation is its prediction of next-tick food; the
    /// cell pays cognition scaled by how wrong that prediction was. Reserved once, like morph_base.
    pub predict_node: u16,
    /// v6 lever #2 — the evolved OUT_GROW remodeling drive node (0 = not allocated). When mass
    /// plasticity is on, a lineage reserves one brain node whose activation ∈[−1,1] is read as the
    /// grow/catabolize command (>0 energy→mass, <0 mass→energy). Reserved once, like predict_node;
    /// seeded wired FROM own-energy (input 1) so the naive baseline is "grow when full" — selection
    /// authors the reaction norm (anticipatory growth is reachable but never scripted).
    pub grow_node: u16,
}

impl Genome {
    pub fn random(rng: &mut Rng) -> Self {
        Genome {
            size: rng.range_f(0.5, 1.5),
            col_r: rng.next_f32(),
            col_g: rng.next_f32(),
            col_b: rng.next_f32(),
            membrane: rng.range_f(0.0, 0.6),
            attack: rng.range_f(0.0, 0.8),
            basal: rng.range_f(0.8, 1.2),
            split_threshold: rng.range_f(0.6, 0.95),
            mutation_rate: rng.range_f(0.5, 1.5),
            learning_rate: rng.range_f(0.0, 1.0),
            adhesion: rng.range_f(0.0, 0.4),  // mostly low — adhesion must earn its keep
            adhesion_key: rng.next_f32(),     // a random CAM type per founder
            brain: Brain::minimal(rng),
            morph: Morphology::default(),     // root-only body — no RNG drawn (anchor-safe)
            morph_base: 0,                    // no reserved morph nodes until a part grows
            predict_node: 0,                  // no prediction node until cognition is on
            grow_node: 0,                     // no OUT_GROW node until mass plasticity is on
        }
    }

    pub fn distance(&self, o: &Genome) -> f32 {
        (self.col_r - o.col_r).abs()
            + (self.col_g - o.col_g).abs()
            + (self.col_b - o.col_b).abs()
            + (self.size - o.size).abs()
            + (self.attack - o.attack).abs() * 1.5
            + (self.adhesion - o.adhesion).abs()
            + ((self.brain.complexity() as f32 - o.brain.complexity() as f32).abs() * 0.05)
    }

    /// Compact text form for the seed bank (one genome = a `G` line + `C` lines + `.`).
    /// v4 field order: size col_r col_g col_b membrane ATTACK basal split mut n_nodes
    /// [learning_rate [adhesion adhesion_key]]. Trailing fields are optional → older
    /// (v3) banks still load, with adhesion defaulting to 0 (no multicellularity).
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "G {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {} {:.4} {:.4} {:.4}\n",
            self.size, self.col_r, self.col_g, self.col_b, self.membrane, self.attack,
            self.basal, self.split_threshold, self.mutation_rate, self.brain.n_nodes,
            self.learning_rate, self.adhesion, self.adhesion_key
        );
        for c in &self.brain.conns {
            if c.enabled {
                s.push_str(&format!("C {} {} {:.4}\n", c.from, c.to, c.w));
            }
        }
        // v5/G: receptors (only enabled ones are persisted) — `R node field dx dy gain tau`
        for r in &self.brain.receptors {
            if r.enabled {
                s.push_str(&format!("R {} {} {:.4} {:.4} {:.4} {:.4}\n", r.node, r.field, r.dx, r.dy, r.gain, r.tau));
            }
        }
        // v6 Stage C: morphology — heading + active parts. `H heading` then one `P` per
        // active slot: `P slot angle radius size ptype`. radius/size are RAW Q16.16
        // integers so the round-trip is exact (no float reparse drift). Absent in older
        // banks → root-only body (anchor). Only emitted when the body is non-empty.
        if self.morph.active_count() > 0 {
            s.push_str(&format!("H {} {}\n", self.morph.heading, self.morph_base));
            for (slot, p) in self.morph.parts.iter().enumerate() {
                if p.active {
                    // P slot angle radius size ptype node field range aperture gain
                    s.push_str(&format!(
                        "P {} {} {} {} {} {} {} {} {} {:.4}\n",
                        slot, p.angle, p.radius, p.size, p.ptype, p.node, p.field, p.range, p.aperture, p.gain
                    ));
                }
            }
        }
        s.push_str(".\n");
        s
    }
}

/// Parse a seed-bank file (many genomes). v3 `G` line: the 6th value is `attack`.
pub fn parse_genomes(text: &str) -> Vec<Genome> {
    let mut out = Vec::new();
    let mut cur: Option<Genome> = None;
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.is_empty() {
            continue;
        }
        match f[0] {
            "G" if f.len() >= 11 => {
                let p = |i: usize| f[i].parse::<f32>().unwrap_or(0.0);
                // v4 migration: ensure all I/O nodes exist even for older (v3, N_IO=21) banks
                // saved before OUT_ADHERE — the new output stays unwired (default no-adhesion).
                let n_nodes = f[10].parse::<usize>().unwrap_or(N_IO).max(N_IO);
                let learning_rate = if f.len() >= 12 { p(11) } else { 0.5 };
                let adhesion = if f.len() >= 13 { p(12) } else { 0.0 }; // v3 banks → no adhesion
                let adhesion_key = if f.len() >= 14 { p(13) } else { 0.0 };
                cur = Some(Genome {
                    size: p(1), col_r: p(2), col_g: p(3), col_b: p(4), membrane: p(5),
                    attack: p(6), basal: p(7), split_threshold: p(8), mutation_rate: p(9),
                    learning_rate, adhesion, adhesion_key,
                    brain: Brain { n_nodes, conns: Vec::new(), receptors: Vec::new() },
                    morph: Morphology::default(),
                    morph_base: 0,
                    predict_node: 0,
                    grow_node: 0,
                });
            }
            "C" if f.len() >= 4 => {
                if let Some(g) = cur.as_mut() {
                    g.brain.conns.push(Conn {
                        from: f[1].parse().unwrap_or(0),
                        to: f[2].parse().unwrap_or(0),
                        w: f[3].parse().unwrap_or(0.0),
                        enabled: true,
                    });
                }
            }
            // v5/G: receptor line — `R node field dx dy gain [tau]` (absent in v3/v4 banks → near-blind)
            "R" if f.len() >= 6 => {
                if let Some(g) = cur.as_mut() {
                    g.brain.receptors.push(Receptor {
                        node: f[1].parse().unwrap_or(0),
                        field: f[2].parse::<u8>().unwrap_or(0) % N_FIELDS,
                        dx: f[3].parse().unwrap_or(0.0),
                        dy: f[4].parse().unwrap_or(0.0),
                        gain: f[5].parse().unwrap_or(1.0),
                        tau: if f.len() >= 7 { f[6].parse().unwrap_or(0.0) } else { 0.0 },
                        enabled: true,
                    });
                }
            }
            // v6 Stage C: morphology heading + reserved-node base — `H heading [morph_base]`
            "H" if f.len() >= 2 => {
                if let Some(g) = cur.as_mut() {
                    g.morph.heading = f[1].parse().unwrap_or(0);
                    g.morph_base = f.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);
                }
            }
            // v6 Stage C: a part — `P slot angle radius size ptype [node field range aperture gain]`
            // (radius/size/range = raw Q16.16 ints; sensor fields optional for forward-compat).
            "P" if f.len() >= 6 => {
                if let Some(g) = cur.as_mut() {
                    let slot = f[1].parse::<usize>().unwrap_or(usize::MAX);
                    if slot < MAX_PARTS {
                        let g16 = |i: usize| f.get(i).and_then(|v| v.parse::<u16>().ok());
                        g.morph.parts[slot] = Part {
                            active: true,
                            angle: f[2].parse().unwrap_or(0),
                            radius: f[3].parse().unwrap_or(0),
                            size: f[4].parse().unwrap_or(0),
                            ptype: f[5].parse().unwrap_or(0),
                            node: g16(6).unwrap_or(0),
                            field: f.get(7).and_then(|v| v.parse::<u8>().ok()).unwrap_or(0),
                            range: f.get(8).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0),
                            aperture: g16(9).unwrap_or(0),
                            gain: f.get(10).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0),
                        };
                    }
                }
            }
            "." => {
                if let Some(g) = cur.take() {
                    out.push(g);
                }
            }
            _ => {}
        }
    }
    out
}

// v5/G: genetic range for receptor spatial offsets (tiles). The world clamps sampling to
// cfg.receptor_max_radius; this bounds how far a single mutation can push an offset.
const RECV_GENE_RADIUS: f32 = 8.0;

pub fn mutate(g: &mut Genome, rng: &mut Rng, radiation: f32, sensorium: f32, morphology: f32, cognition: f32, mass_plasticity: f32, mutation_scale: f32) {
    // v7 (F-16 Dx-6 falsifier) — `mutation_scale` is a WORLD-level multiplier on the EXPRESSED
    // mutation rate: the dish's mutagenicity, not a behaviour. 1.0 = anchor (branch skipped →
    // bit-identical). <1 = a less mutagenic world; the decisive test for mutational meltdown as a
    // competing explanation for the low-density growth collapse (Evolution 2019, 10.1111/evo.13771).
    // NOTE: `g.mutation_rate` itself stays heritable and free to evolve back up — this scales
    // expression, not the gene, so a run must report the REALIZED mean rate alongside the treatment.
    let expressed = g.mutation_rate * (1.0 + radiation);
    let expressed = if mutation_scale == 1.0 { expressed } else { expressed * mutation_scale };
    let rate = expressed.clamp(0.0, 6.0);
    let p = (0.15 * rate).min(0.9);
    let jitter = |rng: &mut Rng, v: f32, amt: f32| v + rng.range_f(-amt, amt) * rate;

    if rng.chance(p) { g.size = jitter(rng, g.size, 0.1).clamp(0.3, 4.0); }
    if rng.chance(p) { g.col_r = jitter(rng, g.col_r, 0.08).clamp(0.0, 1.0); }
    if rng.chance(p) { g.col_g = jitter(rng, g.col_g, 0.08).clamp(0.0, 1.0); }
    if rng.chance(p) { g.col_b = jitter(rng, g.col_b, 0.08).clamp(0.0, 1.0); }
    if rng.chance(p) { g.membrane = jitter(rng, g.membrane, 0.06).clamp(0.0, 1.0); }
    if rng.chance(p) { g.attack = jitter(rng, g.attack, 0.08).clamp(0.0, 2.0); }
    if rng.chance(p) { g.basal = jitter(rng, g.basal, 0.05).clamp(0.5, 2.0); }
    if rng.chance(p) { g.split_threshold = jitter(rng, g.split_threshold, 0.05).clamp(0.4, 0.98); }
    if rng.chance(p * 0.5) { g.mutation_rate = jitter(rng, g.mutation_rate, 0.1).clamp(0.1, 5.0); }
    if rng.chance(p) { g.learning_rate = jitter(rng, g.learning_rate, 0.1).clamp(0.0, 3.0); }
    if rng.chance(p) { g.adhesion = jitter(rng, g.adhesion, 0.08).clamp(0.0, 1.5); }
    // the CAM key mutates SLOWLY (half-rate) so a lineage keeps a stable adhesion identity
    if rng.chance(p * 0.5) { g.adhesion_key = jitter(rng, g.adhesion_key, 0.05).clamp(0.0, 1.0); }

    for c in g.brain.conns.iter_mut() {
        if rng.chance(p) {
            c.w += rng.range_f(-0.3, 0.3) * rate;
        }
    }
    if rng.chance(0.04 * rate) {
        let from = rng.below(g.brain.n_nodes) as u16;
        let to = (N_SENSORS + rng.below(g.brain.n_nodes - N_SENSORS)) as u16;
        if !g.brain.conns.iter().any(|c| c.from == from && c.to == to) {
            g.brain.conns.push(Conn { from, to, w: rng.range_f(-1.0, 1.0), enabled: true });
        }
    }
    if rng.chance(0.02 * rate) && !g.brain.conns.is_empty() {
        let idx = rng.below(g.brain.conns.len());
        if g.brain.conns[idx].enabled {
            let (cf, ct, cw) = (g.brain.conns[idx].from, g.brain.conns[idx].to, g.brain.conns[idx].w);
            g.brain.conns[idx].enabled = false;
            let newn = g.brain.n_nodes as u16;
            g.brain.n_nodes += 1;
            g.brain.conns.push(Conn { from: cf, to: newn, w: 1.0, enabled: true });
            g.brain.conns.push(Conn { from: newn, to: ct, w: cw, enabled: true });
        }
    }

    // --- v5 / Affordance G: the FREE evolvable sensorium (appended LAST so sensorium=0 draws no
    // RNG → bit-identical to the pre-G stream; the same NEAT family — grow / tune / decline a sense) ---
    if sensorium > 0.0 {
        // GROW a sense: a new receptor = an unlabeled tap on a random field at a random offset,
        // born wired to one random output/hidden node (a dangling input can't be selected).
        if rng.chance(0.03 * rate * sensorium) {
            let node = g.brain.n_nodes as u16;
            g.brain.n_nodes += 1;
            // half the new senses are instantaneous (tau=0, spatial), half are born with MEMORY at a
            // random timescale (tau∈[0.85,0.998] → ~7..500 ticks) → the substrate for a clock is reachable.
            let tau = if rng.chance(0.5) { 0.0 } else { rng.range_f(0.85, 0.998) };
            g.brain.receptors.push(Receptor {
                node,
                field: (rng.below(N_FIELDS as usize)) as u8,
                dx: rng.range_f(-RECV_GENE_RADIUS, RECV_GENE_RADIUS),
                dy: rng.range_f(-RECV_GENE_RADIUS, RECV_GENE_RADIUS),
                gain: rng.range_f(0.3, 1.5),
                tau,
                enabled: true,
            });
            // wire it into the brain (to an output or hidden node, never a sensor/receptor input)
            let span = g.brain.n_nodes - N_SENSORS;
            let to = (N_SENSORS + rng.below(span)) as u16;
            g.brain.conns.push(Conn { from: node, to, w: rng.range_f(-1.0, 1.0), enabled: true });
        }
        // TUNE a sense: jitter an existing receptor's aim (offset) and gain.
        for r in g.brain.receptors.iter_mut() {
            if rng.chance(0.10 * rate * sensorium) {
                r.dx = (r.dx + rng.range_f(-1.0, 1.0) * rate).clamp(-RECV_GENE_RADIUS, RECV_GENE_RADIUS);
                r.dy = (r.dy + rng.range_f(-1.0, 1.0) * rate).clamp(-RECV_GENE_RADIUS, RECV_GENE_RADIUS);
                r.gain = (r.gain + rng.range_f(-0.2, 0.2) * rate).clamp(-3.0, 3.0);
                // tune the memory timescale too (the clock's "hand speed")
                r.tau = (r.tau + rng.range_f(-0.05, 0.05) * rate).clamp(0.0, 0.999);
            }
        }
        // DECLINE a sense: flip a receptor on/off (the decline-ability path — a disabled receptor
        // costs nothing, so a lineage in a niche that doesn't reward sight evolves its senses away).
        if rng.chance(0.02 * rate * sensorium) && !g.brain.receptors.is_empty() {
            let idx = rng.below(g.brain.receptors.len());
            g.brain.receptors[idx].enabled = !g.brain.receptors[idx].enabled;
        }
    }

    // --- v6 Stage C: modular morphology — sensor PARTS (appended LAST so morphology=0 draws no RNG
    // → bit-identical to the pre-morphology stream; same NEAT family — grow / tune / decline /
    // duplicate a part). A part's value is purely placement-derived; we mutate its geometry, never
    // its function. Extent (`range`) is evolvable and costed super-linearly in the world → selection
    // picks the body scale, not us. ---
    if morphology > 0.0 {
        let n_active = g.morph.active_count();

        // GROW a sensor part into a free slot. The brain node is NOT freshly allocated each time —
        // a lineage reserves ONE fixed block of MAX_PARTS input nodes the first time it grows a part
        // (`morph_base`), and slot k always drives node `morph_base + k`. This bounds brain
        // complexity forever (grow→decline→grow can't ratchet n_nodes) — the fix for the Lehman
        // vestige-junk failure mode that bled the population by 100k. A part is born small so it must
        // EARN its extent; mutation pressure scales inversely with part count (the bloat bound).
        let free_slot = g.morph.parts.iter().position(|p| !p.active);
        if let Some(slot) = free_slot {
            let grow_p = (0.03 * rate * morphology) / (1.0 + n_active as f32);
            if rng.chance(grow_p) {
                reserve_morph_block(g);
                let node = g.morph_base + slot as u16;
                g.morph.parts[slot] = Part {
                    active: true,
                    angle: (rng.next_u64() & 0xFFFF) as u16,
                    radius: 0,
                    size: FX_ONE,
                    ptype: PT_SENSOR,
                    node,
                    field: (rng.below(N_FIELDS as usize)) as u8,
                    range: fx_from_f32(rng.range_f(1.0, 3.0)),     // a modest starting reach
                    aperture: rng.range_i(2000, 16000) as u16,     // ≈11°..88° cone half-angle
                    gain: rng.range_f(0.3, 1.5),
                };
                wire_morph_node(g, node, rng); // re-enable/re-aim this node's single outgoing conn
            }
        }

        // TUNE active parts: jitter placement (angle), the COSTED extent (range), the cone width
        // (aperture), and gain. This is where directional-vs-360 is explored.
        for p in g.morph.parts.iter_mut() {
            if p.active && rng.chance(0.10 * rate * morphology) {
                let da = (rng.range_f(-0.08, 0.08) * rate * 65536.0) as i32;
                p.angle = p.angle.wrapping_add(da as u16);
                p.range = (p.range + fx_from_f32(rng.range_f(-0.6, 0.6) * rate))
                    .clamp(0, fx_from_f32(MAX_SENSOR_RANGE as f32));
                let dap = (rng.range_f(-0.05, 0.05) * rate * 65536.0) as i32;
                p.aperture = p.aperture.wrapping_add(dap as u16);
                p.gain = (p.gain + rng.range_f(-0.2, 0.2) * rate).clamp(-3.0, 3.0);
            }
        }

        // DUPLICATE a part into a free slot — the exaptation engine (tandem duplication). The copy
        // takes the destination slot's reserved node (morph_base+slot), so duplication is also
        // node-bounded; a near-identical redundant part persists cheaply and can later diverge.
        if let Some(slot) = g.morph.parts.iter().position(|p| !p.active) {
            if n_active > 0 && rng.chance(0.015 * rate * morphology) {
                let active_idxs: Vec<usize> =
                    (0..MAX_PARTS).filter(|&k| g.morph.parts[k].active).collect();
                let src = active_idxs[rng.below(active_idxs.len())];
                let mut copy = g.morph.parts[src];
                reserve_morph_block(g); // already set (n_active>0), but keep the invariant explicit
                let node = g.morph_base + slot as u16;
                copy.node = node;
                g.morph.parts[slot] = copy;
                wire_morph_node(g, node, rng);
            }
        }

        // DECLINE a part: deactivate it AND disable its brain conn (so complexity drops back — the
        // vestige is punished, decline-ability restored). The reserved node stays (revived in O(1)
        // if the slot is regrown), so n_nodes never grows again. A bare root body still wins where
        // parts don't pay; a lineage that fully sheds its parts pays only the one-time reserved block.
        if n_active > 0 && rng.chance(0.02 * rate * morphology) {
            let active_idxs: Vec<usize> =
                (0..MAX_PARTS).filter(|&k| g.morph.parts[k].active).collect();
            let victim = active_idxs[rng.below(active_idxs.len())];
            let node = g.morph.parts[victim].node;
            for c in g.brain.conns.iter_mut() {
                if c.from == node {
                    c.enabled = false;
                }
            }
            g.morph.parts[victim].active = false;
        }
    }

    // --- v6 Phase 2.6: THE COST OF COGNITION (appended LAST so cognition=0 draws no RNG →
    // bit-identical). A lineage reserves ONE prediction node (like morph_base), seeded wired FROM
    // food_here so it starts predicting "next ≈ now" — a naive baseline selection then refines. The
    // world reads its activation as the cell's prediction and charges cognition by the error. We
    // author that it predicts and what it costs; selection authors how WELL it predicts. ---
    if cognition > 0.0 {
        if g.predict_node == 0 {
            g.predict_node = g.brain.n_nodes as u16;
            g.brain.n_nodes += 1;
            // seed: food_here (input 3) → predict_node at ~unit weight ("next food ≈ this food")
            g.brain.conns.push(Conn { from: 3, to: g.predict_node, w: 1.0, enabled: true });
        }
        // tune the prediction wiring: jitter weights of conns feeding the prediction node, and
        // occasionally add a tap from another sensor/hidden node (richer world-model).
        let pn = g.predict_node;
        for c in g.brain.conns.iter_mut() {
            if c.to == pn && rng.chance(0.10 * cognition) {
                c.w += rng.range_f(-0.3, 0.3);
            }
        }
        if rng.chance(0.04 * cognition) {
            let from = rng.below(g.brain.n_nodes) as u16;
            if from != pn && !g.brain.conns.iter().any(|c| c.from == from && c.to == pn) {
                g.brain.conns.push(Conn { from, to: pn, w: rng.range_f(-1.0, 1.0), enabled: true });
            }
        }
    }

    // --- v6 lever #2: MASS PLASTICITY (appended LAST so mass_plasticity=0 draws no RNG →
    // bit-identical to every prior stream). A lineage reserves ONE OUT_GROW node (like predict_node),
    // seeded wired FROM own-energy (input 1) so it starts "grow when full" — a naive REACTIVE baseline
    // that selection then refines into a reaction norm (and, where it pays, anticipation). We author
    // that the body CAN remodel and what it costs; selection authors WHEN it grows. ---
    if mass_plasticity > 0.0 {
        if g.grow_node == 0 {
            g.grow_node = g.brain.n_nodes as u16;
            g.brain.n_nodes += 1;
            // seed: own energy fraction (input 1) → grow_node at unit weight ("grow when full")
            g.brain.conns.push(Conn { from: 1, to: g.grow_node, w: 1.0, enabled: true });
        }
        // tune the grow wiring: jitter weights of conns feeding the grow node, and occasionally add a
        // tap from another sensor/hidden node (a richer remodeling rule — e.g. a long-tau clock sense).
        let gn = g.grow_node;
        for c in g.brain.conns.iter_mut() {
            if c.to == gn && rng.chance(0.10 * mass_plasticity) {
                c.w += rng.range_f(-0.3, 0.3);
            }
        }
        if rng.chance(0.04 * mass_plasticity) {
            let from = rng.below(g.brain.n_nodes) as u16;
            if from != gn && !g.brain.conns.iter().any(|c| c.from == from && c.to == gn) {
                g.brain.conns.push(Conn { from, to: gn, w: rng.range_f(-1.0, 1.0), enabled: true });
            }
        }
        // DECLINE the grow drive (the F-5 decline-ability path — the same family as the sensorium and
        // morphology decline operators): disable the OUT_GROW node's incoming conns so a lineage with
        // no payoff for remodeling sheds the wiring → grow_wired_frac can actually FALL. The add-tap
        // above rewires it if it later starts to pay → proper grow/decline churn, not a one-way ratchet.
        if rng.chance(0.02 * mass_plasticity) {
            for c in g.brain.conns.iter_mut() {
                if c.to == gn {
                    c.enabled = false;
                }
            }
        }
    }
}

/// Reserve the lineage's fixed block of MAX_PARTS brain input nodes for morphology, exactly once
/// (`morph_base == 0` means unallocated — node 0 is the bias, never a valid morph node). After this
/// the node↔slot map (`node = morph_base + slot`) is fixed, so part churn can't inflate the brain.
fn reserve_morph_block(g: &mut Genome) {
    if g.morph_base == 0 {
        g.morph_base = g.brain.n_nodes as u16;
        g.brain.n_nodes += MAX_PARTS;
    }
}

/// Ensure node `node` has exactly ONE enabled outgoing connection into an output/hidden node
/// (re-enable+re-aim a dormant one if present, else add it). Keeps the morph conn count bounded at
/// ≤ MAX_PARTS so complexity can't ratchet across grow/decline cycles.
fn wire_morph_node(g: &mut Genome, node: u16, rng: &mut Rng) {
    let span = g.brain.n_nodes - N_SENSORS;
    let to = (N_SENSORS + rng.below(span)) as u16;
    let w = rng.range_f(-1.0, 1.0);
    if let Some(c) = g.brain.conns.iter_mut().find(|c| c.from == node) {
        c.to = to;
        c.w = w;
        c.enabled = true;
    } else {
        g.brain.conns.push(Conn { from: node, to, w, enabled: true });
    }
}

#[cfg(test)]
mod morph_serde_tests {
    use super::*;
    use crate::fixed::{fx_from_f32, BRAD_QUARTER};
    use crate::morph::{Part, PT_SENSOR, PT_THRUSTER};

    #[test]
    fn empty_body_emits_no_part_lines_and_roundtrips() {
        let mut rng = Rng::new(7);
        let g = Genome::random(&mut rng);
        let text = g.to_text();
        assert!(!text.contains("\nP "), "root-only body must not emit P lines");
        assert!(!text.contains("\nH "), "root-only body must not emit an H line");
        let back = &parse_genomes(&text)[0];
        assert_eq!(back.morph.active_count(), 0);
    }

    #[test]
    fn morph_nodes_stay_bounded_across_grow_decline_churn() {
        // The Lehman vestige-junk guard: hammer a genome with morphology mutations and confirm the
        // reserved block never grows — morph_base is fixed once, every active part's node lives in
        // [morph_base, morph_base+MAX_PARTS), and the morph node count never ratchets with churn.
        let mut rng = Rng::new(2024);
        let mut g = Genome::random(&mut rng);
        let n_io = g.brain.n_nodes; // baseline (no morph yet)
        let mut base_after_first = 0u16;
        for _ in 0..3000 {
            // morphology high, sensorium off, radiation off → isolate the morph operators
            mutate(&mut g, &mut rng, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0);
            if g.morph_base != 0 {
                if base_after_first == 0 { base_after_first = g.morph_base; }
                // base never moves once set
                assert_eq!(g.morph_base, base_after_first, "morph_base must be fixed once allocated");
                // every active part indexes a node inside the reserved block
                for p in g.morph.parts.iter().filter(|p| p.active) {
                    assert!(
                        p.node >= g.morph_base && p.node < g.morph_base + MAX_PARTS as u16,
                        "part node {} outside reserved block [{}, {})",
                        p.node, g.morph_base, g.morph_base + MAX_PARTS as u16
                    );
                }
            }
        }
        assert_ne!(base_after_first, 0, "expected at least one part to grow in 3000 mutations");
        // the reserved block sits at or beyond the I/O boundary (brain NEAT may have grown a node or
        // two first); the load-bearing guarantee is that it's a FIXED block, asserted in the loop.
        assert!(base_after_first >= n_io as u16, "reserved block starts at/after the I/O boundary");
    }

    #[test]
    fn hand_authored_body_survives_text_roundtrip_exactly() {
        let mut rng = Rng::new(11);
        let mut g = Genome::random(&mut rng);
        g.morph.heading = 12345;
        g.morph.parts[0] = Part { active: true, angle: 0, radius: fx_from_f32(1.5), size: fx_from_f32(0.5), ptype: PT_THRUSTER, ..Part::EMPTY };
        // a fully-specified SENSOR part → its evolvable extent fields must survive the round-trip
        g.morph.parts[3] = Part {
            active: true, angle: BRAD_QUARTER, radius: fx_from_f32(2.25), size: fx_from_f32(1.0),
            ptype: PT_SENSOR, node: 42, field: 2, range: fx_from_f32(3.5), aperture: 9001, gain: 0.75,
        };
        let back = &parse_genomes(&g.to_text())[0];
        assert_eq!(back.morph.heading, g.morph.heading);
        assert_eq!(back.morph.parts[0], g.morph.parts[0]);
        assert_eq!(back.morph.parts[3], g.morph.parts[3]);
        assert_eq!(back.morph.parts[3].range, fx_from_f32(3.5));
        assert_eq!(back.morph.parts[3].aperture, 9001);
        assert_eq!(back.morph.active_count(), 2);
        // the gap slots stay empty
        assert!(!back.morph.parts[1].active);
        // and the laid-out geometry is bit-identical after the round-trip
        assert_eq!(back.morph.body_hash(), g.morph.body_hash());
    }
}

pub fn crossover(a: &Genome, b: &Genome, rng: &mut Rng) -> Genome {
    let mut child_brain = a.brain.clone();
    for c in child_brain.conns.iter_mut() {
        if let Some(bc) = b.brain.conns.iter().find(|x| x.from == c.from && x.to == c.to) {
            c.w = 0.5 * (c.w + bc.w);
        }
    }
    let mid = |x: f32, y: f32| 0.5 * (x + y);
    let _ = rng;
    Genome {
        size: mid(a.size, b.size),
        col_r: mid(a.col_r, b.col_r).clamp(0.0, 1.0),
        col_g: mid(a.col_g, b.col_g).clamp(0.0, 1.0),
        col_b: mid(a.col_b, b.col_b).clamp(0.0, 1.0),
        membrane: mid(a.membrane, b.membrane),
        attack: mid(a.attack, b.attack),
        basal: mid(a.basal, b.basal),
        split_threshold: mid(a.split_threshold, b.split_threshold),
        mutation_rate: mid(a.mutation_rate, b.mutation_rate),
        learning_rate: mid(a.learning_rate, b.learning_rate),
        adhesion: mid(a.adhesion, b.adhesion),
        adhesion_key: mid(a.adhesion_key, b.adhesion_key),
        brain: child_brain,
        // morphology is inherited from parent `a` wholesale (slot-aligned crossover is a
        // Stage-1 concern); at the anchor both parents are root-only so this is empty.
        morph: a.morph,
        morph_base: a.morph_base, // inherit the reserved-node base with the parts it indexes
        predict_node: a.predict_node, // inherit the prediction-node index
        grow_node: a.grow_node, // inherit the OUT_GROW-node index
    }
}
