//! Q16.16 fixed-point math + an integer trig LUT — the **determinism scaffold**
//! for modular morphology (v6 Stage C, Stage 0).
//!
//! Why this exists: part positions are polar (`angle`, `radius`) relative to a
//! body's `heading`, so laying a body out needs sin/cos. The canon flags raw
//! `f32::sin` in the hot path as a cross-platform danger zone (a transcendental's
//! last-ULP result can differ between CPUs/libms → the world diverges). So we
//! never call a transcendental per-tick: angles are **binary radians** (u16, a
//! full turn = 65536), and sin/cos are read from a **precomputed integer LUT**
//! in Q16.16. The LUT is built once from `f64::sin` and rounded to the nearest
//! 1/65536 — the rounding step is the cross-platform guarantee: platform libm
//! differences are < 1e-15, far below the 0.5/65536 ≈ 7.6e-6 rounding bucket, so
//! every platform rounds to the *same* integer. After build, all morphology math
//! is pure integer (`i32`/`i64`) → bit-identical everywhere.
//!
//! Anchor safety: nothing here runs unless a part exists. With `MAX_PARTS=0`
//! semantics (an empty part-set, the default genome) the LUT is never touched and
//! no world state is produced → the determinism hash is unchanged.

use std::sync::OnceLock;

/// Q16.16 fixed-point. The integer value is `real * 2^16`.
pub type Fx = i32;

/// Number of fractional bits in `Fx` (Q16.16).
pub const FX_FRAC: u32 = 16;
/// `1.0` in Q16.16.
pub const FX_ONE: Fx = 1 << FX_FRAC;

/// A full turn in binary-radians (the `u16` angle space wraps at this implicitly).
pub const BRAD_FULL: u32 = 1 << 16;
/// A quarter turn (90°) in binary-radians — `cos(a) = sin(a + QUARTER)`.
pub const BRAD_QUARTER: u16 = (BRAD_FULL / 4) as u16;

#[inline]
pub fn fx_from_int(n: i32) -> Fx {
    n << FX_FRAC
}

#[inline]
pub fn fx_from_f32(v: f32) -> Fx {
    // round-to-nearest; only used to author bodies / convert at boundaries, never per-tick hot path
    (v * (FX_ONE as f32)).round() as i32
}

#[inline]
pub fn fx_to_f32(v: Fx) -> f32 {
    (v as f32) / (FX_ONE as f32)
}

/// Fixed-point multiply via a 64-bit intermediate (no overflow for sane magnitudes),
/// truncating toward negative infinity by arithmetic shift — deterministic on every platform.
#[inline]
pub fn fx_mul(a: Fx, b: Fx) -> Fx {
    (((a as i64) * (b as i64)) >> FX_FRAC) as i32
}

/// Round a Q16.16 value to the nearest whole integer (round-half-up, ties toward +∞),
/// purely with integer ops → deterministic. Used to turn a fixed-point geometric offset
/// into an integer tile index for cone sampling.
#[inline]
pub fn fx_round(v: Fx) -> i32 {
    (v + (FX_ONE >> 1)) >> FX_FRAC
}

/// The sin table: 65536 entries, one per `u16` angle, in Q16.16. Built once.
fn sin_table() -> &'static [Fx; 65536] {
    static TABLE: OnceLock<Box<[Fx; 65536]>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let mut t = Box::new([0i32; 65536]);
            for (a, slot) in t.iter_mut().enumerate() {
                let theta = (a as f64) * (std::f64::consts::TAU / 65536.0);
                // round to nearest 1/65536 — the cross-platform-stable quantization
                *slot = (theta.sin() * (FX_ONE as f64)).round() as i32;
            }
            t
        })
        .as_ref()
}

/// sin(angle) in Q16.16, angle in binary-radians (`u16`, a full turn = 65536). Pure LUT read.
#[inline]
pub fn fx_sin(angle: u16) -> Fx {
    sin_table()[angle as usize]
}

/// cos(angle) in Q16.16 — sin shifted by a quarter turn (wraps in `u16`). Pure LUT read.
#[inline]
pub fn fx_cos(angle: u16) -> Fx {
    sin_table()[angle.wrapping_add(BRAD_QUARTER) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trig_landmarks_are_exact() {
        // sin(0)=0, cos(0)=1, sin(90°)=1, cos(90°)=0, sin(180°)=0, cos(270°)=0
        assert_eq!(fx_sin(0), 0);
        assert_eq!(fx_cos(0), FX_ONE);
        assert_eq!(fx_sin(BRAD_QUARTER), FX_ONE);
        assert_eq!(fx_cos(BRAD_QUARTER), 0);
        assert_eq!(fx_sin(BRAD_QUARTER.wrapping_mul(2)), 0);
        assert_eq!(fx_cos(BRAD_QUARTER.wrapping_mul(3)), 0);
    }

    #[test]
    fn pythagorean_identity_holds_within_quantization() {
        // sin^2 + cos^2 == 1 to within a few LSBs of Q16.16 for a spread of angles
        for &a in &[1u16, 137, 4096, 9001, 16384, 30000, 40000, 55555, 65535] {
            let s = fx_sin(a);
            let c = fx_cos(a);
            let sum = fx_mul(s, s) + fx_mul(c, c);
            let err = (sum - FX_ONE).abs();
            assert!(err <= 4, "angle {a}: sin^2+cos^2 = {sum} (err {err} LSB)");
        }
    }

    #[test]
    fn fx_mul_roundtrip() {
        // 2.0 * 3.5 == 7.0 in Q16.16, exactly
        let two = fx_from_int(2);
        let three_half = fx_from_f32(3.5);
        assert_eq!(fx_mul(two, three_half), fx_from_int(7));
    }
}
