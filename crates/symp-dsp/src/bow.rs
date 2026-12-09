//! Non-linear Friedlander / Smith-Woodhouse stick-slip bow exciter with:
//! - Finite bow-hair width compliance filter (eliminates single-point digital buzz)
//! - Hysteretic friction memory (smooth stick->slip transitions)
//! - Velocity- and acceleration-coupled band-passed rosin bite

#[allow(unused_imports)]
use crate::no_std_math::{F64Ext, FloatExt};

use crate::rng::DetRng;

#[derive(Debug, Clone, Copy)]
pub struct BowExciter {
    rosin_lp: f32,
    rosin_hp_x1: f32,
    rosin_hp_y1: f32,
    hair_compliance_lp: f32,
    friction_mem: f32,
    prev_bow_vel: f32,
    last_friction_force: f32,
    last_string_vel: f32,
}

impl BowExciter {
    pub const fn new() -> Self {
        Self {
            rosin_lp: 0.0,
            rosin_hp_x1: 0.0,
            rosin_hp_y1: 0.0,
            hair_compliance_lp: 0.0,
            friction_mem: 0.0,
            prev_bow_vel: 0.0,
            last_friction_force: 0.0,
            last_string_vel: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.rosin_lp = 0.0;
        self.rosin_hp_x1 = 0.0;
        self.rosin_hp_y1 = 0.0;
        self.hair_compliance_lp = 0.0;
        self.friction_mem = 0.0;
        self.prev_bow_vel = 0.0;
        self.last_friction_force = 0.0;
        self.last_string_vel = 0.0;
    }

    /// Compute outgoing velocity impulse `v_delta` and direct rosin scrape tap.
    #[inline]
    pub fn excite(
        &mut self,
        v_incoming: f32,
        bow_vel: f32,
        bow_pressure: f32,
        rosin_amount: f32,
        rng: &mut DetRng,
    ) -> (f32, f32) {
        // Band-passed rosin noise (~900 Hz - 4.8 kHz)
        let white = rng.next_bipolar();
        self.rosin_lp += 0.30 * (white - self.rosin_lp);
        let hp = self.rosin_lp - self.rosin_hp_x1 + 0.86 * self.rosin_hp_y1;
        self.rosin_hp_x1 = self.rosin_lp;
        self.rosin_hp_y1 = hp;

        // Bow acceleration adds transient horsehair bite on note attacks & bow reversals
        let bow_accel = (bow_vel - self.prev_bow_vel).abs();
        self.prev_bow_vel = bow_vel;

        let bow_speed = bow_vel.abs();
        let rosin_mod = hp * rosin_amount * (0.028 * (0.12 + bow_speed) + 1.8 * bow_accel);
        let effective_vel = bow_vel + rosin_mod;

        // Relative velocity between bow hair and incoming string wave
        let delta_v = effective_vel - v_incoming;

        let pressure_clamped = bow_pressure.clamp(0.0, 1.0);
        if bow_speed < 1e-4 && pressure_clamped < 1e-3 {
            self.hair_compliance_lp *= 0.95;
            self.friction_mem *= 0.95;
            self.last_friction_force = 0.0;
            self.last_string_vel = v_incoming;
            return (0.0, 0.0);
        }

        // Smooth Friedlander / Smith reflection curve with slight thermal hysteresis
        // Higher pressure widens capture zone; lower pressure gives airy flautando.
        let slope = 5.6 - 3.6 * pressure_clamped;
        let offset = 0.24 + 0.14 * (1.0 - pressure_clamped);
        let x = (slope * delta_v + offset).abs();
        let inv = 1.0 / (1.0 + x);
        let inv2 = inv * inv;
        let raw_refl = (inv2 * inv2).clamp(0.01, 0.94);

        // Thermal/hysteretic bow-hair memory smooths abrupt slip-stick snapping
        self.friction_mem += 0.42 * (raw_refl - self.friction_mem);
        let refl = self.friction_mem;

        let pressure_gate = (pressure_clamped * 2.0).min(1.0);
        let raw_delta = delta_v * refl * pressure_gate;

        // Finite bow-hair width compliance LP (~3.8 kHz @ 48 kHz):
        // Prevents single-sample sharp sawtooth corners that cause digital buzz.
        self.hair_compliance_lp += 0.46 * (raw_delta - self.hair_compliance_lp);
        let v_delta = self.hair_compliance_lp;

        self.last_friction_force = v_delta;
        self.last_string_vel = v_incoming + v_delta;

        // Realistic horsehair rosin texture radiated into the bridge/body
        let rosin_tap = hp * rosin_amount * (bow_speed * (0.010 + 0.022 * pressure_clamped) + 0.65 * bow_accel);
        (v_delta, rosin_tap)
    }

    #[inline]
    pub fn last_friction_force(&self) -> f32 {
        self.last_friction_force
    }

    #[inline]
    pub fn last_string_vel(&self) -> f32 {
        self.last_string_vel
    }
}
