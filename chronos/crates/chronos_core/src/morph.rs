//! Modular morphology — the body as a configuration of typed parts (v6 Stage C).
//!
//! **Stage 0 (this file): the determinism scaffold, BEFORE any biology.** A body
//! gains a `heading` (binary-radians) and a **fixed-capacity array of parts**, each
//! a `{ angle, radius, size, type }` mounted in polar coordinates relative to the
//! heading. Nothing here couples to the world yet — Stage 0's only job is to make
//! body *geometry* computable bit-identically across platforms (fixed-point + the
//! integer trig LUT in `fixed.rs`), with a round-trippable genome encoding and a
//! hand-authored-body reproducibility test. Physics (thrust/perception/surface/
//! armor) arrive in Stage 1+, each behind the `morphology` config knob.
//!
//! Anchor guarantee: the default part-set is **all-inactive** (`active_count()==0`,
//! the `MAX_PARTS=0` semantics). An empty body draws no RNG, produces no geometry,
//! and is excluded from the determinism hash → the world stays bit-identical to the
//! pre-morphology anchor. The capacity is fixed so `Genome` remains a fixed-size,
//! hashable struct (the canon's "direct part-array, NOT a graph" decision).

use crate::fixed::{fx_cos, fx_from_int, fx_mul, fx_round, fx_sin, fx_to_f32, Fx};

/// Hard ceiling on parts per body. The genome carries a `[Part; MAX_PARTS]` so it
/// stays fixed-size. Start small (the research bound: 6–8) — bloat is a failure mode.
pub const MAX_PARTS: usize = 8;

/// Locality bound on a sensor's reach (tiles) — a part can't sample beyond this, the same
/// no-global-sensing discipline as `receptor_max_radius`. The evolvable `range` is clamped here.
pub const MAX_SENSOR_RANGE: i32 = 8;

/// Rays per sensor cone (central + two flanks). Fixed (not aperture-scaled) so compute and
/// the determinism footprint stay bounded; aperture only spreads the flanks, never the count.
pub const SENSOR_RAYS: usize = 3;

/// Exponent on a sensor's `range` for its per-tick upkeep — **super-linear** so extent
/// self-limits (the same shape as `size` upkeep ∝ size^1.5), preventing runaway bloat. The
/// COST is authored here; the value of a given range is left to selection (placement-derived).
pub const EXTENT_COST_EXP: f32 = 1.5;

/// Physics-primitive part types (the bounded pool). Stage 0 treats the type as an
/// opaque tag with NO coupling — it only round-trips through serialization and the
/// type-histogram instrument. Stage 1+ binds each to a physical channel by GEOMETRY
/// (a thruster makes force along its mount axis; a sensor samples a cone from its
/// position) — never a coded per-type behavior rule (Substrate-Law guardrail #1).
pub const PT_STRUCTURE: u8 = 0; // inert mass/attachment (the only Stage-0 type)
pub const PT_SENSOR: u8 = 1; // Stage 1: an unlabeled field tap with a position+orientation
pub const PT_THRUSTER: u8 = 2; // Stage 2: a force vector along the mount axis
pub const PT_SURFACE: u8 = 3; // Stage 3: photosynthetic area
pub const PT_ARMOR: u8 = 4; // Stage 4: perimeter defense
pub const N_PART_TYPES: u8 = 5;

/// One body part, mounted in polar coordinates relative to the body's heading.
/// Placement fields are integer/fixed-point so geometry is cross-platform deterministic.
/// `Copy` so the genome can hold a plain `[Part; MAX_PARTS]`. The sensor fields
/// (`node`/`field`/`range`/`aperture`/`gain`) are meaningful when `ptype == PT_SENSOR`
/// (Stage 1); other types ignore them until their physics lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// Slot is occupied. Inactive slots read as empty (the decline path / `MAX_PARTS=0`).
    pub active: bool,
    /// Mount angle relative to `heading`, in binary-radians (u16, a full turn = 65536).
    /// For a sensor this is also its **look direction** (it points outward along its mount).
    pub angle: u16,
    /// Distance from body centre, Q16.16 (tiles). Reserved for mount-point physics (Stage 2+);
    /// a Stage-1 sensor cone originates at the body centre.
    pub radius: Fx,
    /// The part's own size/extent, Q16.16. Drives mass/area/upkeep once physics lands.
    pub size: Fx,
    /// Physics-primitive type tag (`PT_*`).
    pub ptype: u8,
    /// (Sensor) the brain input node this part drives — allocated at grow time, like a receptor.
    pub node: u16,
    /// (Sensor) which UNLABELED physical field it taps (0..N_FIELDS, mirrors `Receptor::field`).
    pub field: u8,
    /// (Sensor) **the evolvable, costed extent** — how far the cone reaches, Q16.16 tiles. Larger
    /// = sees farther but costs super-linearly more energy/tick. Selection sets it; we set the cost.
    pub range: Fx,
    /// (Sensor) cone half-angle (binary-radians): small = a directional "telescope", large = ~360
    /// awareness. With a finite extent budget this is the directional-vs-360 trade-off.
    pub aperture: u16,
    /// (Sensor) linear transform on the aggregated reading (mirrors `Receptor::gain`).
    pub gain: f32,
}

impl Part {
    /// The empty slot — what every part is at the anchor (an all-inactive body).
    pub const EMPTY: Part = Part {
        active: false,
        angle: 0,
        radius: 0,
        size: 0,
        ptype: PT_STRUCTURE,
        node: 0,
        field: 0,
        range: 0,
        aperture: 0,
        gain: 1.0,
    };

    /// The integer tile offsets (relative to the body centre) this sensor samples, given the
    /// body's `heading` — `SENSOR_RAYS` rays spread across the aperture, each marched out to
    /// `range` (clamped to `MAX_SENSOR_RANGE`) in unit steps. All polar math is fixed-point via
    /// the trig LUT → the sampled tile set is bit-identical on every platform. Emitted in a fixed
    /// order (ray, then step) so the world's float aggregation over them is deterministic too.
    pub fn sensor_offsets(&self, heading: u16) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        let reach = fx_round(self.range).clamp(0, MAX_SENSOR_RANGE);
        if reach <= 0 {
            return out;
        }
        let look = self.angle.wrapping_add(heading);
        // ray angles: look-aperture, look, look+aperture (SENSOR_RAYS=3)
        let rays = [look.wrapping_sub(self.aperture), look, look.wrapping_add(self.aperture)];
        for &ray in rays.iter().take(SENSOR_RAYS) {
            let (c, s) = (fx_cos(ray), fx_sin(ray));
            for step in 1..=reach {
                let sfx = fx_from_int(step);
                out.push((fx_round(fx_mul(sfx, c)), fx_round(fx_mul(sfx, s))));
            }
        }
        out
    }
}

/// A body's part-set: a fixed-capacity array + heading. Default = the root-only body
/// (no parts, heading 0) — bit-identical to the pre-morphology substrate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Morphology {
    /// Body facing, binary-radians. Parts are placed relative to this. Default 0.
    pub heading: u16,
    /// Fixed-capacity part array. Evaluated in slot order; ties broken by slot index.
    pub parts: [Part; MAX_PARTS],
}

impl Default for Morphology {
    fn default() -> Self {
        Morphology {
            heading: 0,
            parts: [Part::EMPTY; MAX_PARTS],
        }
    }
}

impl Morphology {
    /// Number of occupied slots — what per-part upkeep is charged on (decline-able).
    /// `0` is the anchor (root-only body).
    pub fn active_count(&self) -> usize {
        self.parts.iter().filter(|p| p.active).count()
    }

    /// Number of active SENSOR parts — what an organism "sees with" (instrument + cost base).
    pub fn active_sensors(&self) -> usize {
        self.parts.iter().filter(|p| p.active && p.ptype == PT_SENSOR).count()
    }

    /// Total per-tick sensor upkeep in extent-units: Σ range^EXTENT_COST_EXP over active sensors
    /// (super-linear → self-limiting). The world multiplies this by `morphology_cost` to charge
    /// energy. The COST curve is ours; the evolved `range` that pays it is selection's. Returns 0
    /// for a root-only body → the cost deduction is a no-op at the anchor.
    pub fn sensor_upkeep_units(&self) -> f32 {
        let mut u = 0.0f32;
        for p in &self.parts {
            if p.active && p.ptype == PT_SENSOR {
                let r = fx_to_f32(p.range).max(0.0);
                u += r.powf(EXTENT_COST_EXP);
            }
        }
        u
    }

    /// Type histogram over active parts (instrument: `type-entropy` / body-plan features).
    pub fn type_histogram(&self) -> [u32; N_PART_TYPES as usize] {
        let mut h = [0u32; N_PART_TYPES as usize];
        for p in &self.parts {
            if p.active && (p.ptype as usize) < h.len() {
                h[p.ptype as usize] += 1;
            }
        }
        h
    }

    /// Deterministic body layout: the world-space offset (Q16.16, relative to the body
    /// centre) of every ACTIVE part, in **fixed slot order** (ties by slot index — the
    /// non-associative-float discipline that bit us twice). Each offset is
    /// `radius · (cos, sin)` of `angle + heading`, all via the integer trig LUT → no
    /// transcendental ever touches world state. This is the one primitive Stage 1+
    /// physics builds on (force at an offset, a sensor cone from an offset).
    pub fn layout(&self) -> Vec<(Fx, Fx)> {
        let mut out = Vec::with_capacity(self.active_count());
        for p in &self.parts {
            if !p.active {
                continue;
            }
            let a = p.angle.wrapping_add(self.heading);
            let ox = fx_mul(p.radius, fx_cos(a));
            let oy = fx_mul(p.radius, fx_sin(a));
            out.push((ox, oy));
        }
        out
    }

    /// A stable 64-bit fingerprint of the laid-out body — the cross-platform
    /// reproducibility check for a hand-authored body (Stage-0 DONE-WHEN). Folds the
    /// fixed-point offsets + type tags in fixed order via FNV-1a.
    pub fn body_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut fold = |x: u64| {
            h ^= x;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        fold(self.heading as u64);
        for (slot, p) in self.parts.iter().enumerate() {
            if !p.active {
                continue;
            }
            let (ox, oy) = {
                let a = p.angle.wrapping_add(self.heading);
                (fx_mul(p.radius, fx_cos(a)), fx_mul(p.radius, fx_sin(a)))
            };
            fold(slot as u64);
            fold(ox as u32 as u64);
            fold(oy as u32 as u64);
            fold(p.size as u32 as u64);
            fold(p.ptype as u64);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixed::{fx_from_f32, fx_from_int, FX_ONE};

    #[test]
    fn anchor_body_is_empty() {
        let m = Morphology::default();
        assert_eq!(m.active_count(), 0);
        assert!(m.layout().is_empty());
        assert_eq!(m.type_histogram(), [0; N_PART_TYPES as usize]);
    }

    #[test]
    fn cardinal_parts_land_on_exact_axes() {
        // A hand-authored body: one part straight ahead (angle 0), one at +90°,
        // both at radius 2.0, heading 0. Layout must land on the exact axes because
        // sin/cos at 0° and 90° are exact in the LUT.
        let mut m = Morphology::default();
        m.parts[0] = Part { active: true, angle: 0, radius: fx_from_int(2), size: FX_ONE, ptype: PT_STRUCTURE, ..Part::EMPTY };
        m.parts[1] = Part { active: true, angle: crate::fixed::BRAD_QUARTER, radius: fx_from_int(2), size: FX_ONE, ptype: PT_SENSOR, ..Part::EMPTY };
        let l = m.layout();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], (fx_from_int(2), 0)); // ahead: +x, 0 y
        assert_eq!(l[1], (0, fx_from_int(2))); // +90°: 0 x, +y
    }

    #[test]
    fn heading_rotates_the_whole_body() {
        // The same forward part, but the body faces +90°: it must swing to +y.
        let mut m = Morphology::default();
        m.parts[0] = Part { active: true, angle: 0, radius: fx_from_int(3), size: FX_ONE, ptype: PT_STRUCTURE, ..Part::EMPTY };
        m.heading = crate::fixed::BRAD_QUARTER;
        assert_eq!(m.layout()[0], (0, fx_from_int(3)));
    }

    #[test]
    fn body_hash_is_a_stable_golden() {
        // Hand-authored 3-part body → a FROZEN fingerprint. If this number ever
        // changes without an intended geometry change, determinism has drifted.
        let mut m = Morphology::default();
        m.heading = 1000;
        m.parts[0] = Part { active: true, angle: 0,     radius: fx_from_f32(1.5), size: fx_from_f32(0.5), ptype: PT_STRUCTURE, ..Part::EMPTY };
        m.parts[2] = Part { active: true, angle: 21845, radius: fx_from_f32(2.0), size: fx_from_f32(1.0), ptype: PT_THRUSTER, ..Part::EMPTY };
        m.parts[5] = Part { active: true, angle: 43690, radius: fx_from_f32(2.5), size: fx_from_f32(0.8), ptype: PT_SENSOR, ..Part::EMPTY };
        // GOLDEN — recomputed from the fixed-point math; reproducible on any platform.
        assert_eq!(m.body_hash(), 0xb0f1_e195_3f9f_bc3a);
    }

    #[test]
    fn sensor_cone_offsets_are_deterministic_and_axis_aligned() {
        // A forward sensor (angle 0), aperture 0 (all 3 rays collapse to the look axis), range 2.
        // Looking +x: it samples tiles (1,0) and (2,0), once per ray → 6 offsets, all on +x.
        let mut s = Part { active: true, ptype: PT_SENSOR, ..Part::EMPTY };
        s.angle = 0;
        s.aperture = 0;
        s.range = fx_from_int(2);
        let offs = s.sensor_offsets(0);
        assert_eq!(offs.len(), SENSOR_RAYS * 2);
        assert!(offs.iter().all(|&(dx, dy)| dy == 0 && (dx == 1 || dx == 2)));
        // Rotate the body to face +90° → the same cone swings onto +y.
        let offs_y = s.sensor_offsets(crate::fixed::BRAD_QUARTER);
        assert!(offs_y.iter().all(|&(dx, dy)| dx == 0 && (dy == 1 || dy == 2)));
        // A zero-range sensor samples nothing (declined extent costs nothing, sees nothing).
        let mut blind = s;
        blind.range = 0;
        assert!(blind.sensor_offsets(0).is_empty());
    }

    #[test]
    fn extent_cost_is_superlinear_and_zero_when_empty() {
        // Root-only body: no upkeep. One sensor at range 4 costs 4^1.5 = 8 units; doubling range
        // to 8 costs 8^1.5 ≈ 22.6 — more than 2× (super-linear ⇒ self-limiting).
        let mut m = Morphology::default();
        assert_eq!(m.sensor_upkeep_units(), 0.0);
        m.parts[0] = Part { active: true, ptype: PT_SENSOR, range: fx_from_int(4), ..Part::EMPTY };
        let u4 = m.sensor_upkeep_units();
        m.parts[0].range = fx_from_int(8);
        let u8 = m.sensor_upkeep_units();
        assert!((u4 - 8.0).abs() < 0.01, "4^1.5 = 8, got {u4}");
        assert!(u8 > 2.0 * u4, "doubling range must MORE than double cost: {u8} vs 2*{u4}");
    }

    #[test]
    fn slot_order_is_fixed_skipping_gaps() {
        // Active parts in slots 0 and 5 lay out in that order; the gap is skipped.
        let mut m = Morphology::default();
        m.parts[5] = Part { active: true, angle: 0, radius: fx_from_int(1), size: FX_ONE, ptype: PT_STRUCTURE, ..Part::EMPTY };
        m.parts[0] = Part { active: true, angle: 0, radius: fx_from_int(7), size: FX_ONE, ptype: PT_STRUCTURE, ..Part::EMPTY };
        let l = m.layout();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].0, fx_from_int(7)); // slot 0 first
        assert_eq!(l[1].0, fx_from_int(1)); // slot 5 second
    }
}
