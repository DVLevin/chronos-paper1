//! The primordial-soup world: toroidal, regional World DNA, and one
//! deterministic tick where cells sense → think (evolved brain) → act →
//! metabolize → reproduce → die. No behavior is authored.

use crate::genome::*;
use crate::morph::PT_SENSOR;
use crate::rng::Rng;
use crate::types::*;

// Within-life plasticity (affordance B) constants.
const ELIG_DECAY: f32 = 0.9; // eligibility trace half-life → recent activity dominates the reward
const PLASTIC_CLAMP: f32 = 2.5; // bound on the learned weight overlay → stable, bounded learning
// v6 / Stage D (diet→brain) constants
const PROTEIN_CAP: f32 = 2.0; // ceiling on a cell's protein store (a full belly)
const PROTEIN_SHORTFALL_PENALTY: f32 = 2.5; // energy cost multiplier when a brain runs without protein
// v6 lever #2 — hard floor on realized somatic size so catabolism can never produce a degenerate
// body the physics chokes on. Matches the genome's lower mutation clamp (0.3). Shedding toward this
// is the dispersal/famine path; the body is still alive, just minimal.
const SIZE_FLOOR: f32 = 0.3;
                                            // → running cognition on sunlight alone is very dear, so a
                                            // pure autotroph is selected toward a simple brain

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub width: usize,
    pub height: usize,
    pub region_cols: usize,
    pub region_rows: usize,
    pub initial_cells: usize,
    pub pop_cap: usize,
    pub max_age: u32,

    pub max_speed: f32,
    pub move_cost: f32,
    pub basal_cost: f32,
    pub brain_cost: f32,

    pub photo_gain: f32,
    pub eat_gain: f32,
    pub mate_cost: f32,
    pub start_energy: f32,
    pub energy_cap: f32,
    pub act_threshold: f32,

    // v3 body-plan physics (D-026) — trophic role emerges from size/attack, not a diet gene
    pub surface_exp: f32,          // photosynthesis ∝ size^surface_exp (sublinear surface harvest)
    pub volume_exp: f32,           // basal upkeep ∝ size^volume_exp (superlinear volume) → a sharp size ceiling for autotrophs
    pub size_adv_k: f32,           // how much a size advantage helps you overpower prey in the eat contest
    pub weapon_cost: f32,          // basal upkeep multiplier per unit attack (weaponry costs → producers drop it)
    pub membrane_cost: f32,        // basal upkeep multiplier per unit membrane (defense costs)
    pub attack_cost: f32,          // energy to fire an eat attempt (hunting isn't free)
    pub escape_k: f32,             // how much a prey's speed advantage helps it flee
    pub predation_sharpness: f32,  // logistic steepness of the predation contest
    pub p_max: f32,                // cap on predation success probability (never a sure thing)
    pub lean_hunting: f32,         // extra predation payoff in scarce tiles (World-DNA spatial niche)
    pub plasticity_cost: f32,      // upkeep per unit learning_rate (affordance B) → plasticity must pay
    // v3.1 carrion → scavengers (the decomposer loop, D-032)
    pub carrion_decay: f32,        // per-tick rot fraction (× (1 + region toxicity) → spatial: corpses last longer in clean regions)
    pub carrion_struct: f32,       // structural biomass a body deposits on death = size × this
    pub carrion_cap: f32,          // ceiling on per-tile carrion (a corpse pile can't be infinite)
    pub scavenge_gain: f32,        // fraction of a tile's carrion a cell harvests per eat (no weapon, no size needed)
    pub carrion_risk: f32,         // rot gamble — base toxicity cost per unit scavenged (makes scavenging DECLINE-ABLE, not free)
    pub carrion_gut_k: f32,        // how much membrane (a rot-tolerant gut) mitigates rot → the scavenger morphotype
    // affordance C — guided teaching + kin cooperation
    pub kin_threshold: f32,        // colour distance below which two cells count as kin
    pub kin_share: f32,            // fraction of a cell's photo gain donated to an adjacent kin (inclusive-fitness payoff)
    pub teach_gain: f32,           // weight of the vicarious reward a learner gets near a successful, signaling kin
    // affordance D — multicellularity (D1: adhesion substrate)
    pub adhere_threshold: f32,     // min CAM expression for a cell to form/hold a bond
    pub bind_tol: f32,             // homophilic key match tolerance (|key_i − key_j| < this → CAMs compatible)
    pub bond_radius: f32,          // cells must be within this distance to form a bond
    pub bond_rest: f32,            // bond rest length — cohesion only pulls when stretched beyond this
    pub bond_break_len: f32,       // a bond stretched past this snaps
    pub bond_cohesion: f32,        // spring constant pulling bonded cells together (→ clusters move as one)
    pub bond_pool_rate: f32,       // fraction of an energy difference equalized along a bond per tick (shared fate)
    pub adhesion_cost: f32,        // upkeep per unit CAM EXPRESSION (pay only when adhering → decline-able)
    pub max_bonds: usize,          // max simultaneous bonds per cell (finite surface)
    // affordance D — STAGE D2: the payoff (cluster-aware predation contest)
    pub cluster_defense_share: f32, // fraction of clustermates' membrane added to a member's effective defense (shared shield)
    pub cluster_defense_cap: f32,   // cap on that shared-membrane bonus (a cluster isn't invincible)
    pub cluster_overpower_k: f32,   // how much cluster mass boosts a member's effective size in the eat contest (hunt as a unit)
    pub cluster_overpower_cap: f32, // cap on that effective-size boost
    // affordance D — STAGE D3: propagule shedding (organism reproduction)
    pub propagule_size: usize,      // at/above this cluster size, a bonded split SHEDS the offspring as a free propagule

    pub hazard_damage: f32,
    pub n_hazards: usize,
    pub hazard_radius: f32,

    // v6 / Stage D (lever A) — diffusion-limited finite energy. 0 = anchor (per-tile regrow-to-cap,
    // bit-identical). >0 switches the energy field to sparse-source injection + a conservative
    // diffusion pass: LOW values → sharp PERSISTENT gradients (rich source-cores, lean peripheries
    // → spatial refugia / NFDS). HIGH values → the field homogenizes toward a well-mixed chemostat
    // → monoculture returns (the decline-able direction). The keystone radiation lever.
    pub resource_diffusion: f32,
    // v6 / Stage D (diet→brain, the unroutable hard trade-off) — the two-currency metabolism.
    // protein_brain_cost: protein charged per unit brain-load/tick (brain complexity above the
    //   reactive baseline, plus learning). 0 = brain paid in energy as today (anchor, bit-identical).
    // protein_yield: protein gained per unit of energy obtained by EATING (predation/scavenge); 0 =
    //   no protein income. Photosynthesis never yields protein. So a pure autotroph cannot fund an
    //   elaborated brain and is selected toward simple/sessile, while a hunter funds cognition with
    //   meat — a partition one body cannot span (unlike soft costs the generalist routed around).
    pub protein_brain_cost: f32,
    pub protein_yield: f32,
    // v6 / Stage D (lever A) — spacing (tiles) between energy injection sources when diffusion is on.
    // Smaller = denser sources = food reaches more of the map (avoids starvation), finer-grained
    // structure; larger = sparser rich cores + wider deserts (stronger but starvation-prone). Only
    // used when resource_diffusion > 0, so it never touches the anchor.
    pub resource_source_spacing: usize,

    // v6 / Stage D — surface-allocation generalism cost. A finite body surface is either
    // light-harvesting OR weaponry/armor: attack+membrane displace photosynthetic surface, so an
    // armed/armored cell is a WORSE autotroph (a weapon costs you light). This prices the universal
    // mixotroph generalist so disarmed autotroph specialists can win the light niche — without ever
    // banning mixotrophy (a condition, not a result). 0.0 = no coupling (anchor, bit-identical).
    pub armament_photo_penalty: f32,

    // v6 / Stage D (D1) — natal dispersal distance for asexual split offspring (tiles). The
    // viscosity lever: lower = offspring born tighter to the parent → lineages stay spatially
    // clustered → demes that can fix different lineage tags (slows the global coalescent that
    // otherwise collapses the soup to one lineage). Default 1.0 = the current spread (anchor,
    // bit-identical). Higher → more mixing → faster monoculture (the decline-able direction).
    pub dispersal_range: f32,

    // v6 / Stage D (the HARD spatial lever, D-040 → next) — patch refugia. D-040 proved SOFT levers
    // (diet→brain, diffusion) only delay the generalist; it routes around any soft cost given time.
    // This is the hard version: the map becomes discrete GARDENS (sun-rich) separated by DEAD BANDS
    // (no food — `energy` forced to 0). A finite-energy cell crossing a dead band starves, so lineages
    // commit to their natal garden → demes diverge AND a garden's prey re-seeds locally (the standing
    // refuge that makes the hunter peak independently viable — the D-025 done-when). 0 = OFF (anchor,
    // bit-identical — the dead-band branch is never taken). patch_period = garden+gap tile pitch;
    // patch_gap = dead-band width; patch_edge = how many garden tiles count as the prey-flux EDGE
    // (hunter contact zone) vs safe INTERIOR (autotroph) — used by the niche microscope.
    pub patch_mode: u32,
    pub patch_period: usize,
    pub patch_gap: usize,
    pub patch_edge: usize,
    // Dead-band food as a FRACTION of the regional cap. 0.0 = a lethal wall (instant starvation —
    // too hard: kills the mover-heavy founders before sessile-commitment can be selected). >0 = a
    // costly CORRIDOR / fitness valley: a cell can limp across but is selected against, so lineages
    // still commit to their natal garden while the population persists. The hardness DIAL.
    pub patch_dead_food: f32,
    // Fade-in warmup: ramp the dead-band food DOWN from `patch_dead_food_start` to `patch_dead_food`
    // over the first `patch_warmup` ticks. Lets every world clear establishment with soft barriers,
    // then hardens them so commitment/divergence is selected — attacks the seed-dependent extinction
    // cliff (D-041) without per-seed tuning. patch_warmup=0 → no ramp (use target from t0, current).
    pub patch_warmup: u64,
    pub patch_dead_food_start: f32,
    // v6/D body-axis lever — size→PERCEPTION coupling (the audit's missing dimension). Today size
    // changes speed (small=fast) and predation (big=hits-harder) but NOT how far a cell SENSES.
    // This scales the sensing-neighbourhood radius with size: a bigger body feels more of its
    // environment (detects prey/neighbours farther) at the cost of being slower + costlier → a
    // big-ambush-sensor vs small-fast-blind trade-off, a new axis disruptive selection can grab.
    // 0.0 = anchor (radius always 1 = the 3×3 neighbourhood, bit-identical).
    pub size_perception_k: f32,
    // ── v7 (post-F-15) — substrate + instrument knobs, all anchor-safe at their defaults ──
    // World-level multiplier on the EXPRESSED mutation rate (the dish's mutagenicity). 1.0 = anchor
    // (branch skipped in `mutate` → bit-identical). The decisive lever for F-16's Dx-6 falsifier:
    // if halving it substantially delays extinction, mutational meltdown is contributing and the
    // predator-driven-Allee-floor story is at best partial.
    pub mutation_scale: f32,
    // VIABILITY FLOORS on the mode counters (F-15's instrument problem). During a collapse the
    // time-averaged valley/GMM counters keep reading ~2.5 morphs while trait spread collapses
    // ~110-fold in a population of ~30 heading to zero. A split verdict is only meaningful if the
    // distribution has absolute spread AND the sample can support a mixture fit.
    //   mode_spread_floor — minimum trait std for "modes ≥ 2" to mean anything. 0.0 = off (anchor).
    //   mode_pop_floor    — minimum live population for a 1-D 3-component BIC fit. 0 = off (anchor).
    // Pure reporting: neither touches world state or RNG.
    pub mode_spread_floor: f32,
    pub mode_pop_floor: u32,
    // v6/D body-axis lever #2 (the economics tilt) — a metabolic COST on far-sight, ∝ perceived area
    // (prange²−1). Without it, size→perception is a runaway arms-race (everyone inflates to big-sees-all
    // → big-monoculture). Taxing the big sensor makes far-sight pay only where prey is sparse (garden
    // edges), so the small-cheap autotroph stays viable in dense interiors → DISRUPTIVE (two-peak) size
    // selection instead of directional. 0.0 = anchor (no tax; prange=1 cells owe nothing regardless).
    pub perception_cost: f32,

    pub year_len: u64,
    // v5 / G1a — spatial structure: a latitude-like per-region season PHASE offset. At 0 every
    // region shares the global season (bit-identical to pre-v5). Above 0, winter sweeps across
    // the map as a wave (the productive zone recurs in a repeating path → migration can pay).
    pub season_phase_spread: f32,
    // v5 / G1b.3 — how deep winter cuts. 0 = pre-v5 (floor 0.1, depth 1×); higher → harsh regions
    // hit ~0 productivity in their winter (food desert), so staying put starves and migration pays.
    pub season_bite: f32,
    // v6 / bootstrap — how ABRUPT winter's onset is. 0 = pre-existing smooth sine half-wave (anchor-safe,
    // branch skipped). Above 0, winter's leading edge is sharpened (exponent 1/(1+onset) on the winter
    // envelope) so productivity CRASHES faster than a short-lived cell can react → reaction is caught out
    // and anticipation (a season-clock) must pay. The pressure-half of the F-8/D-052 anticipation bootstrap.
    pub season_onset: f32,
    // v6 lever #2 Stage C — season FOUNDING warmup. Hold winter off during establishment, ramping the
    // seasonal amplitude 0→1 over the first `season_warmup` ticks, so K-strategy + active-remodel founders
    // clear the F-10 Allee cliff in a benign world before winter bites. 0 = off (eff_amp == season_amp
    // exactly → branch skipped → bit-identical anchor). Confound-free (no patches); pure fn of tick, no RNG.
    pub season_warmup: u64,
    // v6 lever #2 control — global seasonal AMPLITUDE multiplier on the winter envelope. 1.0 =
    // current behavior (winter bites as today → bit-identical anchor). 0.0 = a FLAT, non-seasonal
    // world (region_winter forced to 0 → seasonmod==1 forever → perpetual summer). The clean control
    // the mass-plasticity Stage A needs: "does a plastic body get used / declined when there is no
    // SEASONAL reason to remodel?" (spatial/local variation remains; only the temporal season is off.)
    pub season_amp: f32,
    // v5 / G1b — the FREE evolvable sensorium. sensorium=0 → no receptor mutations (bit-identical
    // to G1a); >0 turns on grow/tune/decline of receptors (also scales their mutation intensity).
    pub sensorium: f32,
    pub receptor_cost: f32,       // upkeep per ENABLED receptor → an open sense must pay (decline-able)
    pub receptor_max_radius: f32, // locality bound: a receptor can't sample beyond this (no global-state sensing)
    // v6 Stage C — modular morphology master knob. 0 = OFF (Stage 0 scaffold only; bodies are
    // root-only, no part mutation drawn → bit-identical anchor). >0 (Stage 1+) turns on the
    // grow/tune/decline/duplicate part operators and scales their mutation intensity, exactly
    // as `sensorium` gates the free receptors.
    pub morphology: f32,
    // v6 Stage C — energy upkeep per sensor extent-unit (Σ range^1.5). The COST coefficient on the
    // evolvable extent; selection sets the range, this sets its price. 0 with morphology>0 = free
    // senses (never radiates — a free sense has no reason to be rare). Only charged when parts exist.
    pub morphology_cost: f32,
    // v6 Stage C (1c) — blind the innate food-DIRECTION gradient (inp[4],inp[5]) so a cell must
    // EVOLVE a sensor to forage directionally → makes evolved sensors consequential (they pay).
    // 0 = anchor (innate gradient on, bit-identical). >0 = blind (the make-sensing-pay lever).
    pub innate_food_blind: f32,
    // v6 Stage C (1c) — KNOCKOUT: sensors still grow and pay upkeep, but their reading is forced to
    // 0 (the brain is blind through them). If population/fitness drops vs control, the sensor's
    // INFORMATION was load-bearing (it paid). 0 = anchor/control (sensors deliver real readings).
    pub sensor_knockout: f32,
    // v6 Phase 2.5 — K-STRATEGY reproduction. 0 = anchor (today's r-split: halve-on-surplus,
    // bit-identical). >0 switches asexual reproduction to: mature first (age ≥ maturity_age), then
    // pay a FIXED provisioning cost per offspring (the parent PERSISTS — iteroparity — instead of
    // halving away), birthing a well-provisioned juvenile. Converts "surplus → instant litter" into
    // "survive long to breed repeatedly" → manufactures a long life with a future → foresight/far-
    // sight can finally pay (the named cure for the F-8 / D-050 r-strategist wall). Pair with a
    // survivable mortality floor (tune basal/photo) so delayed breeding doesn't just go extinct.
    pub k_repro: f32,
    pub maturity_age: u32,         // min age before a cell may reproduce (K-mode only)
    pub offspring_endowment: f32,  // energy a K-offspring is born with (provisioning)
    pub repro_cost: f32,           // energy tax the parent pays per offspring, beyond the endowment
    pub k_repro_floor: f32,        // energy the parent must RETAIN after breeding (viability → iteroparity)
    // v6 Phase 2.6 — THE COST OF COGNITION. 0 = anchor (brain cost is flat per tick, bit-identical).
    // >0 makes thinking expensive and SURPRISE (prediction error) set the price: a cell evolves a
    // prediction of next-tick food and pays cognition scaled by how wrong it was → predicting well
    // (being un-surprised by the season) costs less → memory/foresight finally pays in energy.
    pub cognition_cost: f32,       // master switch + intensity (scales the prediction mutation)
    pub cognition_floor: f32,      // min fraction of brain cost paid even with perfect prediction
    pub surprise_scale: f32,       // surprise that saturates the gate to full cost (normalizer)
    // v6 lever #2 — MASS PLASTICITY (within-life somatic size as an open primitive). 0 = anchor
    // (somatic size frozen at genome.size for life → OUT_GROW never read, energy cap stays flat →
    // every physics read is exactly today's → bit-identical). >0 enables within-life grow (energy→mass)
    // / catabolize (mass→energy) via an evolved OUT_GROW drive AND scales the grow-wiring mutation.
    // The body becomes a living variable; storage/dispersal/trophic-switching/reaction-norms are
    // EMERGENT uses selection finds — none pre-decided. Mass already carries its full cost structure
    // (upkeep^1.5, photo^0.667, predation stakes), so this frees an axis, it does not remove a cost.
    pub mass_plasticity: f32,
    pub growth_rate: f32,    // max somatic size added (grow) or shed (catabolize) per tick at full |OUT_GROW|
    pub catabolize_eff: f32, // fraction of shed mass recovered as energy (<1 = lossy remodeling — the real chemistry; discourages free oscillation)
    pub size_max: f32,       // ceiling on realized somatic size (0 → no headroom: size pinned to genome.size = off)
    pub species_dist: f32,
    pub species_every: u64,
    pub sample_every: u64, // P0-B — trait-over-time sampling cadence
}

impl Default for Config {
    fn default() -> Self {
        Config {
            width: 200,
            height: 150,
            region_cols: 10,
            region_rows: 8,
            initial_cells: 600,
            pop_cap: 9000,   // safety ceiling only — energy should limit the population
            max_age: 3000,

            max_speed: 0.45, // low mobility relative to a 200-wide world
            move_cost: 0.012,
            basal_cost: 0.018, // VOLUME upkeep coefficient (× size^volume_exp); calibrated for a size ceiling ~1.4
            brain_cost: 0.0010, // bigger brains cost more → cognition must pay

            photo_gain: 0.22,   // seed-robust coexistence incl. the v3.1 carrion perturbation (D-032; was 0.20 pre-carrion)
            eat_gain: 0.8,      // eating a producer is a concentrated payoff
            mate_cost: 0.20,
            start_energy: 0.5,
            energy_cap: 1.5,
            act_threshold: 0.3,

            // v3 body-plan physics (see canon/THE_CELL.md "Substrate increment v3")
            surface_exp: 0.667,       // photosynthesis ∝ size^(2/3) (surface)
            volume_exp: 1.5,          // upkeep ∝ size^1.5 (superlinear) → autotrophy has a sharp size ceiling
            size_adv_k: 0.8,          // size advantage in the overpower contest
            weapon_cost: 1.2,         // attack upkeep multiplier (producers evolve attack→0)
            membrane_cost: 1.5,       // a fully-armored cell pays extra basal upkeep
            attack_cost: 0.015,       // a real but non-crippling hunt cost per eat attempt
            escape_k: 1.5,            // speed gap competes with the attack-vs-defense margin
            predation_sharpness: 3.0, // graded contest, near-deterministic only at the extremes
            p_max: 0.95,              // even an ideal ambush can miss
            lean_hunting: 0.6,        // barren tiles reward hunting → spatial trophic structure
            plasticity_cost: 0.004,   // small upkeep for the learning machinery → it evolves only when it pays
            // v3.1 carrion → scavengers (D-032) — defaults match rules/world.toml (validated config)
            carrion_decay: 0.05,      // ~14-tick half-life in clean regions; faster where toxic → spatial niche
            carrion_struct: 0.06,     // a body's structural value (gentle: avoids a gen-0 carrion-buffet boom)
            carrion_cap: 3.0,         // a tile can hold a couple of corpses' worth before it stops accruing
            scavenge_gain: 0.4,       // fraction of a pile harvested per eat → enough to feed on, leaves some to share/decay
            carrion_risk: 0.5,        // rot tax on scavenged energy → scavenging is a costed choice, not free upside (decline-able)
            carrion_gut_k: 1.5,       // membrane mitigates rot → a high-membrane/low-attack scavenger body-plan can evolve
            kin_threshold: 0.25,      // affordance C — similar colour = kin (kin recognition substrate already exists)
            kin_share: 0.05,          // gentle: donate 5% of photo gain to adjacent kin (full strength destabilizes — D-030)
            teach_gain: 0.2,          // gentle: vicarious reward near a thriving, signaling kin → guided social learning
            // affordance D — multicellularity (D1)
            adhere_threshold: 0.12,   // CAM expression needed to bond
            bind_tol: 0.15,           // homophilic key match window (like-binds-like)
            bond_radius: 2.0,         // bonding range
            bond_rest: 1.0,           // bonded cells settle ~1 tile apart
            bond_break_len: 4.0,      // beyond this a bond snaps
            bond_cohesion: 0.15,      // spring pulling a stretched bond back → clusters cohere & move as one
            bond_pool_rate: 0.15,     // SHARED FATE (on as of D2) — equalize 15% of an energy gap along each bond;
                                      // now it pays, feeding specialists inside a functional kin-keyed cluster.
            adhesion_cost: 0.02,      // upkeep per unit expressed adhesion → adhering must pay (decline-able)
            max_bonds: 6,             // finite surface — at most 6 partners
            // affordance D — D2 payoff
            cluster_defense_share: 0.35, // a member borrows 35% of clustermates' membrane → group defense
            cluster_defense_cap: 1.0,    // but the shared shield saturates (no invincible blob)
            cluster_overpower_k: 0.35,   // cluster mass lifts effective size in the contest → hunt as a unit
            cluster_overpower_cap: 2.0,  // capped so a giant cluster can't overpower everything
            propagule_size: 12,          // D3: a cluster this big sheds new offspring as free propagules → it reproduces as a unit

            hazard_damage: 0.02,
            n_hazards: 4,
            hazard_radius: 16.0,

            resource_diffusion: 0.0,  // v6/D lever A default = per-tile regrow-to-cap (anchor, bit-identical)
            protein_brain_cost: 0.0,  // v6/D diet→brain default = brain paid in energy (anchor, bit-identical)
            protein_yield: 0.0,       // v6/D diet→brain default = no protein income (anchor)
            resource_source_spacing: 4, // v6/D lever A — denser sources by default (8 starved at low diffusion)
            armament_photo_penalty: 0.0, // v6/D default = no surface competition (anchor, bit-identical)
            dispersal_range: 1.0,     // v6/D1 default = current split spread (anchor, bit-identical)
            patch_mode: 0,            // v6/D HARD spatial lever default = OFF (no dead bands → anchor, bit-identical)
            patch_period: 30,         // garden+gap pitch (only used when patch_mode > 0)
            patch_gap: 6,             // dead-band width
            patch_edge: 3,            // garden tiles within this of a dead band = prey-flux EDGE (else INTERIOR)
            patch_dead_food: 0.0,     // dead-band food fraction (0 = lethal wall; >0 = costly corridor)
            patch_warmup: 0,          // fade-in ramp length (ticks); 0 = no ramp (anchor-safe)
            patch_dead_food_start: 0.5, // soft starting corridor before the ramp hardens to patch_dead_food
            size_perception_k: 0.0,   // size→perception default = OFF (sensing radius always 1 → anchor)
            mutation_scale: 1.0,      // v7 world mutagenicity default = 1× (branch skipped → anchor, bit-identical)
            mode_spread_floor: 0.0,   // v7 viability floor default = OFF (anchor; pure reporting anyway)
            mode_pop_floor: 0,        // v7 viability floor default = OFF (anchor; pure reporting anyway)
            perception_cost: 0.0,     // far-sight tax default = OFF (anchor-safe)

            year_len: 1500,
            season_phase_spread: 0.0, // v5 default = pre-v5 behavior (synchronized global season)
            season_bite: 0.0,         // v5 default = pre-v5 winter depth (floor 0.1, 1× ) — anchor-safe
            season_onset: 0.0,        // bootstrap default = smooth sine onset (branch skipped) — anchor-safe
            season_warmup: 0,         // Stage C founding warmup length (ticks); 0 = off (branch skipped) — anchor-safe
            season_amp: 1.0,          // seasonal amplitude default = full (winter as today) — anchor-safe; 0 = flat world
            sensorium: 0.0,           // v5 default = OFF (bit-identical to G1a); turn on per run to evolve senses
            receptor_cost: 0.0008,    // ≈ a connection's worth of upkeep per open sense (decline-able)
            receptor_max_radius: 6.0, // locality bound on a single receptor's reach (tiles)
            morphology: 0.0,          // v6 Stage C default = OFF (root-only bodies; bit-identical anchor)
            morphology_cost: 0.0015,  // price per sensor extent-unit (range^1.5); only bites when parts exist
            innate_food_blind: 0.0,   // 1c default = innate food gradient ON (anchor, bit-identical)
            sensor_knockout: 0.0,     // 1c default = sensors deliver real readings (control)
            k_repro: 0.0,             // Phase 2.5 default = OFF (today's r-split, bit-identical anchor)
            maturity_age: 60,         // K-mode: must survive ~4× the r-strategist mean life to breed
            offspring_endowment: 0.4, // K-mode: a provisioned juvenile (vs an r-clone's half-of-parent)
            repro_cost: 0.2,          // K-mode: the metabolic tax of a kid (beyond provisioning)
            k_repro_floor: 0.3,       // K-mode: parent keeps this much → it lives on to breed again
            cognition_cost: 0.0,      // Phase 2.6 default = OFF (flat brain cost, bit-identical anchor)
            cognition_floor: 0.25,    // even a perfect predictor pays 25% (cached cognition isn't free)
            surprise_scale: 0.3,      // prediction error that saturates cognition to full price
            mass_plasticity: 0.0,     // lever #2 default = OFF (somatic size frozen at birth → anchor, bit-identical)
            growth_rate: 0.0,         // max mass remodeled per tick (only bites when mass_plasticity > 0)
            catabolize_eff: 0.0,      // shed-mass→energy recovery fraction (lossy <1 once lever is on)
            size_max: 0.0,            // realized-size ceiling (0 = no headroom → size stays at genome.size)
            species_dist: 0.45,
            species_every: 300,
            sample_every: 200,
        }
    }
}

pub struct World {
    pub cfg: Config,
    pub tick: u64,
    pub seed: u64,
    pub rng: Rng,
    pub season: f32,

    pub energy: Vec<f32>,        // per-tile energy field
    energy_buf: Vec<f32>,        // v6/D lever A — scratch buffer for the conservative diffusion pass (read-old/write-new)
    pub carrion: Vec<f32>,       // per-tile dead-biomass field (v3.1) — deposited by death, decays, eaten by scavengers
    pub regions: Vec<WorldDNA>,  // region grid (World DNA)
    pub region_of: Vec<u16>,     // tile → region index
    pub hazards: Vec<(f32, f32, f32, f32)>, // drifting zones: x,y,radius,strength

    pub cells: Vec<Cell>,
    pub next_id: u32,
    pub stats: Stats,
    pub history: Vec<Sample>, // P0-B — trait-over-time samples (CLI CSV + viewer chart)

    occ: Vec<Vec<u32>>, // tile → cell indices (rebuilt each tick)
}

impl World {
    pub fn new(seed: u64) -> Self {
        Self::with_config(seed, Config::default())
    }

    #[inline]
    pub fn ncells_grid(&self) -> usize {
        self.cfg.width * self.cfg.height
    }
    #[inline]
    pub fn alive_count(&self) -> usize {
        self.cells.iter().filter(|c| c.alive).count()
    }
    #[inline]
    fn tile(&self, x: f32, y: f32) -> usize {
        let w = self.cfg.width;
        let h = self.cfg.height;
        let xi = (x.floor() as isize).rem_euclid(w as isize) as usize;
        let yi = (y.floor() as isize).rem_euclid(h as isize) as usize;
        yi * w + xi
    }

    pub fn with_config(seed: u64, cfg: Config) -> Self {
        Self::with_config_bank(seed, cfg, &[])
    }

    /// Seed the soup from a bank of saved genomes (cycled), random-filling the rest.
    pub fn with_config_bank(seed: u64, cfg: Config, bank: &[Genome]) -> Self {
        let n = cfg.width * cfg.height;
        let mut w = World {
            cfg,
            tick: 0,
            seed,
            rng: Rng::new(seed),
            season: 0.0,
            energy: vec![0.0; n],
            energy_buf: vec![0.0; n], // v6/D — diffusion scratch (unused at the anchor)
            carrion: vec![0.0; n], // starts clean — only death fills it
            regions: Vec::new(),
            region_of: vec![0; n],
            hazards: Vec::new(),
            cells: Vec::new(),
            next_id: 0,
            stats: Stats::default(),
            history: Vec::new(),
            occ: (0..n).map(|_| Vec::new()).collect(),
        };
        w.generate(bank);
        w.sample_history(); // tick-0 baseline
        w
    }

    /// Top-k alive genomes by brain complexity — what to save into a seed bank.
    pub fn interesting_genomes(&self, k: usize) -> Vec<Genome> {
        let mut v: Vec<&Cell> = self.cells.iter().filter(|c| c.alive).collect();
        v.sort_by(|a, b| b.genome.brain.complexity().cmp(&a.genome.brain.complexity()));
        v.iter().take(k).map(|c| c.genome.clone()).collect()
    }

    fn generate(&mut self, bank: &[Genome]) {
        let cfg = self.cfg;
        let (w, h) = (cfg.width, cfg.height);

        // World DNA per region — varied, some lush/calm, some barren/radioactive.
        let nreg = cfg.region_cols * cfg.region_rows;
        for _ in 0..nreg {
            let barren = self.rng.next_f32();
            self.regions.push(WorldDNA {
                energy_richness: (0.2 + (1.0 - barren) * 0.9).clamp(0.1, 1.2),
                regrow: self.rng.range_f(0.004, 0.02),
                harshness: self.rng.range_f(0.0, 0.8),
                toxicity: (barren * 0.4).min(0.4),
                mutation_radiation: self.rng.range_f(0.0, 2.0) * barren, // barren = cradle of mutation
            });
        }
        // map tiles → regions
        for y in 0..h {
            for x in 0..w {
                let rx = x * cfg.region_cols / w;
                let ry = y * cfg.region_rows / h;
                self.region_of[y * w + x] = (ry * cfg.region_cols + rx) as u16;
            }
        }
        // seed the energy field near each region's cap
        for i in 0..w * h {
            let r = self.regions[self.region_of[i] as usize];
            self.energy[i] = r.energy_richness * 0.6;
        }
        // drifting hazards
        for _ in 0..cfg.n_hazards {
            let hx = self.rng.range_f(0.0, w as f32);
            let hy = self.rng.range_f(0.0, h as f32);
            let str_ = self.rng.range_f(0.5, 1.0);
            self.hazards.push((hx, hy, cfg.hazard_radius, str_));
        }
        // seed the soup: bank genomes first (cycled), then random fill
        for k in 0..cfg.initial_cells {
            let x = self.rng.range_f(0.0, w as f32);
            let y = self.rng.range_f(0.0, h as f32);
            let g = if !bank.is_empty() {
                bank[k % bank.len()].clone()
            } else {
                Genome::random(&mut self.rng)
            };
            let id = self.next_id;
            self.next_id += 1;
            let mut c = Cell::new(id, NO_PARENT, 0, x, y, cfg.start_energy, g);
            c.lineage = id; // each founder seeds a distinct lineage tag (inherited, never mutates)
            self.cells.push(c);
        }
    }

    // toroidal helpers -----------------------------------------------------
    #[inline]
    fn wrap(v: f32, n: f32) -> f32 {
        let mut r = v % n;
        if r < 0.0 {
            r += n;
        }
        r
    }
    #[inline]
    fn tor_delta(d: f32, n: f32) -> f32 {
        if d > n * 0.5 {
            d - n
        } else if d < -n * 0.5 {
            d + n
        } else {
            d
        }
    }

    fn hazard_at(&self, x: f32, y: f32) -> f32 {
        let (w, h) = (self.cfg.width as f32, self.cfg.height as f32);
        let mut haz = self.regions[self.region_of[self.tile(x, y)] as usize].toxicity;
        for &(hx, hy, r, s) in &self.hazards {
            let dx = Self::tor_delta(x - hx, w);
            let dy = Self::tor_delta(y - hy, h);
            let d = (dx * dx + dy * dy).sqrt();
            if d < r {
                haz += s * (1.0 - d / r);
            }
        }
        haz
    }

    // the tick -------------------------------------------------------------
    pub fn step(&mut self) {
        let cfg = self.cfg;
        let (wf, hf) = (cfg.width as f32, cfg.height as f32);

        // 1. season + hazard drift
        let phase = (self.tick % cfg.year_len) as f32 / cfg.year_len as f32;
        self.season = (phase * std::f32::consts::TAU).sin();
        // v5 / G1a: per-region LOCAL winter. A latitude-like phase offset makes winter sweep across
        // the map as a wave, so the productive zone recurs in a repeating path each year (the lever
        // that lets migration/anticipation pay). `season_phase_spread == 0` → every region's phase is
        // the global phase → region_winter == the old global winter for all regions → bit-identical
        // to pre-v5. Precomputed per region (≈80), not per tile, so it's cheap.
        let nreg = self.regions.len();
        let mut region_winter = vec![0.0f32; nreg];
        // Stage C founding warmup: eff_amp ramps 0→season_amp over the first `season_warmup` ticks, then
        // holds at season_amp exactly. season_warmup==0 → eff_amp == season_amp (bit-identical anchor).
        let eff_amp = if cfg.season_warmup > 0 && self.tick < cfg.season_warmup {
            cfg.season_amp * (self.tick as f32 / cfg.season_warmup as f32)
        } else {
            cfg.season_amp
        };
        for r in 0..nreg {
            let ry = (r / cfg.region_cols) as f32;
            let latfrac = if cfg.region_rows > 1 { ry / cfg.region_rows as f32 } else { 0.0 };
            let local_phase = phase + cfg.season_phase_spread * latfrac;
            let local_season = (local_phase * std::f32::consts::TAU).sin();
            // season_amp scales the winter envelope: 1.0 = today (bit-identical), 0.0 = flat world.
            region_winter[r] = (-local_season).max(0.0) * eff_amp;
            // bootstrap: sharpen winter's leading edge → abrupt onset. season_onset==0 skips this branch
            // entirely (powf is never called) → bit-identical to pre-bootstrap (anchor-safe). Exponent
            // 1/(1+onset) ∈ (0,1) lifts small winter values fast, so winter slams on early and stays deep.
            if cfg.season_onset > 0.0 {
                region_winter[r] = region_winter[r].powf(1.0 / (1.0 + cfg.season_onset));
            }
        }
        for z in self.hazards.iter_mut() {
            z.0 = Self::wrap(z.0 + (((z.0 as i64).wrapping_mul(31) % 7) as f32 - 3.0) * 0.02, wf);
            z.1 = Self::wrap(z.1 + (((z.1 as i64).wrapping_mul(17) % 7) as f32 - 3.0) * 0.02, hf);
        }

        // 2. regrow the energy field per region World DNA (harsh regions suffer winter)
        // v5 / G1b.3 — the seasonal BITE. season_bite=0 → floor 0.1 + depth 1× = pre-v5 (anchor).
        // As bite rises, winter cuts deeper (depth) and the productivity floor drops toward 0, so a
        // harsh region in its winter becomes a food desert → sitting starves, tracking pays.
        let bite = cfg.season_bite;
        let winter_floor = (0.1 * (1.0 - bite)).max(0.0);
        let winter_depth = 1.0 + bite * 2.0;
        let rdiff = cfg.resource_diffusion;
        if rdiff <= 0.0 {
            // ANCHOR: per-tile regrow toward the regional cap (bit-identical to pre-v6/D).
            // patch_mode>0 overlays HARD dead bands: those tiles are forced to 0 energy (no food),
            // so a finite-energy cell starves crossing them → gardens become committed refugia.
            // When patch_mode==0 the dead-band branch is never entered → the float math below is
            // the exact original expression → anchor bit-identical.
            let patch = cfg.patch_mode > 0;
            let w = cfg.width;
            // fade-in: ramp dead-band food from start → target over patch_warmup ticks (then hold target).
            let dead_food = if cfg.patch_warmup > 0 && self.tick < cfg.patch_warmup {
                let frac = self.tick as f32 / cfg.patch_warmup as f32;
                cfg.patch_dead_food_start + (cfg.patch_dead_food - cfg.patch_dead_food_start) * frac
            } else {
                cfg.patch_dead_food
            };
            for i in 0..self.ncells_grid() {
                let ridx = self.region_of[i] as usize;
                let r = self.regions[ridx];
                let seasonmod = (1.0 - r.harshness * region_winter[ridx] * winter_depth).clamp(winter_floor, 1.0);
                if patch && patch_class(i % w, i / w, cfg.patch_period, cfg.patch_gap, cfg.patch_edge) == 0 {
                    // DEAD BAND: a costly corridor capped at a fraction of the regional cap
                    // (0 = lethal wall). Excess energy bleeds down to that low cap, then regrows to it.
                    let cap = r.energy_richness * dead_food;
                    if self.energy[i] > cap {
                        self.energy[i] = cap;
                    } else if self.energy[i] < cap {
                        self.energy[i] = (self.energy[i] + r.regrow * cap * seasonmod).min(cap);
                    }
                    continue;
                }
                let cap = r.energy_richness;
                if self.energy[i] < cap {
                    self.energy[i] = (self.energy[i] + r.regrow * cap * seasonmod).min(cap);
                }
            }
        } else {
            // LEVER A: diffusion-limited finite energy. Inject the regional flux at SPARSE sources
            // (a coarse grid, flux conserved by scaling each source by the block area), then run a
            // conservative 4-neighbour diffusion pass. Energy only reaches non-source tiles by
            // diffusing — so LOW rdiff leaves persistent rich source-cores + lean peripheries
            // (spatial refugia), HIGH rdiff homogenizes toward a well-mixed field (monoculture).
            let src_spacing = cfg.resource_source_spacing.max(1);
            let (w, h) = (cfg.width, cfg.height);
            for i in 0..self.ncells_grid() {
                let ridx = self.region_of[i] as usize;
                let r = self.regions[ridx];
                let seasonmod = (1.0 - r.harshness * region_winter[ridx] * winter_depth).clamp(winter_floor, 1.0);
                let cap = r.energy_richness;
                let (xi, yi) = (i % w, i / w);
                if xi % src_spacing == 0 && yi % src_spacing == 0 {
                    let influx = r.regrow * cap * seasonmod * (src_spacing * src_spacing) as f32;
                    self.energy[i] = (self.energy[i] + influx).min(cap);
                }
            }
            // conservative diffusion: read old field, write new into a scratch buffer (order-independent).
            let mut buf = std::mem::take(&mut self.energy_buf);
            if buf.len() != self.energy.len() {
                buf = vec![0.0; self.energy.len()];
            }
            {
                let e = &self.energy;
                for yi in 0..h {
                    for xi in 0..w {
                        let i = yi * w + xi;
                        let lap = e[yi * w + (xi + w - 1) % w]
                            + e[yi * w + (xi + 1) % w]
                            + e[((yi + h - 1) % h) * w + xi]
                            + e[((yi + 1) % h) * w + xi]
                            - 4.0 * e[i];
                        buf[i] = e[i] + rdiff * 0.25 * lap;
                    }
                }
            }
            std::mem::swap(&mut self.energy, &mut buf);
            self.energy_buf = buf; // retains the old field's allocation for reuse next tick
        }
        // v3.1: carrion rots on a World-DNA clock — faster in toxic regions (a corpse keeps longer
        // where it's cold/clean). Independent of the energy model, so it always runs (and at the
        // anchor the per-tile math is identical to the pre-v6/D single combined loop).
        for i in 0..self.ncells_grid() {
            if self.carrion[i] > 1e-5 {
                let r = self.regions[self.region_of[i] as usize];
                self.carrion[i] *= 1.0 - (cfg.carrion_decay * (1.0 + r.toxicity)).min(1.0);
            }
        }

        // 3. detach cells; build view snapshot + occupancy
        let mut cells = std::mem::take(&mut self.cells);
        let snap: Vec<CellView> = cells
            .iter()
            .map(|c| CellView {
                x: c.x,
                y: c.y,
                size: c.size, // realized somatic size — the body others perceive & contest (lever #2)
                cr: c.genome.col_r,
                cg: c.genome.col_g,
                cb: c.genome.col_b,
                membrane: c.genome.membrane,
                signal: c.signal,
                last_gain: c.last_gain,
            })
            .collect();
        for t in self.occ.iter_mut() {
            t.clear();
        }
        for (i, c) in cells.iter().enumerate() {
            if c.alive {
                let t = self.tile(c.x, c.y);
                self.occ[t].push(i as u32);
            }
        }
        // affordance D: map cell id → index for this tick, so bonds (stored by stable id)
        // resolve to current positions. Used only for .get() lookups → determinism-safe.
        let mut id_to_idx: std::collections::HashMap<u32, usize> =
            std::collections::HashMap::with_capacity(cells.len());
        for (i, c) in cells.iter().enumerate() {
            if c.alive {
                id_to_idx.insert(c.id, i);
            }
        }
        // affordance D (D3): cluster sizes (from this tick's stable labels) → used for CONTACT
        // INHIBITION (a full organism stops accreting new cells) and the propagule decision.
        let mut cluster_size: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        for c in cells.iter().filter(|c| c.alive) {
            *cluster_size.entry(c.cluster).or_insert(0) += 1;
        }

        let thr = cfg.act_threshold;
        let mut predation: Vec<(usize, usize)> = Vec::new();
        let mut kin_shares: Vec<(usize, f32)> = Vec::new(); // affordance C — kin photo donations, applied after the loop
        let mut wants_mate: Vec<usize> = Vec::new();
        let mut wants_split: Vec<usize> = Vec::new();

        // 4. per-cell: sense → think → act → metabolize → maybe die
        for i in 0..cells.len() {
            if !cells[i].alive {
                continue;
            }
            let (cx, cy) = (cells[i].x, cells[i].y);
            let here = self.tile(cx, cy);
            // lever #2: this cell's tank capacity ∝ its realized size (flat at the anchor). Computed
            // once at tick-start size; growth this tick takes effect next tick.
            let cap_i = eff_cap(&cfg, cells[i].size, cells[i].genome.size);

            // --- senses ---
            let mut inp = [0.0f32; N_SENSORS];
            inp[0] = 1.0; // bias
            inp[1] = (cells[i].energy / cap_i).min(1.0);
            inp[2] = (cells[i].age as f32 / cfg.max_age as f32).min(1.0);
            inp[3] = self.energy[here];
            // v6 Phase 2.6: SURPRISE — compare last tick's prediction of "this tick's food_here"
            // against what actually arrived, leaky-averaged. Drives the cognition cost below: a cell
            // whose predictions hold pays less to think. Somatic; cognition off → untouched (anchor).
            if cfg.cognition_cost > 0.0 {
                let surprise = (cells[i].pred - inp[3]).abs();
                cells[i].surprise_ema = 0.9 * cells[i].surprise_ema + 0.1 * surprise;
            }
            // v6 Stage C (1c) — the innate FOOD-DIRECTION gradient. Blinding it (innate_food_blind>0)
            // leaves the cell able to feel food on its OWN tile (inp[3]) but NOT which way food lies,
            // so an evolved directional energy-sensor becomes the only path up the gradient → sensing
            // PAYS (the cure for Stage-1b's decline). 0 = anchor (the innate gradient, bit-identical).
            if cfg.innate_food_blind > 0.0 {
                // ATTENUATE the innate gradient by the blind fraction (not zero it) — founders keep a
                // weak innate sense so they don't all starve before evolution grows eyes, but an
                // evolved sensor still pays the difference. blind=1 → fully blind; 0.7 → 30% innate.
                let k = 1.0 - cfg.innate_food_blind.min(1.0);
                inp[4] = (self.energy[self.tile(cx + 1.0, cy)] - self.energy[self.tile(cx - 1.0, cy)]) * k;
                inp[5] = (self.energy[self.tile(cx, cy + 1.0)] - self.energy[self.tile(cx, cy - 1.0)]) * k;
            } else {
                inp[4] = self.energy[self.tile(cx + 1.0, cy)] - self.energy[self.tile(cx - 1.0, cy)];
                inp[5] = self.energy[self.tile(cx, cy + 1.0)] - self.energy[self.tile(cx, cy - 1.0)];
            }
            inp[6] = self.hazard_at(cx + 1.0, cy) - self.hazard_at(cx - 1.0, cy);
            inp[7] = self.hazard_at(cx, cy + 1.0) - self.hazard_at(cx, cy - 1.0);

            // nearest other within the perception neighbourhood. Radius scales with body size when
            // size_perception_k > 0 (bigger = sees farther); k=0 → radius 1 = the 3×3, bit-identical.
            let prange: i32 = if cfg.size_perception_k > 0.0 {
                (1.0 + cfg.size_perception_k * (cells[i].size - 1.0).max(0.0))
                    .round()
                    .clamp(1.0, 4.0) as i32
            } else {
                1
            };
            let mut best: Option<usize> = None;
            let mut bestd = f32::MAX;
            let mut crowd = 0.0f32;
            for ddy in -prange..=prange {
                for ddx in -prange..=prange {
                    let t = self.tile(cx + ddx as f32, cy + ddy as f32);
                    for &j in &self.occ[t] {
                        let j = j as usize;
                        if j == i {
                            continue;
                        }
                        crowd += 1.0;
                        let dx = Self::tor_delta(snap[j].x - cx, wf);
                        let dy = Self::tor_delta(snap[j].y - cy, hf);
                        let d = dx * dx + dy * dy;
                        if d < bestd {
                            bestd = d;
                            best = Some(j);
                        }
                    }
                }
            }
            if let Some(j) = best {
                let dx = Self::tor_delta(snap[j].x - cx, wf);
                let dy = Self::tor_delta(snap[j].y - cy, hf);
                let dist = bestd.sqrt().max(0.001);
                inp[8] = dx / dist;
                inp[9] = dy / dist;
                inp[10] = (1.0 - dist / 4.0).max(0.0);
                inp[11] = (snap[j].size - cells[i].size).clamp(-1.0, 1.0); // realized vs realized (lever #2)
                inp[12] = ((snap[j].cr - cells[i].genome.col_r).abs()
                    + (snap[j].cg - cells[i].genome.col_g).abs()
                    + (snap[j].cb - cells[i].genome.col_b).abs())
                    / 3.0;
                inp[13] = snap[j].signal;
            }
            inp[14] = (crowd / 8.0).min(1.0);

            // --- within-life plasticity: learn from last tick's energy outcome (affordance B) ---
            // Reward-modulated Hebbian rule (a three-factor rule). reward = energy change since the
            // last tick, which captures everything (photo, predation, costs, hazards). The learned
            // overlay is SOMATIC and never inherited (offspring are born with plastic = 0).
            let lr = cells[i].genome.learning_rate;
            // affordance C — guided teaching: a vicarious reward when the nearest neighbour is a
            // KIN that fed well last tick AND is signalling. The teacher "guides" via its signal;
            // the learner's own plasticity (B) does the learning, reinforcing what it just did near
            // a thriving kin. (Reads last-tick values from the snapshot → order-independent.)
            let teaching = if lr > 1e-4 && cfg.teach_gain > 0.0 {
                match best {
                    Some(j) if is_kin(&cells[i].genome, &snap[j], cfg.kin_threshold) => {
                        cfg.teach_gain * snap[j].signal.max(0.0) * snap[j].last_gain.max(0.0)
                    }
                    _ => 0.0,
                }
            } else {
                0.0
            };
            let mut plastic = std::mem::take(&mut cells[i].plastic);
            let mut elig = std::mem::take(&mut cells[i].elig);
            if lr > 1e-4 {
                let reward = (cells[i].energy - cells[i].prev_energy) + teaching;
                for k in 0..plastic.len() {
                    plastic[k] =
                        (plastic[k] + lr * reward * elig[k]).clamp(-PLASTIC_CLAMP, PLASTIC_CLAMP);
                }
            }
            cells[i].prev_energy = cells[i].energy;

            // --- v5/G: sample the FREE sensorium. Each receptor is an UNLABELED tap on a raw
            // physical field at its evolved offset (clamped to the locality bound). The brain gets
            // numbers with no labels — meaning is read off post-hoc (G2). No RNG, read-only → safe.
            // v5/G1b.2: a receptor with tau>0 returns a leaky-memory EMA of its reading (a "memory
            // of the field") instead of the instantaneous value → the substrate for a clock.
            let mut recv_ema = std::mem::take(&mut cells[i].recv_ema);
            let recv_vals: Vec<f32> = {
                let recv = &cells[i].genome.brain.receptors;
                if recv_ema.len() != recv.len() { recv_ema = vec![0.0; recv.len()]; }
                let maxr = cfg.receptor_max_radius;
                recv.iter().enumerate().map(|(j, r)| {
                    if !r.enabled { return 0.0; }
                    let t = self.tile(cx + r.dx.clamp(-maxr, maxr), cy + r.dy.clamp(-maxr, maxr));
                    let raw = match r.field {
                        0 => self.energy[t],
                        1 => self.carrion[t],
                        2 => self.occ[t].len() as f32 / 8.0, // occupancy/biomass, gently normalized
                        _ => self.regions[self.region_of[t] as usize].toxicity, // field 3 = toxicity
                    } * r.gain;
                    if r.tau > 0.0 {
                        recv_ema[j] = r.tau * recv_ema[j] + (1.0 - r.tau) * raw; // leaky memory at timescale ~1/(1−tau)
                        recv_ema[j]
                    } else {
                        raw // instantaneous (G1b.1 spatial sense)
                    }
                }).collect()
            };
            cells[i].recv_ema = recv_ema;

            // --- v6 Stage C: sample each active SENSOR PART's cone → drive its brain node ---
            // Body-relative geometry (heading + the part's mount/look angle) resolved in fixed-point
            // (the trig LUT), the field aggregated over the cone's tiles. A sensor's value comes
            // ENTIRELY from where it points and how far it reaches — never a coded per-type rule.
            // Gated on `morphology` so a root-only world builds an EMPTY vec → brain_eval is
            // bit-identical to the pre-morphology anchor. Read-only, no RNG → determinism-safe.
            let sensor_drives: Vec<(u16, f32)> = if cfg.morphology > 0.0 {
                let heading = cells[i].genome.morph.heading;
                let mut sd = Vec::new();
                for p in &cells[i].genome.morph.parts {
                    if !p.active || p.ptype != PT_SENSOR {
                        continue;
                    }
                    let offs = p.sensor_offsets(heading);
                    if offs.is_empty() {
                        continue;
                    }
                    let mut sum = 0.0f32;
                    for (dx, dy) in &offs {
                        let t = self.tile(cx + *dx as f32, cy + *dy as f32);
                        sum += match p.field {
                            0 => self.energy[t],
                            1 => self.carrion[t],
                            2 => self.occ[t].len() as f32 / 8.0,
                            _ => self.regions[self.region_of[t] as usize].toxicity,
                        };
                    }
                    // knockout test: keep the sensor (and its upkeep cost) but deliver a DEAD reading
                    // (0) to the brain → isolates whether the sensor's INFORMATION is load-bearing.
                    let val = if cfg.sensor_knockout > 0.0 { 0.0 } else { (sum / offs.len() as f32) * p.gain };
                    sd.push((p.node, val));
                }
                sd
            } else {
                Vec::new()
            };

            // --- think (evolved brain + learned overlay) ---
            let mut act = std::mem::take(&mut cells[i].act);
            brain_eval(&cells[i].genome.brain, &mut act, &inp, &plastic, &recv_vals, &sensor_drives);

            let mx = act[OUT_MOVE_X].clamp(-1.0, 1.0);
            let my = act[OUT_MOVE_Y].clamp(-1.0, 1.0);
            let do_eat = act[OUT_EAT] > thr;
            let do_mate = act[OUT_MATE] > thr;
            let do_split = act[OUT_SPLIT] > thr;
            cells[i].signal = act[OUT_SIGNAL].clamp(-1.0, 1.0);
            // affordance D: CAM expression this tick. Realistic cadherins are CONSTITUTIVE
            // (a baseline set by the gene) and brain-REGULATED (up/down around it): the gene
            // is the primary driver (so adhesion can bootstrap by selection on the gene), the
            // brain modulates via OUT_ADHERE and can fully withdraw (release) at −1.
            // expr = adhesion · clamp01(0.5 + 0.5·OUT_ADHERE) ∈ [0, adhesion].
            cells[i].adhere_expr =
                cells[i].genome.adhesion * (0.5 + 0.5 * act[OUT_ADHERE]).clamp(0.0, 1.0);

            // accrue eligibility from this tick's activations (decaying pre×post trace)
            if lr > 1e-4 {
                for (k, c) in cells[i].genome.brain.conns.iter().enumerate() {
                    elig[k] = ELIG_DECAY * elig[k]
                        + (1.0 - ELIG_DECAY) * act[c.from as usize] * act[c.to as usize];
                }
            }
            // v6 Phase 2.6: store this tick's PREDICTION of next-tick food_here (the predict node's
            // activation) → next tick's surprise is measured against it. predict_node==0 → no
            // predictor yet (pred stays 0 → full surprise → full cognition price, the un-evolved state).
            if cfg.cognition_cost > 0.0 {
                let pn = cells[i].genome.predict_node as usize;
                if pn != 0 && pn < act.len() {
                    cells[i].pred = act[pn];
                }
            }
            cells[i].act = act;
            cells[i].plastic = plastic;
            cells[i].elig = elig;

            // --- move (top speed falls with size: small = nimble → escape) ---
            // lever #2: the SOMATIC (realized) size — the body that acts is the body that pays. This
            // one local flows into top speed, move cost, photo surface, and upkeep (volume). At the
            // anchor cell.size == genome.size for life → every downstream value is bit-identical.
            let size = cells[i].size;
            let top = cfg.max_speed / size.sqrt();
            // affordance D: cohesion — each bond is a spring that pulls toward its partner
            // when stretched beyond rest length. Read from the start-of-tick snapshot (order-
            // independent). Realized motion = brain intent + bond forces, capped at top speed,
            // so a bonded cluster moves semi-as-one (which Λ then reads as a coordinated self).
            let (mut cvx, mut cvy) = (0.0f32, 0.0f32);
            if !cells[i].bonds.is_empty() {
                for k in 0..cells[i].bonds.len() {
                    let pid = cells[i].bonds[k];
                    if let Some(&pj) = id_to_idx.get(&pid) {
                        let dx = Self::tor_delta(snap[pj].x - cx, wf);
                        let dy = Self::tor_delta(snap[pj].y - cy, hf);
                        let d = (dx * dx + dy * dy).sqrt();
                        if d > cfg.bond_rest {
                            let f = cfg.bond_cohesion * (d - cfg.bond_rest) / d.max(1e-3);
                            cvx += f * dx;
                            cvy += f * dy;
                        }
                    }
                }
            }
            let mut vx = mx * top + cvx;
            let mut vy = my * top + cvy;
            let sp = (vx * vx + vy * vy).sqrt();
            if sp > top {
                vx *= top / sp;
                vy *= top / sp;
            }
            cells[i].x = Self::wrap(cx + vx, wf);
            cells[i].y = Self::wrap(cy + vy, hf);
            cells[i].speed = (vx * vx + vy * vy).sqrt(); // realized speed → the predation escape contest
            cells[i].vx = vx;
            cells[i].vy = vy; // direction → the integration detector
            let move_spent = (vx.abs() + vy.abs()) * size * cfg.move_cost;

            // --- metabolism: photosynthesis (SURFACE process) ---
            // v3: harvest ∝ size^surface_exp (surface) while upkeep ∝ size (volume),
            // so a big body cannot live on sun and must hunt (D-026). Anyone can
            // photosynthesize; whether it sustains you depends on your size.
            let nt = self.tile(cells[i].x, cells[i].y);
            let surface = size.powf(cfg.surface_exp);
            // v6/D — surface-allocation generalism cost: weaponry/armor displace light-harvesting
            // surface, so an armed/armored cell harvests less sun (a weapon costs you light). At
            // penalty=0 the factor is exactly 1.0 → bit-identical anchor. Authors the trade-off
            // (mixotrophy stays possible, just priced); never bans it.
            let armament = cells[i].genome.attack + cells[i].genome.membrane;
            let light_frac = (1.0 - cfg.armament_photo_penalty * armament).clamp(0.0, 1.0);
            let want = surface * self.energy[nt] * cfg.photo_gain * light_frac;
            let got = want.min(cap_i - cells[i].energy).max(0.0);
            cells[i].energy += got;
            self.energy[nt] = (self.energy[nt] - got).max(0.0);
            cells[i].last_feed = if got > 1e-4 { FEED_PHOTO } else { FEED_NONE };
            cells[i].last_gain = got; // feeding success this tick (predation adds at resolution)

            // affordance C — kin photo-sharing: donate a slice of the harvest to an adjacent kin.
            // This is the inclusive-fitness payoff that lets cooperation/teaching pay (a teacher
            // whose guided kin thrive gets fed back); applied after the loop for determinism.
            if cfg.kin_share > 0.0 && got > 1e-5 {
                if let Some(j) = best {
                    if is_kin(&cells[i].genome, &snap[j], cfg.kin_threshold) {
                        let donate = cfg.kin_share * got;
                        cells[i].energy -= donate;
                        kin_shares.push((j, donate));
                    }
                }
            }

            // --- eat / predation / scavenge (consumer) ---
            if do_eat {
                // v3.1 SCAVENGE: harvest carrion from the current tile — dead biomass is
                // re-edible. No weapon, no size advantage needed (you don't fight a corpse),
                // so this opens a third niche to small, low-attack cells. It is recycling,
                // not a new source: carrion only exists because something died here.
                let cn = self.carrion[nt];
                if cn > 1e-4 {
                    let want = cn * cfg.scavenge_gain;
                    let got = want.min(cap_i - cells[i].energy).max(0.0);
                    if got > 1e-5 {
                        self.carrion[nt] = (self.carrion[nt] - got).max(0.0);
                        // ROT GAMBLE — scavenging is NOT free (so evolution can decline it, like
                        // predation). Eating dead biomass costs a toxicity/pathogen tax, amplified
                        // in toxic regions (World DNA) and mitigated by membrane (a rot-tolerant gut).
                        // → scavenging pays only in clean/death-dense conditions for the right body;
                        // a bare cell in a toxic region is poisoned and is selected away from it.
                        let region_tox = self.regions[self.region_of[nt] as usize].toxicity;
                        let rot = got * cfg.carrion_risk * (1.0 + region_tox)
                            / (1.0 + cells[i].genome.membrane * cfg.carrion_gut_k);
                        let net = got - rot;
                        cells[i].energy += net;
                        if net > 1e-5 {
                            cells[i].last_feed = FEED_SCAVENGE; // predation below may overwrite (predation > scavenge > photo)
                            cells[i].last_gain += net;
                            // v6/D diet→brain: carrion is protein too (a brainless decomposer can exist).
                            cells[i].protein = (cells[i].protein + net * cfg.protein_yield).min(PROTEIN_CAP);
                        }
                    }
                }
                // PREDATION. The energy field is the producers' resource
                // (harvested by photosynthesis above). Predators get energy only
                // by eating other cells — so they depend on prey existing and can
                // never fully take over (a predator-only world starves itself).
                //
                // P0-A: firing eat is an ATTEMPT, not a kill. Outcome is contested
                // at resolution (mouth vs membrane vs a speed-escape term). The
                // attempt costs energy whether or not it lands → indiscriminate
                // hunting is selected against; hunting must pay.
                if let Some(j) = best {
                    cells[i].energy -= cfg.attack_cost;
                    predation.push((i, j));
                }
            }
            if do_mate && cells[i].energy > cfg.mate_cost * 1.5 {
                wants_mate.push(i);
            }
            if do_split && cells[i].energy > cells[i].genome.split_threshold * cap_i {
                wants_split.push(i);
            }

            // --- costs + hazard + age ---
            // v3: upkeep ∝ VOLUME (size), surcharged by defense (membrane) and
            // weaponry (attack) — both are real investments, so producers shed
            // weapons and predators pay to keep them.
            let complexity = cells[i].genome.brain.complexity() as f32;
            // v6 Phase 2.6: the COGNITION GATE — scale brain cost by surprise. A perfect predictor
            // pays `cognition_floor ×`; a maximally-surprised cell pays full freight. 1.0 (exactly)
            // when cognition is off → `brain_cost * complexity * 1.0 == brain_cost * complexity` →
            // anchor bit-identical.
            let brain_gate = if cfg.cognition_cost > 0.0 {
                cfg.cognition_floor
                    + (1.0 - cfg.cognition_floor)
                        * (cells[i].surprise_ema / cfg.surprise_scale.max(1e-6)).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let membrane = cells[i].genome.membrane;
            let attack = cells[i].genome.attack;
            let damage = self.hazard_at(cells[i].x, cells[i].y) * cfg.hazard_damage;
            // v6/D diet→brain: brain + learning upkeep is paid in PROTEIN under the lever. Only
            // ELABORATION above the reactive I/O baseline plus learning needs protein, so a brainless
            // reactive autotroph stays viable on sunlight while a big-brained learner must eat (only
            // meat yields protein). One body cannot span both. The anchor branch reproduces the EXACT
            // original cost summation order so it stays bit-identical (float add is not associative).
            if cfg.protein_brain_cost > 0.0 {
                let cost_body = cfg.basal_cost * cells[i].genome.basal * size.powf(cfg.volume_exp)
                    * (1.0 + membrane * cfg.membrane_cost + attack * cfg.weapon_cost)
                    + cfg.adhesion_cost * cells[i].adhere_expr
                    + cfg.receptor_cost * cells[i].genome.brain.active_receptors() as f32
                    + move_spent;
                // charge protein for HIDDEN neurons (n_nodes above the fixed I/O baseline) + learning,
                // NOT for connections — so a minimal reactive brain (n_nodes == N_IO, lr == 0) owes
                // ZERO protein and a brainless autotroph survives on sunlight exactly like the anchor.
                // Only evolved neural elaboration needs meat (expensive-tissue).
                let brain_load = (cells[i].genome.brain.n_nodes as f32 - N_IO as f32).max(0.0) + lr;
                let need = cfg.protein_brain_cost * brain_load;
                let paid = need.min(cells[i].protein.max(0.0));
                cells[i].protein -= paid;
                let shortfall = need - paid; // elaboration unmet by protein → paid in energy, dearly
                // the energy brain cost stays (as anchor), so a minimal autotroph costs exactly what it
                // did before (no cheapening → no population blow-up); the lever ADDS a protein demand for
                // neural elaboration, so a big brain needs both energy AND meat. Only hunters can afford it.
                cells[i].energy -= cost_body
                    + cfg.brain_cost * complexity * brain_gate
                    + cfg.plasticity_cost * lr
                    + damage
                    + shortfall * PROTEIN_SHORTFALL_PENALTY;
            } else {
                // anchor: brain + learning in energy, in the original term order → bit-identical
                let cost = cfg.basal_cost * cells[i].genome.basal * size.powf(cfg.volume_exp)
                    * (1.0 + membrane * cfg.membrane_cost + attack * cfg.weapon_cost)
                    + cfg.brain_cost * complexity * brain_gate
                    + cfg.plasticity_cost * lr
                    + cfg.adhesion_cost * cells[i].adhere_expr
                    + cfg.receptor_cost * cells[i].genome.brain.active_receptors() as f32
                    + move_spent;
                cells[i].energy -= cost + damage;
            }
            // body-axis #2: far-sight tax (∝ perceived area). Separate deduction so both cost branches
            // above stay bit-identical; zero when perception off or prange==1 (small cells) → anchor-safe.
            if cfg.perception_cost > 0.0 && prange > 1 {
                cells[i].energy -= cfg.perception_cost * ((prange * prange) as f32 - 1.0);
            }
            // v6 Stage C: sensor extent upkeep — super-linear in each sensor's evolved `range`
            // (self-limiting, the same shape as size^1.5 upkeep). A separate gated deduction so both
            // cost branches above stay bit-identical; ZERO for a root-only body → anchor-safe. This
            // is the metabolic price of "see farther"; selection trades extent against the food it costs.
            if cfg.morphology > 0.0 {
                let units = cells[i].genome.morph.sensor_upkeep_units();
                if units > 0.0 {
                    cells[i].energy -= cfg.morphology_cost * units;
                }
            }
            // --- v6 lever #2: REMODEL the body within life (after upkeep is paid on the body the cell
            // HAD, so growth takes effect next tick). The evolved OUT_GROW drive converts energy↔mass:
            // grow (>0) spends energy to add mass up to size_max; catabolize (<0) sheds mass for energy
            // at a lossy rate (catabolize_eff<1 → the real chemistry; free oscillation doesn't pay).
            // Gated on mass_plasticity so size & energy are untouched when off → anchor bit-identical.
            // Growth can spend at most the energy on hand (never drives energy negative → no grow-suicide
            // this tick; over-growing still kills via next tick's heavier upkeep — real, delayed stakes).
            if cfg.mass_plasticity > 0.0 && cfg.growth_rate > 0.0 {
                let gn = cells[i].genome.grow_node as usize;
                let drive = if gn != 0 && gn < cells[i].act.len() {
                    cells[i].act[gn].clamp(-1.0, 1.0)
                } else {
                    0.0 // no OUT_GROW wired yet → no remodeling (the un-evolved state)
                };
                let ceiling = cfg.size_max.max(cells[i].genome.size); // never below the birth baseline
                if drive > 0.0 {
                    let room = (ceiling - cells[i].size).max(0.0);
                    let spend = (drive * cfg.growth_rate).min(room).min(cells[i].energy.max(0.0));
                    if spend > 0.0 {
                        cells[i].size += spend; // 1 energy : 1 size unit (units kept commensurate)
                        cells[i].energy -= spend;
                    }
                } else if drive < 0.0 {
                    let shed = ((-drive) * cfg.growth_rate).min((cells[i].size - SIZE_FLOOR).max(0.0));
                    if shed > 0.0 {
                        cells[i].size -= shed;
                        cells[i].energy += shed * cfg.catabolize_eff; // lossy recovery
                    }
                }
                // a smaller body can't hold what a bigger one could — clamp to the new (post-remodel)
                // tank so catabolism can't conjure free storage above capacity.
                let cap_now = eff_cap(&cfg, cells[i].size, cells[i].genome.size);
                if cells[i].energy > cap_now {
                    cells[i].energy = cap_now;
                }
            }
            cells[i].age += 1;

            if cells[i].energy <= 0.0 || cells[i].age > cfg.max_age {
                cells[i].alive = false;
                self.stats.deaths += 1;
                self.stats.death_age_sum += cells[i].age as u64; // v6/A — realized lifespan accumulator
                // v3.1: a body that dies un-eaten (starvation / old age) returns its structural
                // biomass + any residual energy to the tile as carrion. Death feeds the ecosystem.
                let body = cells[i].energy.max(0.0) + cells[i].size * cfg.carrion_struct; // realized mass returned (lever #2)
                let dt = self.tile(cells[i].x, cells[i].y);
                self.carrion[dt] = (self.carrion[dt] + body).min(cfg.carrion_cap);
            }
        }

        // 4.5 affordance D — bond maintenance: break invalid bonds, then form new ones.
        // (a) BREAK: a bond dissolves if the partner died/left, it stretched past break-length,
        //     or EITHER cell withdrew CAM expression (active release). Mutual by construction.
        for i in 0..cells.len() {
            if cells[i].bonds.is_empty() {
                continue;
            }
            let alive_i = cells[i].alive;
            let (cx, cy, expr_i) = (cells[i].x, cells[i].y, cells[i].adhere_expr);
            let bonds = std::mem::take(&mut cells[i].bonds);
            let mut keep = Vec::with_capacity(bonds.len());
            if alive_i && expr_i >= cfg.adhere_threshold {
                for pid in bonds {
                    if let Some(&pj) = id_to_idx.get(&pid) {
                        if cells[pj].alive && cells[pj].adhere_expr >= cfg.adhere_threshold {
                            let dx = Self::tor_delta(cells[pj].x - cx, wf);
                            let dy = Self::tor_delta(cells[pj].y - cy, hf);
                            if dx * dx + dy * dy <= cfg.bond_break_len * cfg.bond_break_len {
                                keep.push(pid);
                            }
                        }
                    }
                }
            }
            cells[i].bonds = keep;
        }
        // (b) FORM: between adjacent cells that both express CAMs and have MATCHING keys
        //     (homophilic, mutual), within bonding range and under the per-cell bond cap.
        //     Uses the start-of-tick occupancy (movement per tick is small).
        let mut new_bonds: Vec<(usize, usize)> = Vec::new();
        for i in 0..cells.len() {
            if !cells[i].alive
                || cells[i].adhere_expr < cfg.adhere_threshold
                || cells[i].bonds.len() >= cfg.max_bonds
            {
                continue;
            }
            // D3 CONTACT INHIBITION: a cell whose cluster is already at propagule size stops
            // accreting new cells (a "complete" organism) → clusters stay bounded units instead
            // of fusing into one ever-growing blob. Growth past the cap happens by SHEDDING, not aggregation.
            let csize_i = cluster_size.get(&cells[i].cluster).copied().unwrap_or(1) as usize;
            if csize_i >= cfg.propagule_size {
                continue;
            }
            let (cx, cy) = (cells[i].x, cells[i].y);
            let key_i = cells[i].genome.adhesion_key;
            let clu_i = cells[i].cluster;
            for ddy in -1i32..=1 {
                for ddx in -1i32..=1 {
                    let t = self.tile(cx + ddx as f32, cy + ddy as f32);
                    for &ju in &self.occ[t] {
                        let j = ju as usize;
                        if j <= i || !cells[j].alive {
                            continue; // j>i avoids self + double-counting
                        }
                        if cells[j].adhere_expr < cfg.adhere_threshold
                            || cells[j].bonds.len() >= cfg.max_bonds
                            || (cells[j].genome.adhesion_key - key_i).abs() > cfg.bind_tol
                            || cluster_size.get(&cells[j].cluster).copied().unwrap_or(1) as usize
                                >= cfg.propagule_size
                        {
                            continue; // partner already a complete organism (contact inhibition)
                        }
                        // and don't let two sub-cap clusters MERGE past the cap
                        if cells[j].cluster != clu_i {
                            let csize_j = cluster_size.get(&cells[j].cluster).copied().unwrap_or(1) as usize;
                            if csize_i + csize_j > cfg.propagule_size {
                                continue;
                            }
                        }
                        if cells[i].bonds.contains(&cells[j].id) {
                            continue;
                        }
                        let dx = Self::tor_delta(cells[j].x - cx, wf);
                        let dy = Self::tor_delta(cells[j].y - cy, hf);
                        if dx * dx + dy * dy <= cfg.bond_radius * cfg.bond_radius {
                            new_bonds.push((i, j));
                        }
                    }
                }
            }
        }
        for (i, j) in new_bonds {
            if cells[i].bonds.len() >= cfg.max_bonds || cells[j].bonds.len() >= cfg.max_bonds {
                continue;
            }
            let (idi, idj) = (cells[i].id, cells[j].id);
            if !cells[i].bonds.contains(&idj) {
                cells[i].bonds.push(idj);
            }
            if !cells[j].bonds.contains(&idi) {
                cells[j].bonds.push(idi);
            }
        }

        // 4.9 affordance D (D2): cluster aggregates for the cluster-aware contest — per cluster
        // id (from last tick's labels), the (member count, Σmembrane, Σsize) over alive cells.
        // Used to give a clustered prey a shared shield and a clustered predator collective mass.
        let mut cluster_agg: std::collections::HashMap<u32, (u32, f32, f32)> =
            std::collections::HashMap::new();
        if cfg.cluster_defense_share > 0.0 || cfg.cluster_overpower_k > 0.0 {
            for c in cells.iter().filter(|c| c.alive) {
                let e = cluster_agg.entry(c.cluster).or_insert((0, 0.0, 0.0));
                e.0 += 1;
                e.1 += c.genome.membrane;
                e.2 += c.size; // realized cluster mass (lever #2)
            }
        }

        // 5. resolve predation — a CONTEST, not a binary cliff (P0-A).
        //    success = logistic( sharpness · [ (mouth − membrane) − escape_k·(prey_speed − pred_speed) ] ),
        //    capped at p_max. So defense AND escape-speed are both viable answers,
        //    fast prey can flee a strong predator, and no membrane is ever
        //    permanently un-eatable. Each victim is eaten at most once.
        for (i, j) in predation {
            if !(cells[i].alive && cells[j].alive) {
                continue;
            }
            // affordance D (D2): clustermates don't eat each other — a multicell organism
            // doesn't cannibalise its own body. (Solo cells have distinct cluster ids.)
            if cells[i].cluster == cells[j].cluster
                && cluster_agg.get(&cells[i].cluster).map(|a| a.0).unwrap_or(1) > 1
            {
                continue;
            }
            // v3 overpower contest: weapon (attack) + size advantage vs the prey's
            // armor (membrane) and escape-speed. Gated by attack — a weaponless
            // cell never kills (producers can't predate). A small assassin wins via
            // high attack; a big bruiser wins via size advantage.
            let attack = cells[i].genome.attack;
            // affordance D (D2) — COLLECTIVE OVERPOWER: a clustered predator hunts as a unit,
            // its effective size lifted by clustermates' mass (capped). This + small-body
            // photosynthesis is how a cluster breaks the v3 size trade-off.
            let pred_size = {
                let s = cells[i].size; // realized predator mass (lever #2)
                match cluster_agg.get(&cells[i].cluster) {
                    Some(&(cnt, _, ssz)) if cnt > 1 => {
                        s + (cfg.cluster_overpower_k * (ssz - s)).min(cfg.cluster_overpower_cap)
                    }
                    _ => s,
                }
            };
            // affordance D (D2) — SHARED DEFENSE: a clustered prey borrows clustermates' armor.
            let prey_membrane = {
                let m = cells[j].genome.membrane;
                match cluster_agg.get(&cells[j].cluster) {
                    Some(&(cnt, smemb, _)) if cnt > 1 => {
                        m + (cfg.cluster_defense_share * (smemb - m)).min(cfg.cluster_defense_cap)
                    }
                    _ => m,
                }
            };
            let size_adv = pred_size - cells[j].size; // vs realized prey mass (lever #2)
            let membrane = prey_membrane;
            let speed_gap = cells[j].speed - cells[i].speed; // prey faster ⇒ escapes
            let margin = attack + cfg.size_adv_k * size_adv - membrane - cfg.escape_k * speed_gap;
            let p = (logistic(cfg.predation_sharpness * margin) * attack).min(cfg.p_max);
            if !self.rng.chance(p) {
                continue; // prey armored, fled, outsized, or attacker unarmed
            }
            // spatial niche (World DNA): hunting pays more where the field is lean
            // → barren tiles are hunting grounds, lush tiles favor producers.
            let tj = self.tile(cells[j].x, cells[j].y);
            let scarcity = (1.0 - self.energy[tj] / cfg.energy_cap).clamp(0.0, 1.0);
            let eat_mult = 1.0 + cfg.lean_hunting * scarcity;
            // prey value = its stored energy + structural value from its body mass.
            // The eater keeps up to its cap; the un-absorbed surplus spills as carrion
            // on the prey's tile (v3.1) — a fed predator leaves leftovers for scavengers.
            let prey_value = cells[j].energy + cells[j].size * 0.1; // realized prey body value (lever #2)
            let gain = prey_value * cfg.eat_gain * eat_mult;
            let before = cells[i].energy;
            cells[i].energy = (cells[i].energy + gain).min(eff_cap(&cfg, cells[i].size, cells[i].genome.size));
            let surplus = (gain - (cells[i].energy - before)).max(0.0);
            if surplus > 1e-5 {
                self.carrion[tj] = (self.carrion[tj] + surplus).min(cfg.carrion_cap);
            }
            cells[i].last_feed = FEED_PREDATION;
            cells[i].last_gain += gain; // predation counts toward this tick's feeding success (kin teaching cue)
            // v6/D diet→brain: meat yields PROTEIN (the brain currency). No-op at the anchor (yield 0).
            cells[i].protein = (cells[i].protein + gain * cfg.protein_yield).min(PROTEIN_CAP);
            cells[j].alive = false;
            self.stats.deaths += 1;
            self.stats.death_age_sum += cells[j].age as u64; // v6/A — realized lifespan accumulator (predation death)
            self.stats.predations += 1;
        }

        // 5b. apply kin photo-shares (affordance C) — deterministic order
        for (r, amt) in kin_shares {
            if cells[r].alive {
                cells[r].energy = (cells[r].energy + amt).min(eff_cap(&cfg, cells[r].size, cells[r].genome.size));
            }
        }

        // 5c. affordance D — SHARED FATE: equalize a fraction of energy along each bond.
        // This aligns the fitness of bonded cells (a specialist that stopped photosynthesizing
        // is fed by its producer clustermates) and is what turns a sticky cluster into an
        // organism. Each undirected bond is applied once, in deterministic (index) order.
        if cfg.bond_pool_rate > 0.0 {
            let mut pooled: Vec<(usize, usize)> = Vec::new();
            for i in 0..cells.len() {
                if !cells[i].alive {
                    continue;
                }
                for k in 0..cells[i].bonds.len() {
                    let pid = cells[i].bonds[k];
                    if let Some(&j) = id_to_idx.get(&pid) {
                        if j > i && cells[j].alive {
                            pooled.push((i, j));
                        }
                    }
                }
            }
            for (i, j) in pooled {
                let flow = cfg.bond_pool_rate * (cells[i].energy - cells[j].energy) * 0.5;
                cells[i].energy -= flow;
                cells[j].energy += flow;
            }
        }

        // 6. reproduction → newborns
        let mut newborns: Vec<Cell> = Vec::new();

        // sexual: pair mutually-willing cells sharing a tile
        let mut by_tile: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
        for &i in &wants_mate {
            if cells[i].alive {
                by_tile.entry(self.tile(cells[i].x, cells[i].y)).or_default().push(i);
            }
        }
        for (_t, list) in by_tile {
            let mut k = 0;
            while k + 1 < list.len() {
                let (a, b) = (list[k], list[k + 1]);
                k += 2;
                if !cells[a].alive || !cells[b].alive {
                    continue;
                }
                if cells[a].energy <= cfg.mate_cost || cells[b].energy <= cfg.mate_cost {
                    continue;
                }
                let rad = self.regions[self.region_of[self.tile(cells[a].x, cells[a].y)] as usize]
                    .mutation_radiation;
                let mut g = crossover(&cells[a].genome, &cells[b].genome, &mut self.rng);
                mutate(&mut g, &mut self.rng, rad, cfg.sensorium, cfg.morphology, cfg.cognition_cost, cfg.mass_plasticity, cfg.mutation_scale);
                cells[a].energy -= cfg.mate_cost;
                cells[b].energy -= cfg.mate_cost;
                let (nx, ny) = (cells[a].x, cells[a].y);
                let id = self.next_id;
                self.next_id += 1;
                let mut nb = Cell::new(id, cells[a].id, self.tick, nx, ny, cfg.mate_cost * 2.0, g);
                nb.lineage = cells[a].lineage; // inherit the maternal-line tag
                newborns.push(nb);
                self.stats.births += 1;
            }
        }

        // asexual: split
        for i in wants_split {
            if !cells[i].alive {
                continue;
            }
            // Decide reproduction by MODE. r-anchor (k_repro=0): halve-on-surplus — the parent and
            // clone each take half (bit-identical to pre-2.5). K-mode (k_repro>0): mature + costly +
            // iteroparous — the parent must be old enough and rich enough, pays a fixed provisioning
            // cost, KEEPS the remainder (lives on to breed again), and births a provisioned juvenile.
            let (offspring_e, offspring_prot, do_birth) = if cfg.k_repro > 0.0 {
                let cost = cfg.offspring_endowment + cfg.repro_cost;
                if cells[i].age >= cfg.maturity_age && cells[i].energy > cost + cfg.k_repro_floor {
                    cells[i].energy -= cost; // parent pays provisioning + tax, PERSISTS with the rest
                    let prot = cells[i].protein * 0.25; // a modest protein dowry; parent keeps most
                    cells[i].protein -= prot;
                    (cfg.offspring_endowment, prot, true)
                } else {
                    (0.0, 0.0, false)
                }
            } else if cells[i].energy > cells[i].genome.split_threshold * eff_cap(&cfg, cells[i].size, cells[i].genome.size) {
                let half = cells[i].energy * 0.5;
                cells[i].energy = half;
                let half_protein = cells[i].protein * 0.5; // v6/D — offspring inherits half the protein store
                cells[i].protein = half_protein;
                (half, half_protein, true)
            } else {
                (0.0, 0.0, false)
            };
            if do_birth {
                let half = offspring_e;
                let half_protein = offspring_prot;
                let rad = self.regions[self.region_of[self.tile(cells[i].x, cells[i].y)] as usize]
                    .mutation_radiation;
                let mut g = cells[i].genome.clone();
                mutate(&mut g, &mut self.rng, rad, cfg.sensorium, cfg.morphology, cfg.cognition_cost, cfg.mass_plasticity, cfg.mutation_scale);
                // affordance D: decide bonded-split vs propagule BEFORE placing the offspring.
                let adhering =
                    cells[i].adhere_expr >= cfg.adhere_threshold && cells[i].bonds.len() < cfg.max_bonds;
                // D3: if the parent's cluster is already at propagule size, the offspring is SHED
                // as a free propagule (no bond) and LAUNCHED clear so it doesn't immediately re-bond
                // → it founds a new cluster. The organism reproduces as a unit (organism→propagule→organism).
                let csize = cluster_size.get(&cells[i].cluster).copied().unwrap_or(1) as usize;
                let shedding = adhering && csize >= cfg.propagule_size;
                // v6/D1: natal dispersal. Shedding still launches clear of the cluster (organism
                // reproduction); an ordinary split places the clone within `dispersal_range` tiles
                // (default 1.0 = anchor). Lower → tighter lineage clumping (viscosity).
                let spread = if shedding { cfg.bond_radius + 2.0 } else { cfg.dispersal_range };
                let (nx, ny) = (
                    Self::wrap(cells[i].x + self.rng.range_f(-1.0, 1.0) * spread, wf),
                    Self::wrap(cells[i].y + self.rng.range_f(-1.0, 1.0) * spread, hf),
                );
                let id = self.next_id;
                self.next_id += 1;
                let mut nb = Cell::new(id, cells[i].id, self.tick, nx, ny, half, g);
                nb.protein = half_protein; // v6/D — the inherited protein dowry
                nb.lineage = cells[i].lineage; // clone inherits the parent's lineage tag
                // a BONDED split (parent presenting CAMs, cluster not yet full) keeps the clone
                // adhered → clusters grow. At propagule size, we shed instead (above).
                if adhering && !shedding {
                    nb.bonds.push(cells[i].id);
                    cells[i].bonds.push(id);
                } else if shedding {
                    self.stats.propagules += 1;
                }
                newborns.push(nb);
                self.stats.births += 1;
            }
        }

        // 7. assemble next generation (retain alive + newborns, capped)
        cells.retain(|c| c.alive);
        cells.extend(newborns);
        if cells.len() > cfg.pop_cap {
            cells.truncate(cfg.pop_cap);
        }
        self.cells = cells;

        // 7.5 affordance D — relabel clusters (connected components of the bond graph) for
        // stats + the viewer. Pure observation over the assembled generation; no RNG.
        self.relabel_clusters();

        // 8. species labelling (for stats / colour) — occasional
        if self.tick % cfg.species_every == 0 {
            self.label_species();
        }

        self.tick += 1;

        // 9. trait-over-time sampling (P0-B) — pure observation, never fed back
        if cfg.sample_every > 0 && self.tick % cfg.sample_every == 0 {
            self.sample_history();
        }
    }

    /// Affordance D — label each cell with its **cluster id** = connected component of the
    /// bond graph (union-find, deterministic union-by-min). `cluster` = the id of the lowest-
    /// indexed member, so a solo cell's cluster is just itself. Pure observation; no RNG.
    fn relabel_clusters(&mut self) {
        let n = self.cells.len();
        let mut idx: std::collections::HashMap<u32, usize> =
            std::collections::HashMap::with_capacity(n);
        for (i, c) in self.cells.iter().enumerate() {
            if c.alive {
                idx.insert(c.id, i);
            }
        }
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(parent: &mut [usize], mut x: usize) -> usize {
            while parent[x] != x {
                parent[x] = parent[parent[x]];
                x = parent[x];
            }
            x
        }
        for i in 0..n {
            if !self.cells[i].alive {
                continue;
            }
            for k in 0..self.cells[i].bonds.len() {
                let pid = self.cells[i].bonds[k];
                if let Some(&j) = idx.get(&pid) {
                    let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                    if ri != rj {
                        parent[ri.max(rj)] = ri.min(rj); // union by min → deterministic
                    }
                }
            }
        }
        for i in 0..n {
            if self.cells[i].alive {
                let r = find(&mut parent, i);
                let rid = self.cells[r].id;
                self.cells[i].cluster = rid;
            }
        }
    }

    /// Affordance D readout — (fraction of alive cells in a multi-cell cluster, mean size of
    /// clusters ≥2, largest cluster). Pure observation over the current `cluster` labels.
    pub fn cluster_summary(&self) -> (f32, f32, u32) {
        let mut counts: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        let mut alive = 0u32;
        for c in self.cells.iter().filter(|c| c.alive) {
            alive += 1;
            *counts.entry(c.cluster).or_insert(0) += 1;
        }
        if alive == 0 {
            return (0.0, 0.0, 0);
        }
        let (mut in_clusters, mut multi_cells, mut multi_clusters, mut maxc) = (0u32, 0u32, 0u32, 0u32);
        for &sz in counts.values() {
            maxc = maxc.max(sz);
            if sz >= 2 {
                in_clusters += sz;
                multi_cells += sz;
                multi_clusters += 1;
            }
        }
        let _ = multi_cells;
        let bonded_frac = in_clusters as f32 / alive as f32;
        let mean_cluster = if multi_clusters > 0 {
            in_clusters as f32 / multi_clusters as f32
        } else {
            0.0
        };
        (bonded_frac, mean_cluster, maxc)
    }

    /// Affordance D (D3) — **structural integration Σ**: the "a new self formed" detector for
    /// SESSILE organisms that the motion-based Λ misses. A cluster is more of a unified whole when
    /// it is (a) large, (b) densely bonded — a clique, not a thin chain (irreducibility), and (c)
    /// sharing fate — low internal energy variance (the parts are interdependent via pooling):
    ///   Σ_cluster = min(n/INTEG_FULL,1) · connectivity · fate_coherence
    ///     connectivity   = mean(bonds per member) / min(n−1, max_bonds)   ∈ [0,1]
    ///     fate_coherence = 1 − cv(energy over members)                    ∈ [0,1]
    /// Solo cells score 0 (not a multicellular self). Pure observation, read-only, deterministic.
    /// Returns (mean Σ over clustered cells, peak Σ).
    pub fn structural_integration_summary(&self) -> (f32, f32) {
        const INTEG_FULL: f32 = 6.0;
        let mb = self.cfg.max_bonds as f32;
        // group alive cells by cluster id
        let mut groups: std::collections::HashMap<u32, Vec<usize>> = std::collections::HashMap::new();
        for (i, c) in self.cells.iter().enumerate() {
            if c.alive {
                groups.entry(c.cluster).or_default().push(i);
            }
        }
        let (mut sum, mut peak, mut n_clustered) = (0.0f32, 0.0f32, 0u32);
        for members in groups.values() {
            let n = members.len();
            if n < 2 {
                continue; // a lone cell is not an integrated whole
            }
            // connectivity = mean degree / max possible (clique within bond cap)
            let mut deg = 0.0f32;
            let mut emean = 0.0f32;
            for &i in members {
                deg += self.cells[i].bonds.len() as f32;
                emean += self.cells[i].energy;
            }
            deg /= n as f32;
            emean /= n as f32;
            let connectivity = (deg / (n as f32 - 1.0).min(mb).max(1.0)).min(1.0);
            // fate_coherence = 1 − coefficient of variation of energy (shared fate → uniform energy)
            let mut var = 0.0f32;
            for &i in members {
                let d = self.cells[i].energy - emean;
                var += d * d;
            }
            var /= n as f32;
            let cv = if emean > 1e-4 { var.sqrt() / emean } else { 1.0 };
            let fate_coherence = (1.0 - cv).clamp(0.0, 1.0);
            let size_factor = (n as f32 / INTEG_FULL).min(1.0);
            let sigma = size_factor * connectivity * fate_coherence;
            for _ in members {
                sum += sigma;
                n_clustered += 1;
            }
            peak = peak.max(sigma);
        }
        if n_clustered == 0 {
            (0.0, 0.0)
        } else {
            (sum / n_clustered as f32, peak)
        }
    }

    /// Per-cell **integration index** Λ ∈ [0,1] — the Φ-proxy emergence detector (affordance A,
    /// from the Levin/IIT synthesis). True Integrated Information (Φ) is intractable at scale, so
    /// this is a deterministic **coordination proxy** over each cell's 3×3 neighbourhood:
    ///   Λ_i = cohesion · (0.4 + 0.6·coherence)
    ///     cohesion  = min(neighbours / INTEG_FULL, 1)            — are the parts clustered/coupled?
    ///     coherence = |Σ vⱼ| / Σ|vⱼ|  (Vicsek order parameter)   — do they move as one unit?
    /// So: a scattered cell → 0, a dense but uncoordinated crowd → ~0.4, a coordinated cluster → ~1.
    /// Pure observation (read-only), never fed back, so it cannot affect determinism.
    pub fn integration_per_cell(&self) -> Vec<f32> {
        const INTEG_FULL: f32 = 6.0;
        let n = self.cells.len();
        let g = self.ncells_grid();
        // linked-list occupancy (2 allocations, deterministic, no per-tile Vecs)
        let mut head = vec![-1i32; g];
        let mut next = vec![-1i32; n];
        for i in 0..n {
            if self.cells[i].alive {
                let t = self.tile(self.cells[i].x, self.cells[i].y);
                next[i] = head[t];
                head[t] = i as i32;
            }
        }
        let mut lam = vec![0.0f32; n];
        for i in 0..n {
            if !self.cells[i].alive {
                continue;
            }
            let (cx, cy) = (self.cells[i].x, self.cells[i].y);
            let (mut cnt, mut sx, mut sy, mut ss) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for ddy in -1i32..=1 {
                for ddx in -1i32..=1 {
                    let t = self.tile(cx + ddx as f32, cy + ddy as f32);
                    let mut j = head[t];
                    while j >= 0 {
                        let ju = j as usize;
                        let (vx, vy) = (self.cells[ju].vx, self.cells[ju].vy);
                        sx += vx;
                        sy += vy;
                        ss += (vx * vx + vy * vy).sqrt();
                        if ju != i {
                            cnt += 1.0;
                        }
                        j = next[ju];
                    }
                }
            }
            if cnt < 1.0 {
                continue; // a lone cell is not an integrated whole
            }
            let cohesion = (cnt / INTEG_FULL).min(1.0);
            let coherence = if ss > 1e-5 {
                ((sx * sx + sy * sy).sqrt() / ss).min(1.0)
            } else {
                0.0
            };
            lam[i] = cohesion * (0.4 + 0.6 * coherence);
        }
        lam
    }

    /// (mean Λ over alive cells, peak Λ) — the world-level integration readout.
    pub fn integration_summary(&self) -> (f32, f32) {
        let lam = self.integration_per_cell();
        let (mut sum, mut peak, mut n) = (0.0f32, 0.0f32, 0u32);
        for (i, c) in self.cells.iter().enumerate() {
            if c.alive {
                sum += lam[i];
                peak = peak.max(lam[i]);
                n += 1;
            }
        }
        if n == 0 {
            (0.0, 0.0)
        } else {
            (sum / n as f32, peak)
        }
    }

    /// Mimicry detector — fraction of **colour-kin adjacencies that are CROSS-lineage**.
    /// Colour is a free, mutable tag; the `lineage` tag is inherited and never mutates. So a pair
    /// that looks like kin (colour distance < `kin_threshold`) but carries different lineage tags is
    /// **mimicry / tag-convergence** — an unrelated cell wearing a thriving group's colour to harvest
    /// its kin help. 0 = colour-kin are true relatives; →1 = distinct lineages share a colour tag.
    /// Pure observation (read-only); we author the affordance, never the behavior (D-031).
    pub fn mimicry_index(&self) -> f32 {
        let n = self.cells.len();
        let g = self.ncells_grid();
        let mut head = vec![-1i32; g];
        let mut next = vec![-1i32; n];
        for i in 0..n {
            if self.cells[i].alive {
                let t = self.tile(self.cells[i].x, self.cells[i].y);
                next[i] = head[t];
                head[t] = i as i32;
            }
        }
        let (mut total, mut cross) = (0u64, 0u64);
        for i in 0..n {
            if !self.cells[i].alive {
                continue;
            }
            let (cx, cy) = (self.cells[i].x, self.cells[i].y);
            let gi = &self.cells[i].genome;
            for ddy in -1i32..=1 {
                for ddx in -1i32..=1 {
                    let t = self.tile(cx + ddx as f32, cy + ddy as f32);
                    let mut j = head[t];
                    while j >= 0 {
                        let ju = j as usize;
                        if ju > i {
                            let gj = &self.cells[ju].genome;
                            let cdiff = (gj.col_r - gi.col_r).abs()
                                + (gj.col_g - gi.col_g).abs()
                                + (gj.col_b - gi.col_b).abs();
                            if cdiff < self.cfg.kin_threshold {
                                total += 1;
                                if self.cells[ju].lineage != self.cells[i].lineage {
                                    cross += 1;
                                }
                            }
                        }
                        j = next[ju];
                    }
                }
            }
        }
        if total > 0 {
            cross as f32 / total as f32
        } else {
            0.0
        }
    }

    /// v6 — diversity instrument (Stage D + the radiation baseline). Pure observation, RNG-free.
    /// Returns (lineage_eff, lineage_dom, ecotype_eff, ecotype_dom):
    ///   lineage_eff = Hill q=2 (inverse-Simpson) over the inherited, NEVER-mutating `lineage` tag
    ///                 = effective # of coexisting lineages; →1 as the soup collapses to one winner.
    ///   lineage_dom = largest single-lineage fraction (→1 = monoculture).
    ///   ecotype_*   = the same, over EMERGENT guilds: last_feed (trophic role) × motility (a fixed
    ///                 speed threshold) → deterministic fixed bins (NOT k-means). 8 possible guilds.
    /// inverse-Simpson and max are order-independent, so HashMap iteration is determinism-safe here.
    pub fn diversity_summary(&self) -> (f32, f32, f32, f32) {
        const MOTILE_SPEED: f32 = 0.05; // realized |v| above this = "motile" — emergent, not a gene
        let mut lineages: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        let mut guilds = [0u32; 8]; // trophic(0..4) × motile(0..2)
        let mut n = 0u32;
        for c in self.cells.iter().filter(|c| c.alive) {
            n += 1;
            *lineages.entry(c.lineage).or_insert(0) += 1;
            let trophic = match c.last_feed {
                FEED_PHOTO => 0usize,
                FEED_PREDATION => 1,
                FEED_SCAVENGE => 2,
                _ => 3, // idle (didn't feed this tick)
            };
            let motile = if c.speed >= MOTILE_SPEED { 1 } else { 0 };
            guilds[trophic * 2 + motile] += 1;
        }
        if n == 0 {
            return (0.0, 0.0, 0.0, 0.0);
        }
        let (lin_eff, lin_dom) = hill_q2(lineages.values().copied(), n);
        let (eco_eff, eco_dom) = hill_q2(guilds.iter().copied(), n);
        (lin_eff, lin_dom, eco_eff, eco_dom)
    }

    /// v6/D — brain-size DISTRIBUTION (not just σ). A spread (brain σ 2.3) can be a single
    /// fat peak OR two separated peaks; only a histogram tells them apart, and "two peaks"
    /// is the radiation done-when (brainless autotrophs vs brainy hunters). Pure observation
    /// over the live population — touches no tick float-accumulation, so it cannot move the
    /// anchor hash. Returns (min, max, per-bin counts, Sarle's bimodality coefficient).
    /// BC > 0.555 (the uniform baseline) is evidence for ≥2 modes; a single Gaussian → ~0.33.
    pub fn brain_histogram(&self, nbins: usize) -> (usize, usize, Vec<u32>, f32) {
        let vals: Vec<usize> = self
            .cells
            .iter()
            .filter(|c| c.alive)
            .map(|c| c.genome.brain.complexity())
            .collect();
        let nbins = nbins.max(1);
        if vals.is_empty() {
            return (0, 0, vec![0; nbins], 0.0);
        }
        let lo = *vals.iter().min().unwrap();
        let hi = *vals.iter().max().unwrap();
        let mut counts = vec![0u32; nbins];
        let span = (hi - lo).max(1) as f64;
        for &v in &vals {
            // map [lo,hi] -> [0,nbins-1]; hi lands in the last bin
            let b = (((v - lo) as f64 / span) * (nbins as f64 - 1e-9)) as usize;
            counts[b.min(nbins - 1)] += 1;
        }
        // Sarle's bimodality coefficient from population moments: BC = (g1² + 1) / g2,
        // g1 = skewness, g2 = (m4/m2²) kurtosis. Uniform → 5/9 (0.555); single peak < that.
        let n = vals.len() as f64;
        let mean = vals.iter().map(|&v| v as f64).sum::<f64>() / n;
        let (mut m2, mut m3, mut m4) = (0.0f64, 0.0f64, 0.0f64);
        for &v in &vals {
            let d = v as f64 - mean;
            let d2 = d * d;
            m2 += d2;
            m3 += d2 * d;
            m4 += d2 * d2;
        }
        m2 /= n;
        m3 /= n;
        m4 /= n;
        let bc = if m2 > 1e-9 {
            let g1 = m3 / m2.powf(1.5);
            let g2 = m4 / (m2 * m2);
            ((g1 * g1 + 1.0) / g2) as f32
        } else {
            0.0
        };
        (lo, hi, counts, bc)
    }

    /// v6/D body-axis instrument — size DISTRIBUTION + modes (the body-plan analog of brain_histogram).
    /// "two body-plans" (proto-grass vs proto-microbe) is the original Stage-D goal; size σ alone can't
    /// prove two peaks, so we bin `genome.size` and run the same valley-based mode count. Pure obs.
    /// Returns (min, max, per-bin counts, separated-mode count).
    pub fn size_histogram(&self, nbins: usize) -> (f32, f32, Vec<u32>, usize) {
        let vals: Vec<f32> = self
            .cells
            .iter()
            .filter(|c| c.alive)
            .map(|c| c.genome.size)
            .collect();
        let nbins = nbins.max(1);
        if vals.is_empty() {
            return (0.0, 0.0, vec![0; nbins], 0);
        }
        let lo = vals.iter().cloned().fold(f32::INFINITY, f32::min);
        let hi = vals.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        let span = (hi - lo).max(1e-6);
        let mut counts = vec![0u32; nbins];
        for &v in &vals {
            let b = (((v - lo) / span) * (nbins as f32 - 1e-4)) as usize;
            counts[b.min(nbins - 1)] += 1;
        }
        let modes = count_modes(&counts);
        (lo, hi, counts, modes)
    }

    /// v6/D — niche-structure microscope, part 1: classify a cell's position into a PATCH TYPE.
    /// THE single classifier every instrument below shares, so they all track the active substrate:
    /// · patch_mode ON  → hard geometry: 0 = dead band · 1 = garden edge · 2 = garden interior.
    /// · patch_mode OFF → the only niche axis is World-DNA `energy_richness`, banded 0 lean·1 mid·2 lush.
    /// Pure observation; matches exactly what the energy update does, so the microscope sees the real world.
    pub fn cell_patch(&self, x: f32, y: f32) -> usize {
        if self.cfg.patch_mode > 0 {
            let (w, h) = (self.cfg.width, self.cfg.height);
            let xi = (x.floor() as isize).rem_euclid(w as isize) as usize;
            let yi = (y.floor() as isize).rem_euclid(h as isize) as usize;
            patch_class(xi, yi, self.cfg.patch_period, self.cfg.patch_gap, self.cfg.patch_edge)
        } else {
            let r = self
                .regions
                .get(self.region_of[self.tile(x, y)] as usize)
                .map(|d| d.energy_richness)
                .unwrap_or(0.0);
            if r < 0.45 {
                0
            } else if r < 0.80 {
                1
            } else {
                2
            }
        }
    }
    /// Labels for the active patch scheme (mode-dependent) — keeps the readout honest about what it bands.
    pub fn patch_label(&self, t: usize) -> &'static str {
        if self.cfg.patch_mode > 0 {
            ["dead", "edge", "intr"].get(t).copied().unwrap_or("?")
        } else {
            ["lean", "mid ", "lush"].get(t).copied().unwrap_or("?")
        }
    }
    pub const N_PATCH_TYPES: usize = 3;

    /// Part 2 — per-patch-type attribution: who lives where, what they eat, their body-plan,
    /// and the per-patch brain distribution (modes). This is what catches "did kinds sort by
    /// patch (designed) or did the world do something else." Read-only. Returns one row per type.
    pub fn patch_report(&self) -> Vec<PatchStat> {
        let nt = Self::N_PATCH_TYPES;
        let mut out: Vec<PatchStat> = (0..nt)
            .map(|t| PatchStat {
                type_id: t,
                label: self.patch_label(t),
                ..Default::default()
            })
            .collect();
        // accumulators per type
        let mut acc = vec![(0u32, 0.0f64, 0.0f64, 0.0f64); nt]; // (pop, size, attack, brain)
        let mut complx: Vec<Vec<usize>> = vec![Vec::new(); nt];
        let mut spp: Vec<std::collections::HashMap<u16, u32>> = vec![std::collections::HashMap::new(); nt];
        for c in self.cells.iter().filter(|c| c.alive) {
            let t = self.cell_patch(c.x, c.y);
            let row = &mut out[t];
            row.pop += 1;
            match c.last_feed {
                FEED_PHOTO => row.producers += 1,
                FEED_PREDATION => row.predators += 1,
                FEED_SCAVENGE => row.scavengers += 1,
                _ => {}
            }
            let a = &mut acc[t];
            a.0 += 1;
            a.1 += c.genome.size as f64;
            a.2 += c.genome.attack as f64;
            a.3 += c.genome.brain.complexity() as f64;
            complx[t].push(c.genome.brain.complexity());
            *spp[t].entry(c.species).or_insert(0) += 1;
        }
        for t in 0..nt {
            let (p, sz, at, br) = acc[t];
            if p > 0 {
                let pf = p as f64;
                out[t].mean_size = (sz / pf) as f32;
                out[t].mean_attack = (at / pf) as f32;
                out[t].mean_brain = (br / pf) as f32;
            }
            // per-patch brain histogram (16 bins) → modes
            let v = &complx[t];
            if !v.is_empty() {
                let lo = *v.iter().min().unwrap();
                let hi = *v.iter().max().unwrap();
                out[t].brain_lo = lo;
                out[t].brain_hi = hi;
                let span = (hi - lo).max(1) as f64;
                let mut bins = vec![0u32; 16];
                for &x in v {
                    let b = (((x - lo) as f64 / span) * (16.0 - 1e-9)) as usize;
                    bins[b.min(15)] += 1;
                }
                out[t].brain_modes = count_modes(&bins);
            }
            out[t].species_eff = hill_q2(spp[t].values().copied(), p).0;
        }
        out
    }

    /// Part 3 — migration flux + the FAST-CROSSER detector (the single likeliest way hard space
    /// gets routed around). A cell "crossed" if its current patch type differs from its birth
    /// patch type. If crossers are much faster than stayers, a barrier-defeating morphotype is
    /// evolving — that's a finding, not a bug. Returns (frac_crossed, mean|v| crossers, stayers).
    pub fn migration_summary(&self) -> (f32, f32, f32) {
        let (mut nc, mut ns) = (0u32, 0u32);
        let (mut vc, mut vs) = (0.0f64, 0.0f64);
        for c in self.cells.iter().filter(|c| c.alive) {
            let born = self.cell_patch(c.birth_x, c.birth_y);
            let now = self.cell_patch(c.x, c.y);
            if born != now {
                nc += 1;
                vc += c.speed as f64;
            } else {
                ns += 1;
                vs += c.speed as f64;
            }
        }
        let tot = (nc + ns).max(1) as f32;
        let frac = nc as f32 / tot;
        let mvc = if nc > 0 { (vc / nc as f64) as f32 } else { 0.0 };
        let mvs = if ns > 0 { (vs / ns as f64) as f32 } else { 0.0 };
        (frac, mvc, mvs)
    }

    /// Part 4 — refuge-viability: the test that separates REAL radiation from N gardens. The
    /// D-025 done-when is "the hunter peak survives prey troughs." Over the back half of the run,
    /// did predators stay alive through the producer minima? Returns (min_producers, min_predators,
    /// predators_at_the_producer_trough). min_predators > 0 ⇒ hunters never crashed = viable.
    pub fn refuge_viability(&self) -> (u32, u32, u32) {
        if self.history.is_empty() {
            return (0, 0, 0);
        }
        let half = self.history.len() / 2;
        let back = &self.history[half..];
        let mut min_prod = u32::MAX;
        let mut min_pred = u32::MAX;
        let mut pred_at_trough = 0u32;
        for s in back {
            if s.producers < min_prod {
                min_prod = s.producers;
                pred_at_trough = s.predators;
            }
            min_pred = min_pred.min(s.predators);
        }
        (min_prod, min_pred, pred_at_trough)
    }

    /// Record one trait-means sample of the current population (P0-B). Pure
    /// observation — it never influences the sim, so it can't affect determinism.
    fn sample_history(&mut self) {
        let mut s = Sample {
            tick: self.tick,
            predations: self.stats.predations,
            species: self.stats.species,
            ..Default::default()
        };
        let (mut ssz, mut sa, mut sm, mut sb, mut sl) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut ssz2, mut sa2, mut sm2) = (0.0f64, 0.0f64, 0.0f64); // v6 — sums of squares for body-plan std
        let (mut sbr2, mut sprot) = (0.0f64, 0.0f64); // v6/D — brain² (bimodality) + protein accumulators
        let mut sspd = 0.0f64; // v5/G1a — motility accumulator
        let mut sdisp = 0.0f64; // v5/G — net-displacement-from-birth accumulator (migration vs thrashing)
        // v6/Stage C — morphology accumulators
        let (mut sparts, mut srange) = (0.0f64, 0.0f64);
        let (mut nbodied, mut nsens) = (0u32, 0u32);
        // v6 lever #2 — realized-size accumulators (phenotype microscope)
        let (mut srsz, mut sspread) = (0.0f64, 0.0f64);
        let mut ngrow = 0u32; // cells with an allocated + wired OUT_GROW node
        let (wf, hf) = (self.cfg.width as f32, self.cfg.height as f32);
        let mut n = 0u32;
        for c in self.cells.iter().filter(|c| c.alive) {
            n += 1;
            // trophic role = what it actually ATE this tick (behavior, not gene)
            match c.last_feed {
                FEED_PREDATION => s.predators += 1,
                FEED_SCAVENGE => s.scavengers += 1,
                FEED_PHOTO => s.producers += 1,
                _ => {}
            }
            ssz += c.genome.size as f64;
            sa += c.genome.attack as f64;
            sm += c.genome.membrane as f64;
            ssz2 += (c.genome.size as f64) * (c.genome.size as f64);
            sa2 += (c.genome.attack as f64) * (c.genome.attack as f64);
            sm2 += (c.genome.membrane as f64) * (c.genome.membrane as f64);
            let bc = c.genome.brain.complexity() as f64;
            sb += bc;
            sbr2 += bc * bc; // v6/D — for brain-size std (bimodality: autotrophs ~minimal vs hunters large)
            sprot += c.protein as f64;
            sl += c.genome.learning_rate as f64;
            sspd += c.speed as f64;
            // toroidal net displacement from birthplace (wrap each axis to the shorter way round)
            let mut ddx = (c.x - c.birth_x).abs(); if ddx > wf * 0.5 { ddx = wf - ddx; }
            let mut ddy = (c.y - c.birth_y).abs(); if ddy > hf * 0.5 { ddy = hf - ddy; }
            sdisp += (ddx * ddx + ddy * ddy).sqrt() as f64;
            // v6/Stage C — body-plan accumulators
            // v6 lever #2 — realized-size phenotype: how far the body has flexed from its birth size,
            // and whether its OUT_GROW node is allocated AND has an enabled incoming connection (a
            // dangling/unwired node can't drive remodeling → not counted = decline-ability readout).
            srsz += c.size as f64;
            sspread += (c.size - c.genome.size).abs() as f64;
            let gn = c.genome.grow_node;
            if gn != 0 && c.genome.brain.conns.iter().any(|cn| cn.enabled && cn.to == gn) {
                ngrow += 1;
            }
            let np = c.genome.morph.active_count();
            sparts += np as f64;
            if np > 0 { nbodied += 1; }
            for p in &c.genome.morph.parts {
                if p.active && p.ptype == PT_SENSOR {
                    srange += crate::fixed::fx_to_f32(p.range) as f64;
                    nsens += 1;
                }
            }
        }
        s.pop = n;
        if n > 0 {
            let nf = n as f64;
            s.mean_size = (ssz / nf) as f32;
            s.mean_attack = (sa / nf) as f32;
            s.mean_membrane = (sm / nf) as f32;
            // population std = sqrt(E[x²] − E[x]²); the body-plan-variance instrument
            s.size_std = ((ssz2 / nf - (ssz / nf).powi(2)).max(0.0)).sqrt() as f32;
            s.attack_std = ((sa2 / nf - (sa / nf).powi(2)).max(0.0)).sqrt() as f32;
            s.membrane_std = ((sm2 / nf - (sm / nf).powi(2)).max(0.0)).sqrt() as f32;
            s.brain_std = ((sbr2 / nf - (sb / nf).powi(2)).max(0.0)).sqrt() as f32; // v6/D bimodality
            s.mean_protein = (sprot / nf) as f32;
            s.mean_brain = (sb / nf) as f32;
            s.mean_learning = (sl / nf) as f32;
            s.mean_speed = (sspd / nf) as f32;
            s.mean_disp = (sdisp / nf) as f32;
            s.mean_parts = (sparts / nf) as f32;
            s.bodied_frac = (nbodied as f64 / nf) as f32;
            s.mean_sensor_range = if nsens > 0 { (srange / nsens as f64) as f32 } else { 0.0 };
            // v6 lever #2 — realized-size phenotype microscope
            s.mean_realized_size = (srsz / nf) as f32;
            s.realized_spread = (sspread / nf) as f32;
            s.grow_wired_frac = (ngrow as f64 / nf) as f32;
        }
        s.integration = self.integration_summary().0;
        s.mimicry = self.mimicry_index();
        let (bf, mc, mx) = self.cluster_summary();
        s.bonded_frac = bf;
        s.mean_cluster = mc;
        s.max_cluster = mx;
        s.struct_integ = self.structural_integration_summary().0;
        // v6 — individuality-arc instrument layer (D + A baselines)
        let (le, ld, ee, ed) = self.diversity_summary();
        s.lineage_eff = le;
        s.lineage_dom = ld;
        s.ecotype_eff = ee;
        s.ecotype_dom = ed;
        s.lifespan_ratio = if self.stats.deaths > 0 {
            (self.stats.death_age_sum as f64 / self.stats.deaths as f64) as f32
                / self.cfg.year_len.max(1) as f32
        } else {
            0.0
        };
        // #3 global brain-KIND count (valley test) + #2 per-patch pop/modes time series. Pure obs.
        let (_, _, gbins, _) = self.brain_histogram(16);
        s.brain_modes = count_modes(&gbins) as u32;
        let (_, _, gsz, szmodes) = self.size_histogram(16);
        s.size_modes = szmodes as u32;
        let _ = gsz;
        for p in self.patch_report() {
            if p.type_id < 3 {
                s.patch_pop[p.type_id] = p.pop;
                s.patch_modes[p.type_id] = p.brain_modes as u32;
            }
        }
        // PHASE 0 (D-044): principled morph counts (GMM+BIC) + median-split group counts (freq-dep proxy)
        let sizes: Vec<f64> = self.cells.iter().filter(|c| c.alive).map(|c| c.genome.size as f64).collect();
        let brains: Vec<f64> = self.cells.iter().filter(|c| c.alive).map(|c| c.genome.brain.complexity() as f64).collect();
        s.gmm_size_k = gmm_bic_k(&sizes, 3) as u32;
        s.gmm_brain_k = gmm_bic_k(&brains, 3) as u32;
        let median = |v: &[f64]| -> f64 {
            if v.is_empty() { return 0.0; }
            let mut t = v.to_vec();
            t.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            t[t.len() / 2]
        };
        let (msz, mbr) = (median(&sizes), median(&brains));
        for &x in &sizes { if x < msz { s.size_lo += 1; } else { s.size_hi += 1; } }
        for &x in &brains { if x < mbr { s.brain_lo += 1; } else { s.brain_hi += 1; } }
        self.history.push(s);
    }

    /// v5/G — a first microscope on the free sensorium: how many senses did the population grow,
    /// which fields do they tap, and how many carry TEMPORAL depth (tau>0 → a memory/clock sense)?
    /// Returns (mean active receptors/cell, frac of cells with ≥1, per-field enabled counts
    /// [energy,carrion,occupancy,toxicity], frac of enabled receptors that are temporal, mean tau
    /// of those temporal receptors).
    pub fn receptor_summary(&self) -> (f32, f32, [u32; 4], f32, f32) {
        let mut total = 0u64;
        let mut with = 0u32;
        let mut n = 0u32;
        let mut by_field = [0u32; 4];
        let mut n_temporal = 0u64;
        let mut tau_sum = 0.0f64;
        for c in self.cells.iter().filter(|c| c.alive) {
            n += 1;
            let mut a = 0u32;
            for r in &c.genome.brain.receptors {
                if r.enabled {
                    a += 1;
                    by_field[(r.field as usize).min(3)] += 1;
                    if r.tau > 0.0 { n_temporal += 1; tau_sum += r.tau as f64; }
                }
            }
            total += a as u64;
            if a > 0 { with += 1; }
        }
        if n == 0 { return (0.0, 0.0, by_field, 0.0, 0.0); }
        let temporal_frac = if total > 0 { n_temporal as f32 / total as f32 } else { 0.0 };
        let mean_tau = if n_temporal > 0 { (tau_sum / n_temporal as f64) as f32 } else { 0.0 };
        (total as f32 / n as f32, with as f32 / n as f32, by_field, temporal_frac, mean_tau)
    }

    fn label_species(&mut self) {
        let cfg = self.cfg;
        let mut reps: Vec<Genome> = Vec::new();
        let mut max_brain = 0u32;
        for idx in 0..self.cells.len() {
            let mut found = None;
            for (s, r) in reps.iter().enumerate() {
                if self.cells[idx].genome.distance(r) < cfg.species_dist {
                    found = Some(s);
                    break;
                }
            }
            let sid = match found {
                Some(s) => s,
                None => {
                    reps.push(self.cells[idx].genome.clone());
                    reps.len() - 1
                }
            };
            self.cells[idx].species = sid as u16;
            max_brain = max_brain.max(self.cells[idx].genome.brain.complexity() as u32);
            if reps.len() > 4000 {
                break;
            }
        }
        self.stats.species = reps.len() as u32;
        self.stats.max_brain = max_brain;
    }

    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        fnv(&mut h, self.tick);
        fnv(&mut h, self.cells.len() as u64);
        fnv(&mut h, self.stats.births);
        fnv(&mut h, self.stats.deaths);
        fnv(&mut h, self.stats.predations);
        for c in &self.cells {
            fnv(&mut h, c.id as u64);
            fnv(&mut h, q(c.x));
            fnv(&mut h, q(c.y));
            fnv(&mut h, q(c.energy));
            fnv(&mut h, c.genome.brain.n_nodes as u64);
        }
        h
    }
}

// --- the toml rules loader (subset; unknown/bad keys warn, never fatal) ----
impl Config {
    pub fn from_toml_str(s: &str) -> (Config, Vec<String>) {
        let mut c = Config::default();
        let mut warn = Vec::new();
        for (n, raw) in s.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let mut it = line.splitn(2, '=');
            let key = it.next().unwrap_or("").trim();
            let val = match it.next() {
                Some(v) => v.trim().trim_matches('"'),
                None => continue,
            };
            let ln = n + 1;
            match key {
                "width" => set(&mut c.width, val, ln, key, &mut warn),
                "height" => set(&mut c.height, val, ln, key, &mut warn),
                "region_cols" => set(&mut c.region_cols, val, ln, key, &mut warn),
                "region_rows" => set(&mut c.region_rows, val, ln, key, &mut warn),
                "initial_cells" => set(&mut c.initial_cells, val, ln, key, &mut warn),
                "pop_cap" => set(&mut c.pop_cap, val, ln, key, &mut warn),
                "max_age" => set(&mut c.max_age, val, ln, key, &mut warn),
                "max_speed" => set(&mut c.max_speed, val, ln, key, &mut warn),
                "move_cost" => set(&mut c.move_cost, val, ln, key, &mut warn),
                "basal_cost" => set(&mut c.basal_cost, val, ln, key, &mut warn),
                "brain_cost" => set(&mut c.brain_cost, val, ln, key, &mut warn),
                "photo_gain" => set(&mut c.photo_gain, val, ln, key, &mut warn),
                "eat_gain" => set(&mut c.eat_gain, val, ln, key, &mut warn),
                "mate_cost" => set(&mut c.mate_cost, val, ln, key, &mut warn),
                "start_energy" => set(&mut c.start_energy, val, ln, key, &mut warn),
                "energy_cap" => set(&mut c.energy_cap, val, ln, key, &mut warn),
                "act_threshold" => set(&mut c.act_threshold, val, ln, key, &mut warn),
                "surface_exp" => set(&mut c.surface_exp, val, ln, key, &mut warn),
                "volume_exp" => set(&mut c.volume_exp, val, ln, key, &mut warn),
                "size_adv_k" => set(&mut c.size_adv_k, val, ln, key, &mut warn),
                "weapon_cost" => set(&mut c.weapon_cost, val, ln, key, &mut warn),
                "membrane_cost" => set(&mut c.membrane_cost, val, ln, key, &mut warn),
                "attack_cost" => set(&mut c.attack_cost, val, ln, key, &mut warn),
                "escape_k" => set(&mut c.escape_k, val, ln, key, &mut warn),
                "predation_sharpness" => set(&mut c.predation_sharpness, val, ln, key, &mut warn),
                "p_max" => set(&mut c.p_max, val, ln, key, &mut warn),
                "lean_hunting" => set(&mut c.lean_hunting, val, ln, key, &mut warn),
                "plasticity_cost" => set(&mut c.plasticity_cost, val, ln, key, &mut warn),
                "carrion_decay" => set(&mut c.carrion_decay, val, ln, key, &mut warn),
                "carrion_struct" => set(&mut c.carrion_struct, val, ln, key, &mut warn),
                "carrion_cap" => set(&mut c.carrion_cap, val, ln, key, &mut warn),
                "scavenge_gain" => set(&mut c.scavenge_gain, val, ln, key, &mut warn),
                "carrion_risk" => set(&mut c.carrion_risk, val, ln, key, &mut warn),
                "carrion_gut_k" => set(&mut c.carrion_gut_k, val, ln, key, &mut warn),
                "kin_threshold" => set(&mut c.kin_threshold, val, ln, key, &mut warn),
                "kin_share" => set(&mut c.kin_share, val, ln, key, &mut warn),
                "teach_gain" => set(&mut c.teach_gain, val, ln, key, &mut warn),
                "adhere_threshold" => set(&mut c.adhere_threshold, val, ln, key, &mut warn),
                "bind_tol" => set(&mut c.bind_tol, val, ln, key, &mut warn),
                "bond_radius" => set(&mut c.bond_radius, val, ln, key, &mut warn),
                "bond_rest" => set(&mut c.bond_rest, val, ln, key, &mut warn),
                "bond_break_len" => set(&mut c.bond_break_len, val, ln, key, &mut warn),
                "bond_cohesion" => set(&mut c.bond_cohesion, val, ln, key, &mut warn),
                "bond_pool_rate" => set(&mut c.bond_pool_rate, val, ln, key, &mut warn),
                "adhesion_cost" => set(&mut c.adhesion_cost, val, ln, key, &mut warn),
                "max_bonds" => set(&mut c.max_bonds, val, ln, key, &mut warn),
                "cluster_defense_share" => set(&mut c.cluster_defense_share, val, ln, key, &mut warn),
                "cluster_defense_cap" => set(&mut c.cluster_defense_cap, val, ln, key, &mut warn),
                "cluster_overpower_k" => set(&mut c.cluster_overpower_k, val, ln, key, &mut warn),
                "cluster_overpower_cap" => set(&mut c.cluster_overpower_cap, val, ln, key, &mut warn),
                "propagule_size" => set(&mut c.propagule_size, val, ln, key, &mut warn),
                "sample_every" => set(&mut c.sample_every, val, ln, key, &mut warn),
                "hazard_damage" => set(&mut c.hazard_damage, val, ln, key, &mut warn),
                "n_hazards" => set(&mut c.n_hazards, val, ln, key, &mut warn),
                "hazard_radius" => set(&mut c.hazard_radius, val, ln, key, &mut warn),
                "armament_photo_penalty" => set(&mut c.armament_photo_penalty, val, ln, key, &mut warn),
                "dispersal_range" => set(&mut c.dispersal_range, val, ln, key, &mut warn),
                "patch_mode" => set(&mut c.patch_mode, val, ln, key, &mut warn),
                "patch_period" => set(&mut c.patch_period, val, ln, key, &mut warn),
                "patch_gap" => set(&mut c.patch_gap, val, ln, key, &mut warn),
                "patch_edge" => set(&mut c.patch_edge, val, ln, key, &mut warn),
                "patch_dead_food" => set(&mut c.patch_dead_food, val, ln, key, &mut warn),
                "patch_warmup" => set(&mut c.patch_warmup, val, ln, key, &mut warn),
                "patch_dead_food_start" => set(&mut c.patch_dead_food_start, val, ln, key, &mut warn),
                "size_perception_k" => set(&mut c.size_perception_k, val, ln, key, &mut warn),
                "mutation_scale" => set(&mut c.mutation_scale, val, ln, key, &mut warn),
                "mode_spread_floor" => set(&mut c.mode_spread_floor, val, ln, key, &mut warn),
                "mode_pop_floor" => set(&mut c.mode_pop_floor, val, ln, key, &mut warn),
                "perception_cost" => set(&mut c.perception_cost, val, ln, key, &mut warn),
                "year_len" => set(&mut c.year_len, val, ln, key, &mut warn),
                "season_phase_spread" => set(&mut c.season_phase_spread, val, ln, key, &mut warn),
                "season_bite" => set(&mut c.season_bite, val, ln, key, &mut warn),
                "season_onset" => set(&mut c.season_onset, val, ln, key, &mut warn),
                "season_amp" => set(&mut c.season_amp, val, ln, key, &mut warn),
                "season_warmup" => set(&mut c.season_warmup, val, ln, key, &mut warn),
                "sensorium" => set(&mut c.sensorium, val, ln, key, &mut warn),
                "resource_diffusion" => set(&mut c.resource_diffusion, val, ln, key, &mut warn),
                "protein_brain_cost" => set(&mut c.protein_brain_cost, val, ln, key, &mut warn),
                "protein_yield" => set(&mut c.protein_yield, val, ln, key, &mut warn),
                "resource_source_spacing" => set(&mut c.resource_source_spacing, val, ln, key, &mut warn),
                "receptor_cost" => set(&mut c.receptor_cost, val, ln, key, &mut warn),
                "receptor_max_radius" => set(&mut c.receptor_max_radius, val, ln, key, &mut warn),
                "morphology" => set(&mut c.morphology, val, ln, key, &mut warn),
                "morphology_cost" => set(&mut c.morphology_cost, val, ln, key, &mut warn),
                "innate_food_blind" => set(&mut c.innate_food_blind, val, ln, key, &mut warn),
                "sensor_knockout" => set(&mut c.sensor_knockout, val, ln, key, &mut warn),
                "k_repro" => set(&mut c.k_repro, val, ln, key, &mut warn),
                "maturity_age" => set(&mut c.maturity_age, val, ln, key, &mut warn),
                "offspring_endowment" => set(&mut c.offspring_endowment, val, ln, key, &mut warn),
                "repro_cost" => set(&mut c.repro_cost, val, ln, key, &mut warn),
                "k_repro_floor" => set(&mut c.k_repro_floor, val, ln, key, &mut warn),
                "cognition_cost" => set(&mut c.cognition_cost, val, ln, key, &mut warn),
                "cognition_floor" => set(&mut c.cognition_floor, val, ln, key, &mut warn),
                "surprise_scale" => set(&mut c.surprise_scale, val, ln, key, &mut warn),
                "mass_plasticity" => set(&mut c.mass_plasticity, val, ln, key, &mut warn),
                "growth_rate" => set(&mut c.growth_rate, val, ln, key, &mut warn),
                "catabolize_eff" => set(&mut c.catabolize_eff, val, ln, key, &mut warn),
                "size_max" => set(&mut c.size_max, val, ln, key, &mut warn),
                "species_dist" => set(&mut c.species_dist, val, ln, key, &mut warn),
                "species_every" => set(&mut c.species_every, val, ln, key, &mut warn),
                other => warn.push(format!("line {}: unknown key '{}'", ln, other)),
            }
        }
        (c, warn)
    }

    pub fn load_or_default(path: &str) -> Config {
        match std::fs::read_to_string(path) {
            Ok(s) => {
                let (c, warn) = Config::from_toml_str(&s);
                for w in &warn {
                    eprintln!("rules: {}", w);
                }
                eprintln!("rules: loaded {}", path);
                c
            }
            Err(_) => {
                eprintln!("rules: {} not found — using built-in defaults", path);
                Config::default()
            }
        }
    }
}

fn set<T: std::str::FromStr>(dst: &mut T, val: &str, ln: usize, key: &str, warn: &mut Vec<String>) {
    match val.parse::<T>() {
        Ok(x) => *dst = x,
        Err(_) => warn.push(format!("line {}: '{}' invalid for '{}'", ln, val, key)),
    }
}

/// Logistic squashing for the predation contest — graded, bounded (0,1).
#[inline]
// v6 lever #2 — a cell's effective energy capacity. The extra reserve comes from mass GROWN within
// life ABOVE the birth baseline, NOT from absolute body size: cap = energy_cap · (1 + max(0, size −
// birth)). So *growing* in plenty buys a reserve to draw down in scarcity (the "grow then burn"
// strategy the proposal intends) while being *born* big confers no free tank — which removes the
// directional genotype-size ratchet the absolute-size form created (D-055; Stage A confound). At
// size == birth the factor is exactly 1.0 (continuous with the non-plastic cell); mass_plasticity
// off → flat config cap → every tank read bit-identical (anchor-safe).
#[inline]
fn eff_cap(cfg: &Config, size: f32, birth: f32) -> f32 {
    if cfg.mass_plasticity > 0.0 {
        cfg.energy_cap * (1.0 + (size - birth).max(0.0))
    } else {
        cfg.energy_cap
    }
}

fn logistic(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

/// v6 — Hill number q=2 (inverse-Simpson) + dominance over a set of category counts.
///   eff = 1 / Σ pᵢ²  (effective # of equally-common categories; 1.0 = total monoculture)
///   dom = max pᵢ     (largest single-category share)
/// Both order-independent → safe over HashMap values.
fn hill_q2(counts: impl Iterator<Item = u32>, total: u32) -> (f32, f32) {
    if total == 0 {
        return (0.0, 0.0);
    }
    let inv = 1.0 / total as f32;
    let (mut sumsq, mut maxp) = (0.0f32, 0.0f32);
    for cnt in counts {
        if cnt == 0 {
            continue;
        }
        let p = cnt as f32 * inv;
        sumsq += p * p;
        if p > maxp {
            maxp = p;
        }
    }
    let eff = if sumsq > 0.0 { 1.0 / sumsq } else { 0.0 };
    (eff, maxp)
}

/// v6/D — one row of the per-patch-type microscope (`World::patch_report`). Pure observation.
#[derive(Clone, Debug, Default)]
pub struct PatchStat {
    pub type_id: usize,
    pub label: &'static str,
    pub pop: u32,
    pub producers: u32,
    pub predators: u32,
    pub scavengers: u32,
    pub mean_size: f32,
    pub mean_attack: f32,
    pub mean_brain: f32,
    pub brain_lo: usize,
    pub brain_hi: usize,
    pub brain_modes: usize,   // per-patch peaks — sympatric split shows up here
    pub species_eff: f32,     // inverse-Simpson over genome.species within the patch
}

/// v6/D PHASE 0 — principled morph count via a 1-D Gaussian-mixture + BIC model selection
/// (D-044: the genome-distance labeler is too coarse; σ and Sarle's BC both lie — BC flags skew as
/// bimodal). Fits K=1..kmax mixtures by deterministic EM (quantile init, fixed iters, no RNG) and
/// returns the K minimizing BIC = -2·loglik + (3K-1)·ln(n). Pure observation. K≥2 = real ≥2 morphs.
pub fn gmm_bic_k(vals: &[f64], kmax: usize) -> usize {
    let n = vals.len();
    if n < 8 {
        return 1;
    }
    // overall variance; if ~constant, one mode.
    let mean = vals.iter().sum::<f64>() / n as f64;
    let var0 = vals.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n as f64;
    if var0 < 1e-9 {
        return 1;
    }
    let var_floor = (var0 * 1e-4).max(1e-9);
    let mut sorted = vals.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let (mut best_k, mut best_bic) = (1usize, f64::INFINITY);
    for k in 1..=kmax.max(1) {
        // deterministic init: means at evenly-spaced quantiles, equal weights, shared variance
        let mut mu = vec![0.0f64; k];
        for j in 0..k {
            let q = (j as f64 + 0.5) / k as f64;
            mu[j] = sorted[((q * n as f64) as usize).min(n - 1)];
        }
        let mut va = vec![var0.max(var_floor); k];
        let mut w = vec![1.0f64 / k as f64; k];
        let mut ll = f64::NEG_INFINITY;
        for _ in 0..60 {
            // E-step + accumulate M-step sums in one fixed-order pass
            let (mut sw, mut swx, mut swx2) = (vec![0.0; k], vec![0.0; k], vec![0.0; k]);
            let mut new_ll = 0.0f64;
            for &x in vals {
                let mut resp = vec![0.0f64; k];
                let mut tot = 0.0f64;
                for j in 0..k {
                    let d = x - mu[j];
                    let p = w[j] / (2.0 * std::f64::consts::PI * va[j]).sqrt()
                        * (-(d * d) / (2.0 * va[j])).exp();
                    resp[j] = p;
                    tot += p;
                }
                if tot <= 1e-300 {
                    continue;
                }
                new_ll += tot.ln();
                for j in 0..k {
                    let r = resp[j] / tot;
                    sw[j] += r;
                    swx[j] += r * x;
                    swx2[j] += r * x * x;
                }
            }
            for j in 0..k {
                if sw[j] > 1e-9 {
                    w[j] = sw[j] / n as f64;
                    mu[j] = swx[j] / sw[j];
                    va[j] = (swx2[j] / sw[j] - mu[j] * mu[j]).max(var_floor);
                }
            }
            if (new_ll - ll).abs() < 1e-6 {
                ll = new_ll;
                break;
            }
            ll = new_ll;
        }
        let params = (3 * k - 1) as f64;
        let bic = -2.0 * ll + params * (n as f64).ln();
        if bic < best_bic - 1e-6 {
            best_bic = bic;
            best_k = k;
        }
    }
    best_k
}

/// v6/D PHASE 0 — continuous companion to the mode count: the deepest normalized valley between the
/// two tallest separated peaks of a (smoothed) histogram. 0 = no valley (unimodal), →1 = deep split.
/// A cheap, deterministic bimodality depth (NOT Hartigan's dip — that's a later upgrade).
pub fn valley_depth(bins: &[u32]) -> f32 {
    let n = bins.len();
    if n < 3 {
        return 0.0;
    }
    let sm: Vec<f64> = (0..n)
        .map(|i| {
            let l = if i > 0 { bins[i - 1] } else { 0 } as f64;
            let r = if i + 1 < n { bins[i + 1] } else { 0 } as f64;
            (l + 2.0 * bins[i] as f64 + r) / 4.0
        })
        .collect();
    let gpk = sm.iter().cloned().fold(0.0f64, f64::max).max(1.0);
    let maxima: Vec<usize> = (0..n)
        .filter(|&i| {
            let l = if i > 0 { sm[i - 1] } else { -1.0 };
            let r = if i + 1 < n { sm[i + 1] } else { -1.0 };
            sm[i] >= l && sm[i] > r && sm[i] >= 0.10 * gpk
        })
        .collect();
    let mut best = 0.0f64;
    for w2 in maxima.windows(2) {
        let (a, b) = (w2[0], w2[1]);
        let valley = sm[a..=b].iter().cloned().fold(f64::INFINITY, f64::min);
        let smaller = sm[a].min(sm[b]).max(1e-9);
        let depth = (smaller - valley) / smaller;
        if depth > best {
            best = depth;
        }
    }
    best as f32
}

/// v7 (post-F-15) — **Hartigan & Hartigan's dip statistic** (1985, *Ann. Statist.* 13(1):70–84;
/// algorithm AS 217). The paper's §4.2/§6 named this as the rigorous mode test still outstanding;
/// this closes it. The dip is the sup-norm distance from the empirical CDF to the *nearest*
/// unimodal CDF — so unlike σ and Sarle's BC it cannot be fooled by skew, and unlike `valley_depth`
/// it is binning-free (it works on the raw sample, not a 16-bin histogram).
///
/// Fully deterministic and RNG-free: exact rational comparisons on the sorted sample, fixed
/// iteration order. Pure observation — it never touches world state, so the anchor is preserved.
/// Input need not be sorted. Returns the dip statistic in [0, 0.25]; larger = more multimodal.
pub fn dip_stat(vals: &[f64]) -> f64 {
    let n = vals.len();
    if n < 2 {
        return 0.0;
    }
    let mut x = vals.to_vec();
    x.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if x[n - 1] <= x[0] {
        return 0.0; // degenerate (all equal) — unimodal by definition
    }
    // `mn[j]`: the index the greatest-convex-minorant fit combines j down to (left→right pass).
    // `mj[k]`: the same for the least-concave-majorant (right→left pass). AS 217 step 1.
    let mut mn = vec![0usize; n];
    for j in 1..n {
        mn[j] = j - 1;
        loop {
            let mnj = mn[j];
            if mnj == 0 {
                break;
            }
            let mnmnj = mn[mnj];
            // convexity test, cross-multiplied so no division is needed
            if (x[j] - x[mnj]) * ((mnj - mnmnj) as f64) < (x[mnj] - x[mnmnj]) * ((j - mnj) as f64) {
                break;
            }
            mn[j] = mnmnj;
        }
    }
    let mut mj = vec![0usize; n];
    mj[n - 1] = n - 1;
    for k in (0..n - 1).rev() {
        mj[k] = k + 1;
        loop {
            let mjk = mj[k];
            if mjk == n - 1 {
                break;
            }
            let mjmjk = mj[mjk];
            if (x[k] - x[mjk]) * ((mjk as f64) - (mjmjk as f64))
                < (x[mjk] - x[mjmjk]) * ((k as f64) - (mjk as f64))
            {
                break;
            }
            mj[k] = mjmjk;
        }
    }
    // AS 217 step 2: alternately fit the GCM on the left and the LCM on the right of the working
    // interval [low, high], take the larger of the two, then shrink the interval to the touching
    // pair. All arithmetic below is in *count* units; the final answer is divided by 2n.
    let (mut low, mut high) = (0usize, n - 1);
    let mut dip = 1.0f64; // the minimum attainable dip, in count units
    let mut gcm = vec![0usize; n + 1];
    let mut lcm = vec![0usize; n + 1];
    loop {
        // change points of the GCM, walking down from `high`
        gcm[0] = high;
        let mut i = 0usize;
        while gcm[i] > low {
            gcm[i + 1] = mn[gcm[i]];
            i += 1;
        }
        let l_gcm = i;
        let mut ig = l_gcm;
        let mut ix = l_gcm as isize - 1;
        // change points of the LCM, walking up from `low`
        lcm[0] = low;
        let mut i = 0usize;
        while lcm[i] < high {
            lcm[i + 1] = mj[lcm[i]];
            i += 1;
        }
        let l_lcm = i;
        let mut ih = l_lcm;
        let mut iv = 1usize;
        // the largest vertical distance between the two fits
        let mut d = 0.0f64;
        if l_gcm != 1 || l_lcm != 1 {
            loop {
                let gcmix = gcm[ix.max(0) as usize];
                let lcmiv = lcm[iv];
                if gcmix > lcmiv {
                    // the next change point belongs to the LCM — measure to the GCM segment
                    let gcmi1 = gcm[(ix + 1).max(0) as usize];
                    let dx = ((lcmiv as f64) - (gcmi1 as f64) + 1.0)
                        - (x[lcmiv] - x[gcmi1]) * ((gcmix as f64) - (gcmi1 as f64))
                            / (x[gcmix] - x[gcmi1]);
                    iv += 1;
                    if dx >= d {
                        d = dx;
                        ig = (ix + 1).max(0) as usize;
                        ih = iv - 1;
                    }
                } else {
                    // the next change point belongs to the GCM — measure to the LCM segment
                    let lcmiv1 = lcm[iv - 1];
                    let dx = (x[gcmix] - x[lcmiv1]) * ((lcmiv as f64) - (lcmiv1 as f64))
                        / (x[lcmiv] - x[lcmiv1])
                        - ((gcmix as f64) - (lcmiv1 as f64) - 1.0);
                    ix -= 1;
                    if dx >= d {
                        d = dx;
                        ig = (ix + 1).max(0) as usize;
                        ih = iv;
                    }
                }
                if ix < 0 {
                    ix = 0;
                }
                if iv > l_lcm {
                    iv = l_lcm;
                }
                if gcm[ix as usize] == lcm[iv] {
                    break;
                }
            }
        } else {
            d = 1.0;
        }
        if d < dip {
            break;
        }
        // the dip contributed by the convex minorant …
        let mut dip_l = 0.0f64;
        for j in ig..l_gcm {
            let (jb, je) = (gcm[j + 1], gcm[j]);
            let mut max_t = 1.0f64;
            if je > jb + 1 && x[je] != x[jb] {
                let c = ((je as f64) - (jb as f64)) / (x[je] - x[jb]);
                for jr in jb..=je {
                    let t = ((jr as f64) - (jb as f64) + 1.0) - (x[jr] - x[jb]) * c;
                    if max_t < t {
                        max_t = t;
                    }
                }
            }
            if dip_l < max_t {
                dip_l = max_t;
            }
        }
        // … and by the concave majorant
        let mut dip_u = 0.0f64;
        for j in ih..l_lcm {
            let (jb, je) = (lcm[j], lcm[j + 1]);
            let mut max_t = 1.0f64;
            if je > jb + 1 && x[je] != x[jb] {
                let c = ((je as f64) - (jb as f64)) / (x[je] - x[jb]);
                for jr in jb..=je {
                    let t = (x[jr] - x[jb]) * c - ((jr as f64) - (jb as f64) - 1.0);
                    if max_t < t {
                        max_t = t;
                    }
                }
            }
            if dip_u < max_t {
                dip_u = max_t;
            }
        }
        let dipnew = dip_l.max(dip_u);
        if dip < dipnew {
            dip = dipnew;
        }
        let (nlow, nhigh) = (gcm[ig], lcm[ih]);
        if low == nlow && high == nhigh {
            break;
        }
        low = nlow;
        high = nhigh;
    }
    dip / (2.0 * n as f64)
}

/// v7 — dip statistic **with a deterministic significance level**. Hartigan's p-value needs the
/// distribution of the dip under the uniform null; the usual route is a bootstrap, which would
/// normally inject randomness. Here the bootstrap runs on its own `Rng` seeded with a fixed
/// constant, entirely separate from the world RNG — so the test is exactly reproducible run to run
/// and the world hash is untouched. Returns `(dip, p)`; p = fraction of uniform-null samples of the
/// same size whose dip is at least as large. Small p = reject unimodality.
pub fn dip_test(vals: &[f64], n_boot: usize) -> (f64, f64) {
    let d = dip_stat(vals);
    let n = vals.len();
    if n < 8 || n_boot == 0 {
        return (d, 1.0);
    }
    // Fixed, documented seed: the calibration is a property of the instrument, not of the run.
    let mut rng = crate::rng::Rng::new(0x0D1_9_7E57);
    let mut ge = 0usize;
    let mut buf = vec![0.0f64; n];
    for _ in 0..n_boot {
        for v in buf.iter_mut() {
            *v = rng.next_f32() as f64;
        }
        if dip_stat(&buf) >= d {
            ge += 1;
        }
    }
    (d, (ge as f64) / (n_boot as f64))
}

/// v7 (F-15's instrument problem) — the **floored split verdict**. During a collapse the
/// time-averaged counters kept reading ~2.5 morphs while `size_std` fell ~110-fold to 0.0016 in a
/// population of ~30 heading to zero: a split of ±0.002 in 30 cells is not a polymorphism. A mode
/// count is only interpretable if the distribution has absolute spread and the sample can support
/// the fit. Returns `(split, reason)` — `reason` is empty when the verdict passes, otherwise it
/// names the floor that vetoed it, so a run reports *why* a count was discounted.
///
/// Floors are supplied by the caller (`mode_spread_floor` / `mode_pop_floor`); at their 0 defaults
/// the floors are inert, but see the agreement rule below — the count itself is dual-counter.
///
/// **Agreement rule (D-060).** The counters must *agree*: `modes >= 2 && gmm_k >= 2`. This function
/// previously used `||`, which made it the only place in the programme that would certify a split on
/// one counter alone — disagreeing with §4.2 of the paper ("we count morphs three ways and require
/// agreement"), with §5.2's "clean dual-counter splits", and with `analyze_grid.py`, all of which use
/// AND. The `||` also had a known false positive: F-18 showed GMM-BIC's count rises with sample size,
/// so the §5.4 food-glut ablation (valley 1, GMM-BIC 2, ~2,000 cells) printed "BODY SPLIT" for the
/// one ablation whose published result is that the split *erodes*. GMM-BIC alone is not evidence of a
/// split; that is the whole content of F-18.
pub fn split_verdict(
    modes: usize,
    gmm_k: usize,
    spread: f32,
    pop: u32,
    spread_floor: f32,
    pop_floor: u32,
) -> (bool, &'static str) {
    if modes < 2 && gmm_k < 2 {
        return (false, "");
    }
    if modes < 2 || gmm_k < 2 {
        return (false, "counters disagree");
    }
    if spread_floor > 0.0 && spread < spread_floor {
        return (false, "below spread floor");
    }
    if pop_floor > 0 && pop < pop_floor {
        return (false, "below population floor");
    }
    (true, "")
}

/// v6/D — patch-field geometry (the HARD spatial lever). Pure function of tile position, so it's
/// usable both by the energy update (mutating self) and the microscope (borrowing self) with no
/// borrow conflict. Returns 0 = DEAD band (no food), 1 = garden EDGE (within `edge` of a dead band
/// — the prey-flux / hunter contact zone), 2 = garden INTERIOR (safe autotroph). Each `period`×
/// `period` cell has a `gap`-wide dead band on its low-x and low-y sides → discrete gardens.
pub fn patch_class(xi: usize, yi: usize, period: usize, gap: usize, edge: usize) -> usize {
    let period = period.max(1);
    let lx = xi % period;
    let ly = yi % period;
    if lx < gap || ly < gap {
        return 0; // dead band
    }
    // distance (in garden tiles) to the nearest dead edge along each axis
    let dx = (lx - gap).min(period.saturating_sub(1) - lx);
    let dy = (ly - gap).min(period.saturating_sub(1) - ly);
    if dx.min(dy) < edge {
        1 // edge
    } else {
        2 // interior
    }
}

/// v6/D — count SEPARATED modes in a histogram: the honest "how many peaks?" test that
/// neither σ nor Sarle's BC can give (σ can't tell one fat peak from two; BC flags any
/// skew/tail as bimodal). Smooth `[1,2,1]`, find local maxima ≥10% of the global peak, then
/// keep only maxima split by a real valley (dip < 0.5× the smaller flanking peak). Pure math.
pub fn count_modes(bins: &[u32]) -> usize {
    let n = bins.len();
    if n == 0 {
        return 0;
    }
    let sm: Vec<f64> = (0..n)
        .map(|i| {
            let l = if i > 0 { bins[i - 1] } else { 0 } as f64;
            let r = if i + 1 < n { bins[i + 1] } else { 0 } as f64;
            (l + 2.0 * bins[i] as f64 + r) / 4.0
        })
        .collect();
    let gpk = sm.iter().cloned().fold(0.0f64, f64::max).max(1.0);
    let mut maxima: Vec<usize> = Vec::new();
    for i in 0..n {
        let l = if i > 0 { sm[i - 1] } else { -1.0 };
        let r = if i + 1 < n { sm[i + 1] } else { -1.0 };
        if sm[i] >= l && sm[i] > r && sm[i] >= 0.10 * gpk {
            maxima.push(i);
        }
    }
    let mut kept = if maxima.is_empty() { 0 } else { 1 };
    for w2 in maxima.windows(2) {
        let (a, b) = (w2[0], w2[1]);
        let valley = sm[a..=b].iter().cloned().fold(f64::INFINITY, f64::min);
        if valley < 0.5 * sm[a].min(sm[b]) {
            kept += 1;
        }
    }
    kept
}

/// Kin recognition (affordance C) — two cells are kin if their visible colour is close.
/// The substrate already exposes colour as a heritable, visible trait, so kin-ness is an
/// evolved proxy (lineages that diverge in colour stop being kin), never a hard pedigree.
#[inline]
fn is_kin(g: &Genome, other: &CellView, threshold: f32) -> bool {
    let cdiff =
        (other.cr - g.col_r).abs() + (other.cg - g.col_g).abs() + (other.cb - g.col_b).abs();
    cdiff < threshold
}

#[inline]
fn fnv(h: &mut u64, v: u64) {
    *h ^= v;
    *h = h.wrapping_mul(0x0000_0100_0000_01b3);
}
#[inline]
fn q(v: f32) -> u64 {
    (v.clamp(-1000.0, 1000.0) * 100.0) as i64 as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genome::Genome;

    // Build a world with no seeded soup, then place synthetic cells by hand.
    fn empty_world() -> World {
        let mut cfg = Config::default();
        cfg.width = 60;
        cfg.height = 60;
        cfg.initial_cells = 0;
        let mut w = World::with_config(1, cfg);
        w.cells.clear();
        w
    }

    fn put(w: &mut World, x: f32, y: f32, vx: f32, vy: f32) {
        let mut rng = Rng::new(7);
        let g = Genome::random(&mut rng);
        let id = w.next_id;
        w.next_id += 1;
        let mut c = Cell::new(id, NO_PARENT, 0, x, y, 1.0, g);
        c.vx = vx;
        c.vy = vy;
        c.speed = (vx * vx + vy * vy).sqrt();
        w.cells.push(c);
    }

    // The integration detector must label: scattered ≈ 0 < dense-random < coordinated ≈ 1.
    #[test]
    fn integration_labels_obvious_cases() {
        // scattered: cells far apart, each alone in its neighbourhood
        let mut w = empty_world();
        for k in 0..6 {
            put(&mut w, 5.0 + k as f32 * 9.0, 5.0, 0.3, 0.0);
        }
        let scattered = w.integration_summary().0;

        // dense but uncoordinated: same spot, velocities cancelling (8 → cohesion saturates)
        let mut w = empty_world();
        for k in 0..8 {
            let dir = if k % 2 == 0 { 0.3 } else { -0.3 };
            put(&mut w, 30.0, 30.0, dir, 0.0);
        }
        let crowd = w.integration_summary().0;

        // dense AND coordinated: same spot, all moving the same way
        let mut w = empty_world();
        for _ in 0..8 {
            put(&mut w, 30.0, 30.0, 0.3, 0.0);
        }
        let unit = w.integration_summary().0;

        assert!(scattered < 0.05, "scattered should be ~0, got {scattered}");
        assert!(crowd > scattered + 0.2, "a crowd should read above scattered: {crowd} vs {scattered}");
        assert!(unit > crowd + 0.2, "a coordinated unit should read above a crowd: {unit} vs {crowd}");
        assert!(unit > 0.9, "a fully coordinated cluster should approach 1, got {unit}");
    }

    // Within-life plasticity (affordance B): a positive reward + positive eligibility must
    // strengthen the learned overlay; and offspring must NOT inherit it (no Lamarckism).
    #[test]
    fn plasticity_learns_and_is_not_inherited() {
        let mut w = empty_world();
        let mut rng = Rng::new(3);
        let mut g = Genome::random(&mut rng);
        g.learning_rate = 1.0;
        let mut c = Cell::new(0, NO_PARENT, 0, 30.0, 30.0, 1.0, g);
        let nc = c.plastic.len();
        assert!(nc > 0);
        // newborn overlay is a clean slate
        assert!(c.plastic.iter().all(|&p| p == 0.0), "offspring must start at plastic = 0");
        // stage a positive reward (energy rose since last tick) and positive eligibility
        c.prev_energy = 0.2;
        c.energy = 1.0; // reward = +0.8
        for e in c.elig.iter_mut() {
            *e = 0.5;
        }
        w.next_id = 1;
        w.cells.push(c);
        w.step();
        let moved = w.cells[0].plastic.iter().any(|&p| p > 0.05);
        assert!(moved, "a rewarded cell with eligibility should strengthen its learned overlay");
    }

    // Mimicry detector (affordance C audit): a same-colour cell of a DIFFERENT lineage must
    // register as cross-lineage colour-kin; a single lineage sharing colour must not.
    #[test]
    fn mimicry_detects_cross_lineage_colour_kin() {
        let put_cl = |w: &mut World, lineage: u32, col: f32| {
            let mut rng = Rng::new(9);
            let mut g = Genome::random(&mut rng);
            g.col_r = col;
            g.col_g = col;
            g.col_b = col; // identical colour ⇒ colour-kin
            let id = w.next_id;
            w.next_id += 1;
            let mut c = Cell::new(id, NO_PARENT, 0, 30.0, 30.0, 1.0, g);
            c.lineage = lineage;
            w.cells.push(c);
        };
        // control: one lineage, one colour → no cross-lineage colour-kin
        let mut w = empty_world();
        for _ in 0..3 {
            put_cl(&mut w, 1, 0.5);
        }
        assert!(w.mimicry_index() < 0.01, "single lineage sharing colour is not mimicry");

        // mimic: a 2nd lineage wears the same colour as a 1st-lineage pair
        let mut w = empty_world();
        put_cl(&mut w, 1, 0.5);
        put_cl(&mut w, 1, 0.5);
        put_cl(&mut w, 2, 0.5); // the mimic
        assert!(
            w.mimicry_index() > 0.5,
            "a same-colour cell of a different lineage must read as mimicry, got {}",
            w.mimicry_index()
        );
    }

    // Affordance D (D1): cells that express CAMs and share a homophilic key must form a
    // PERSISTENT multi-cell cluster (bond graph connected component ≥ 3) — and matching
    // keys are required (a mismatched-key cell must NOT join).
    #[test]
    fn adhesion_forms_persistent_clusters() {
        use crate::genome::{Brain, Conn, OUT_ADHERE};
        // a cell wired to constitutively express adhesion (bias→OUT_ADHERE), no movement output
        let sticky = |w: &mut World, key: f32| {
            let mut rng = Rng::new(11);
            let mut g = Genome::random(&mut rng);
            g.adhesion = 1.2;
            g.adhesion_key = key;
            g.size = 0.6;
            g.mutation_rate = 0.1;
            g.brain = Brain {
                n_nodes: crate::genome::N_IO,
                conns: vec![Conn { from: 0, to: OUT_ADHERE as u16, w: 3.0, enabled: true }],
                receptors: Vec::new(),
            };
            let id = w.next_id;
            w.next_id += 1;
            let mut c = Cell::new(id, NO_PARENT, 0, 30.0, 30.0, 1.0, g);
            c.act = vec![0.0; crate::genome::N_IO];
            w.cells.push(c);
        };

        // four matching-key sticky cells in one spot + one mismatched-key intruder
        let mut w = empty_world();
        for _ in 0..4 {
            sticky(&mut w, 0.5);
        }
        sticky(&mut w, 0.95); // different CAM type → must not bond with the key-0.5 group

        for _ in 0..6 {
            w.step();
        }
        let (_bf, _mc, maxc) = w.cluster_summary();
        assert!(maxc >= 3, "matching-key sticky cells must form a cluster ≥3, got max {maxc}");
        // D3: the structural-integration detector must light up a real cluster (Σ > 0)
        assert!(
            w.structural_integration_summary().0 > 0.0,
            "structural integration Σ must be positive for a formed cluster"
        );

        // the intruder (key 0.95) must be solo — homophilic binding excludes it
        let intruder = w.cells.iter().find(|c| c.alive && c.genome.adhesion_key > 0.9);
        assert!(
            intruder.map(|c| c.bonds.is_empty()).unwrap_or(true),
            "a mismatched-key cell must not join the cluster"
        );
    }

    // v6 diversity instrument: a monoculture (one lineage) must read lineage_eff ≈ 1; an even
    // spread of N lineages must read ≈ N. This is the radiation/collapse baseline measure.
    #[test]
    fn diversity_reads_monoculture_vs_spread() {
        let put_lin = |w: &mut World, lineage: u32| {
            let mut rng = Rng::new(13);
            let g = Genome::random(&mut rng);
            let id = w.next_id;
            w.next_id += 1;
            let mut c = Cell::new(id, NO_PARENT, 0, 30.0, 30.0, 1.0, g);
            c.lineage = lineage;
            c.last_feed = FEED_PHOTO;
            c.speed = 0.0; // sessile → all share one guild, so ecotype_eff ≈ 1 in both cases
            w.cells.push(c);
        };

        // monoculture: 12 cells, all lineage 1 → effective # of lineages ≈ 1, dominance ≈ 1
        let mut w = empty_world();
        for _ in 0..12 {
            put_lin(&mut w, 1);
        }
        let (le, ld, _ee, _ed) = w.diversity_summary();
        assert!((le - 1.0).abs() < 0.01, "monoculture lineage_eff must be ~1, got {le}");
        assert!((ld - 1.0).abs() < 0.01, "monoculture lineage_dom must be ~1, got {ld}");

        // even spread: 4 lineages × 3 cells → effective # of lineages ≈ 4, dominance ≈ 0.25
        let mut w = empty_world();
        for lin in 1..=4 {
            for _ in 0..3 {
                put_lin(&mut w, lin);
            }
        }
        let (le, ld, _ee, _ed) = w.diversity_summary();
        assert!((le - 4.0).abs() < 0.01, "even 4-lineage spread must read lineage_eff ~4, got {le}");
        assert!((ld - 0.25).abs() < 0.01, "even 4-lineage spread dominance must be ~0.25, got {ld}");
    }

    // v6 lever #2 — ANCHOR GUARD: with mass_plasticity off, every cell's realized somatic size must
    // stay exactly equal to its genome.size for its whole life (no remodeling, no node, no drift).
    // This is the unit-level statement of "the off-state is bit-identical".
    #[test]
    fn mass_plasticity_off_keeps_size_frozen_at_birth() {
        let mut cfg = Config::default();
        cfg.width = 80;
        cfg.height = 80;
        cfg.initial_cells = 200;
        assert_eq!(cfg.mass_plasticity, 0.0, "default must be off");
        let mut w = World::with_config(123, cfg);
        for _ in 0..1500 {
            w.step();
        }
        let mut checked = 0u32;
        for c in w.cells.iter().filter(|c| c.alive) {
            assert_eq!(
                c.size, c.genome.size,
                "lever off: realized size must equal genome.size (cell {})", c.id
            );
            checked += 1;
        }
        assert!(checked > 0, "expected a surviving population to check");
    }

    // v6 lever #2 — the MECHANISM is live (isolated from selection/decline): a cell whose OUT_GROW
    // node is hand-wired to fire positive, given spare energy and headroom, MUST grow within a tick
    // when the lever is on. (The staged A→B→C experiments judge whether selection RETAINS it — that's
    // a separate question this test deliberately does not touch.)
    #[test]
    fn mass_plasticity_grows_a_wired_well_fed_cell() {
        use crate::genome::{Brain, Conn, N_IO};
        let mut cfg = Config::default();
        cfg.width = 40;
        cfg.height = 40;
        cfg.initial_cells = 0;
        cfg.mass_plasticity = 1.0;
        cfg.growth_rate = 0.1;
        cfg.catabolize_eff = 0.6;
        cfg.size_max = 3.0;
        let mut w = World::with_config(1, cfg);
        w.cells.clear();
        let mut rng = Rng::new(7);
        let mut g = Genome::random(&mut rng);
        g.size = 1.0;
        // reserve a fresh grow node and wire bias(0)→grow at high weight → OUT_GROW saturates positive
        let gn = N_IO as u16;
        g.brain = Brain {
            n_nodes: N_IO + 1,
            conns: vec![Conn { from: 0, to: gn, w: 5.0, enabled: true }],
            receptors: Vec::new(),
        };
        g.grow_node = gn;
        let id = w.next_id;
        w.next_id += 1;
        let mut c = Cell::new(id, NO_PARENT, 0, 20.0, 20.0, 1.4, g);
        c.energy = 1.4; // plenty to spend on mass
        w.cells.push(c);
        let s0 = w.cells[0].size;
        w.step();
        assert!(
            w.cells[0].alive && w.cells[0].size > s0 + 1e-4,
            "a wired, well-fed cell must grow when the lever is on ({} -> {})",
            s0, w.cells[0].size
        );
    }

    // ── v7 (post-F-15) — the instrument upgrades ──────────────────────────────────────────────

    #[test]
    fn dip_is_small_for_a_unimodal_sample() {
        // A uniform grid is the dip's null case: the ECDF *is* (nearly) its own convex minorant,
        // so the statistic must sit at the 1/n floor, not flag a split.
        let n = 200;
        let u: Vec<f64> = (0..n).map(|i| i as f64 / n as f64).collect();
        let d = dip_stat(&u);
        assert!(d <= 2.0 / n as f64, "uniform sample must not dip: got {}", d);
        // A single smooth tight cluster likewise sits at the floor.
        let one: Vec<f64> = (0..n)
            .map(|i| {
                let u = (i as f64 + 0.5) / n as f64;
                1.0 + (u - 0.5) * (u - 0.5).abs() * 0.01
            })
            .collect();
        assert!(dip_stat(&one) <= 2.0 / n as f64, "one cluster must not dip: {}", dip_stat(&one));
        // But the dip is honest about discreteness: a 7-atom sawtooth IS multimodal, and it says so.
        // (This value is cross-checked against an independent port of AS 217 — they agree bitwise.)
        let saw: Vec<f64> = (0..n).map(|i| 1.0 + (i % 7) as f64 * 1e-3).collect();
        assert!(dip_stat(&saw) > 0.05, "7 atoms are 7 modes: {}", dip_stat(&saw));
    }

    #[test]
    fn dip_matches_an_independent_reference_implementation() {
        // Regression guard: these are the values produced by a separate, independently-written port
        // of Hartigan's AS 217 (see `paper/RESEARCH_RESULTS_2026-07-28` workup). Agreement here is
        // what licenses reporting the dip as "Hartigan's dip" rather than as a bespoke statistic.
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        let uni: Vec<f64> = (0..200).map(|i| i as f64 / 200.0).collect();
        assert!(close(dip_stat(&uni), 0.0025), "{}", dip_stat(&uni));
        let saw: Vec<f64> = (0..200).map(|i| 1.0 + (i % 7) as f64 * 1e-3).collect();
        assert!(close(dip_stat(&saw), 0.07250000000000804), "{}", dip_stat(&saw));
        let cl = |c: f64| -> Vec<f64> { (0..60).map(|i| c + (i as f64 - 30.0) * 0.001).collect() };
        let mut bim = cl(0.0);
        bim.extend(cl(1.0));
        assert!(close(dip_stat(&bim), 0.23525000000000001), "{}", dip_stat(&bim));
    }

    #[test]
    fn dip_is_maximal_for_two_separated_masses() {
        // Half the mass at 0, half at 1 is the theoretical worst case for unimodality; Hartigan's
        // dip is bounded above by 0.25 and this configuration attains it.
        let mut v: Vec<f64> = vec![0.0; 100];
        v.extend(vec![1.0; 100]);
        let d = dip_stat(&v);
        assert!(d > 0.20 && d <= 0.2501, "two point masses should dip ≈0.25: got {}", d);
    }

    #[test]
    fn dip_grows_as_two_clusters_separate() {
        // Monotonicity is the property the paper actually leans on: the instrument must respond to
        // separation, not to spread. Each cluster keeps identical internal spread throughout.
        let cluster = |c: f64| -> Vec<f64> { (0..60).map(|i| c + (i as f64 - 30.0) * 0.001).collect() };
        let mut prev = -1.0;
        for gap in [0.0f64, 0.05, 0.2, 1.0] {
            let mut v = cluster(0.0);
            v.extend(cluster(gap));
            let d = dip_stat(&v);
            assert!(d >= prev - 1e-9, "dip must not fall as the gap widens ({} -> {})", prev, d);
            prev = d;
        }
        assert!(prev > 0.15, "a well-separated pair must dip clearly: {}", prev);
    }

    #[test]
    fn dip_is_deterministic_and_order_independent() {
        // Pure observation: same sample, same answer, regardless of input order — this is what lets
        // the instrument run inside a bit-reproducible world without perturbing it.
        let a: Vec<f64> = (0..97).map(|i| ((i * 37) % 97) as f64 * 0.01).collect();
        let mut b = a.clone();
        b.reverse();
        assert_eq!(dip_stat(&a).to_bits(), dip_stat(&b).to_bits());
        let (d1, p1) = dip_test(&a, 50);
        let (d2, p2) = dip_test(&a, 50);
        assert_eq!(d1.to_bits(), d2.to_bits());
        assert_eq!(p1.to_bits(), p2.to_bits(), "the fixed-seed bootstrap must be reproducible");
    }

    #[test]
    fn dip_test_separates_unimodal_from_bimodal() {
        // The verdict the paper needs: reject unimodality for a real split, retain it for a skewed
        // unimodal sample — the exact case where Sarle's BC gives a false positive (§4.1).
        let skewed: Vec<f64> = (0..150).map(|i| (i as f64 / 150.0).powi(3)).collect();
        let (_, p_uni) = dip_test(&skewed, 200);
        let mut bim: Vec<f64> = (0..75).map(|i| i as f64 * 0.002).collect();
        bim.extend((0..75).map(|i| 1.0 + i as f64 * 0.002));
        let (_, p_bi) = dip_test(&bim, 200);
        assert!(p_uni > 0.10, "skewed-unimodal must not be rejected (p={})", p_uni);
        assert!(p_bi < 0.01, "a clean split must be rejected as unimodal (p={})", p_bi);
    }

    #[test]
    fn viability_floors_veto_a_split_in_a_collapsing_population() {
        // F-15's instrument problem, as a test. Seed 7 at tick 250k: counters read a split while
        // size_std had fallen to 0.0016 in ~30 cells. With the floors on, that must NOT read split;
        // at the healthy phase (spread 0.17, pop 500) it must.
        let (dying, why) = split_verdict(2, 3, 0.0016, 30, 0.02, 100);
        assert!(!dying, "a ±0.002 spread in 30 cells is not a polymorphism");
        assert_eq!(why, "below spread floor");
        let (healthy, why2) = split_verdict(2, 3, 0.17, 500, 0.02, 100);
        assert!(healthy && why2.is_empty(), "the healthy phase must still read as a split");
        // A viable spread but too few cells to fit a 3-component mixture is vetoed on population.
        let (thin, why3) = split_verdict(2, 2, 0.17, 40, 0.02, 100);
        assert!(!thin && why3 == "below population floor");
        // Floors at their 0 defaults are inert — the spread/pop vetoes do not fire.
        assert!(split_verdict(2, 3, 0.0016, 30, 0.0, 0).0);
        assert!(!split_verdict(1, 1, 0.9, 9000, 0.0, 0).0);
    }

    #[test]
    fn split_verdict_requires_the_counters_to_agree() {
        // D-060 / F-18. GMM-BIC's morph count rises with sample size, so a GMM-only "split" in a
        // large population is the one false positive we know this instrument has. The paper's
        // criterion is dual-counter agreement everywhere (§4.2, §5.2, analyze_grid.py); the CLI
        // verdict must match it.
        //
        // The regression case is §5.4's food-glut ablation as published: valley reads 1 mode,
        // GMM-BIC reads 2, spread 0.04 and ~2,000 cells clear both floors. Under the old `||` this
        // printed "BODY SPLIT" for the one ablation whose result is that the split ERODES.
        let (glut, why) = split_verdict(1, 2, 0.04, 2016, 0.02, 100);
        assert!(!glut, "a GMM-only count in a large population is F-18's false positive");
        assert_eq!(why, "counters disagree");
        // Symmetric: valley alone is not enough either.
        assert_eq!(split_verdict(2, 1, 0.19, 364, 0.02, 100), (false, "counters disagree"));
        // Agreement passes, and the floors still apply on top of it.
        assert!(split_verdict(2, 2, 0.19, 364, 0.02, 100).0);
        assert_eq!(split_verdict(3, 3, 0.0016, 30, 0.02, 100).1, "below spread floor");
        // Neither counter fires → not counted at all, and no veto reason to report.
        assert_eq!(split_verdict(1, 1, 0.19, 364, 0.02, 100), (false, ""));
    }

    #[test]
    fn mutation_scale_is_inert_at_one() {
        // The anchor contract for the new substrate knob: at 1.0 the branch is skipped, so a
        // mutation draw is bit-identical to the pre-v7 code path.
        use crate::genome::mutate;
        let mut r1 = Rng::new(12345);
        let mut g1 = Genome::random(&mut Rng::new(99));
        let mut r2 = Rng::new(12345);
        let mut g2 = g1.clone();
        mutate(&mut g1, &mut r1, 0.3, 0.0, 0.0, 0.0, 0.0, 1.0);
        mutate(&mut g2, &mut r2, 0.3, 0.0, 0.0, 0.0, 0.0, 1.0);
        assert_eq!(g1.size.to_bits(), g2.size.to_bits());
        assert_eq!(r1.next_u64(), r2.next_u64(), "RNG stream must be untouched");
        // And it is a real lever when turned down: a much lower scale mutates strictly less often.
        let count_changes = |scale: f32| -> usize {
            let mut n = 0;
            for s in 0..400u64 {
                let base = Genome::random(&mut Rng::new(1000 + s));
                let mut g = base.clone();
                let mut rr = Rng::new(s);
                mutate(&mut g, &mut rr, 0.0, 0.0, 0.0, 0.0, 0.0, scale);
                if g.size.to_bits() != base.size.to_bits() { n += 1; }
            }
            n
        };
        let full = count_changes(1.0);
        let tenth = count_changes(0.1);
        assert!(tenth < full, "scaling mutation down must reduce realized mutations ({} vs {})", tenth, full);
    }
}
