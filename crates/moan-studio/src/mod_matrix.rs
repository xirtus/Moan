//! Bitwig-style DAW-wide modulation system (`DawModMatrix`):
//! routes LFOs, track-peak Envelope Followers, smooth Random Walks, and Macro knobs
//! to any Track Volume, Track Pan, Insert FX parameter, or SYMP instrument parameter.
//!
//! `tick()` and `modulation_for()` perform zero heap allocations and use a deterministic
//! SplitMix64 PRNG so renders and tests are 100% reproducible.

#![allow(dead_code)]

use std::f32::consts::TAU;

/// Waveform shape for [`ModSourceKind::Lfo`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Triangle,
    Saw,
    Square,
}

/// Modulation source kinds supported by [`DawModMatrix`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ModSourceKind {
    /// Free-running bipolar LFO outputting in `[-1.0, 1.0]`.
    Lfo {
        rate_hz: f32,
        shape: LfoShape,
        phase: f32,
    },
    /// Unipolar audio-peak envelope follower outputting in `[0.0, 1.0]`.
    EnvelopeFollower {
        attack_ms: f32,
        release_ms: f32,
        env: f32,
    },
    /// Smooth deterministic bipolar random walk outputting in `[-1.0, 1.0]`.
    RandomWalk {
        rate_hz: f32,
        smooth: f32,
        val: f32,
        target: f32,
        rng: u64,
    },
    /// User-controlled macro knob in `[-1.0, 1.0]`.
    Macro { value: f32 },
}

/// DAW-wide modulation destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModTarget {
    TrackVolume(usize),
    TrackPan(usize),
    InsertParam {
        track: usize,
        slot: usize,
        param: usize,
    },
    SympParam {
        track: usize,
        param: usize,
    },
}

#[derive(Clone, Copy, Debug)]
struct ModSourceSlot {
    kind: ModSourceKind,
    /// Track index monitored by `EnvelopeFollower` sources (defaults to 0).
    track_idx: usize,
    /// Internal phase accumulator for `RandomWalk` retargeting.
    walk_phase: f32,
    /// Latest computed normalized output value (`[-1.0, 1.0]`).
    output: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ModRoute {
    source_idx: usize,
    target: ModTarget,
    depth: f32,
}

/// Bitwig-style DAW-wide modulation matrix.
#[derive(Clone, Debug, Default)]
pub struct DawModMatrix {
    sources: Vec<ModSourceSlot>,
    routes: Vec<ModRoute>,
}

impl DawModMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a modulation source and returns its `source_idx`.
    pub fn add_source(&mut self, kind: ModSourceKind) -> usize {
        let output = initial_output(&kind);
        let idx = self.sources.len();
        self.sources.push(ModSourceSlot {
            kind,
            track_idx: 0,
            walk_phase: 0.0,
            output,
        });
        idx
    }

    /// Binds an `EnvelopeFollower` source to monitor a specific `track_idx` in `track_peaks`.
    pub fn set_source_track(&mut self, source_idx: usize, track_idx: usize) {
        if let Some(slot) = self.sources.get_mut(source_idx) {
            slot.track_idx = track_idx;
        }
    }

    /// Updates a `Macro` source's value (clamped to `[-1.0, 1.0]`).
    pub fn set_macro_value(&mut self, source_idx: usize, value: f32) {
        let v = if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if let Some(slot) = self.sources.get_mut(source_idx) {
            if let ModSourceKind::Macro { value: ref mut mv } = slot.kind {
                *mv = v;
                slot.output = v;
            }
        }
    }

    /// Adds a modulation route from `source_idx` to `target` with bipolar `depth` (`[-1.0, 1.0]`).
    pub fn add_route(&mut self, source_idx: usize, target: ModTarget, depth: f32) -> usize {
        let d = if depth.is_finite() {
            depth.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let idx = self.routes.len();
        self.routes.push(ModRoute {
            source_idx,
            target,
            depth: d,
        });
        idx
    }

    /// Returns the latest output value of `source_idx`, or `0.0` if out of range.
    #[inline]
    pub fn source_value(&self, source_idx: usize) -> f32 {
        self.sources.get(source_idx).map_or(0.0, |s| s.output)
    }

    /// Number of active routes targeting any parameter on `track_idx`.
    #[inline]
    pub fn route_count_for_track(&self, track_idx: usize) -> usize {
        self.routes
            .iter()
            .filter(|r| match r.target {
                ModTarget::TrackVolume(t)
                | ModTarget::TrackPan(t)
                | ModTarget::InsertParam { track: t, .. }
                | ModTarget::SympParam { track: t, .. } => t == track_idx,
            })
            .count()
    }

    /// Advances all modulation sources by `dt_sec` using the current `track_peaks`.
    /// Strictly zero heap allocations.
    pub fn tick(&mut self, dt_sec: f32, track_peaks: &[f32]) {
        let dt = if dt_sec.is_finite() && dt_sec > 0.0 {
            dt_sec.min(0.25)
        } else {
            return;
        };

        for slot in &mut self.sources {
            match &mut slot.kind {
                ModSourceKind::Lfo {
                    rate_hz,
                    shape,
                    phase,
                } => {
                    let rate = if rate_hz.is_finite() {
                        rate_hz.clamp(0.0, 100.0)
                    } else {
                        0.0
                    };
                    *phase = (*phase + rate * dt).rem_euclid(1.0);
                    slot.output = eval_lfo(*shape, *phase);
                }
                ModSourceKind::EnvelopeFollower {
                    attack_ms,
                    release_ms,
                    env,
                } => {
                    let raw_peak = track_peaks.get(slot.track_idx).copied().unwrap_or(0.0);
                    let peak = if raw_peak.is_finite() {
                        raw_peak.abs().clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let tau_ms = if peak > *env {
                        attack_ms.max(0.5)
                    } else {
                        release_ms.max(1.0)
                    };
                    let alpha = 1.0 - (-dt / (tau_ms * 0.001)).exp();
                    *env = (*env + (peak - *env) * alpha).clamp(0.0, 1.0);
                    slot.output = *env;
                }
                ModSourceKind::RandomWalk {
                    rate_hz,
                    smooth,
                    val,
                    target,
                    rng,
                } => {
                    let rate = if rate_hz.is_finite() {
                        rate_hz.clamp(0.0, 50.0)
                    } else {
                        0.0
                    };
                    slot.walk_phase += rate * dt;
                    if slot.walk_phase >= 1.0 {
                        slot.walk_phase -= slot.walk_phase.floor();
                        *target = next_bipolar(rng);
                    }
                    let sm = if smooth.is_finite() {
                        smooth.clamp(0.0, 0.999)
                    } else {
                        0.5
                    };
                    // Higher `smooth` -> slower slew toward target; 0.0 -> instant step.
                    let tau = 0.005 + sm * 0.5;
                    let alpha = if sm <= 1e-4 {
                        1.0
                    } else {
                        1.0 - (-dt / tau).exp()
                    };
                    *val = (*val + (*target - *val) * alpha).clamp(-1.0, 1.0);
                    slot.output = *val;
                }
                ModSourceKind::Macro { value } => {
                    let v = if value.is_finite() {
                        value.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                    *value = v;
                    slot.output = v;
                }
            }
        }
    }

    /// Computes the summed, clamped (`[-1.0, 1.0]`) modulation offset for `target`.
    /// Strictly zero heap allocations.
    #[inline]
    pub fn modulation_for(&self, target: ModTarget) -> f32 {
        let mut sum = 0.0f32;
        for route in &self.routes {
            if route.target == target {
                if let Some(src) = self.sources.get(route.source_idx) {
                    sum += src.output * route.depth;
                }
            }
        }
        if sum.is_finite() {
            sum.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}

fn initial_output(kind: &ModSourceKind) -> f32 {
    match *kind {
        ModSourceKind::Lfo { shape, phase, .. } => eval_lfo(shape, phase.rem_euclid(1.0)),
        ModSourceKind::EnvelopeFollower { env, .. } => {
            if env.is_finite() {
                env.clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
        ModSourceKind::RandomWalk { val, .. } => {
            if val.is_finite() {
                val.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }
        ModSourceKind::Macro { value } => {
            if value.is_finite() {
                value.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }
    }
}

#[inline]
fn eval_lfo(shape: LfoShape, phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    match shape {
        LfoShape::Sine => (p * TAU).sin(),
        LfoShape::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoShape::Saw => 2.0 * p - 1.0,
        LfoShape::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    }
}

#[inline]
fn next_bipolar(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let unit = (z >> 40) as f32 / ((1u32 << 24) as f32);
    (unit * 2.0 - 1.0).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lfo_bipolar_modulation_all_shapes() {
        for shape in [
            LfoShape::Sine,
            LfoShape::Triangle,
            LfoShape::Saw,
            LfoShape::Square,
        ] {
            let mut m = DawModMatrix::new();
            let s = m.add_source(ModSourceKind::Lfo {
                rate_hz: 2.0,
                shape,
                phase: 0.0,
            });
            m.add_route(s, ModTarget::TrackPan(0), 0.5);

            let mut min_v = f32::INFINITY;
            let mut max_v = f32::NEG_INFINITY;
            for _ in 0..100 {
                m.tick(0.01, &[]);
                let v = m.modulation_for(ModTarget::TrackPan(0));
                assert!(v.is_finite() && (-0.501..=0.501).contains(&v));
                min_v = min_v.min(v);
                max_v = max_v.max(v);
            }
            assert!(
                min_v < -0.4 && max_v > 0.4,
                "LFO {shape:?} should swing bipolarly: min={min_v:.3}, max={max_v:.3}"
            );
        }
    }

    #[test]
    fn envelope_follower_tracks_track_peaks_with_attack_and_release() {
        let mut m = DawModMatrix::new();
        let env = m.add_source(ModSourceKind::EnvelopeFollower {
            attack_ms: 5.0,
            release_ms: 80.0,
            env: 0.0,
        });
        m.set_source_track(env, 1);
        m.add_route(env, ModTarget::TrackVolume(2), -0.8);

        // Loud burst on track 1 -> follower rises quickly and ducks track 2.
        for _ in 0..20 {
            m.tick(0.005, &[0.0, 0.9]);
        }
        let peak_env = m.source_value(env);
        assert!(
            peak_env > 0.85,
            "envelope follower should track 0.9 peak, got {peak_env:.3}"
        );
        let duck = m.modulation_for(ModTarget::TrackVolume(2));
        assert!(duck < -0.68, "expected ducking < -0.68, got {duck:.3}");

        // Silence -> follower decays smoothly.
        for _ in 0..40 {
            m.tick(0.01, &[0.0, 0.0]);
        }
        assert!(
            m.source_value(env) < 0.05,
            "envelope follower should release toward 0, got {:.3}",
            m.source_value(env)
        );
    }

    #[test]
    fn multi_source_route_summing_and_deterministic_random_walk() {
        let mut m1 = DawModMatrix::new();
        let mut m2 = DawModMatrix::new();

        for m in [&mut m1, &mut m2] {
            let mac = m.add_source(ModSourceKind::Macro { value: 0.6 });
            let rw = m.add_source(ModSourceKind::RandomWalk {
                rate_hz: 4.0,
                smooth: 0.4,
                val: 0.0,
                target: 0.0,
                rng: 0xCAFE_BABE_1234_5678,
            });
            let lfo = m.add_source(ModSourceKind::Lfo {
                rate_hz: 1.0,
                shape: LfoShape::Sine,
                phase: 0.25, // starts at +1.0
            });
            m.add_route(mac, ModTarget::SympParam { track: 0, param: 3 }, 0.5);
            m.add_route(lfo, ModTarget::SympParam { track: 0, param: 3 }, 0.25);
            m.add_route(rw, ModTarget::TrackPan(0), 0.75);
            m.add_route(
                mac,
                ModTarget::InsertParam {
                    track: 1,
                    slot: 0,
                    param: 2,
                },
                0.5,
            );
        }

        // Before ticking: Macro(0.6)*0.5 + Sine(0.25 -> 1.0)*0.25 = 0.55.
        let symp_target = ModTarget::SympParam { track: 0, param: 3 };
        assert!((m1.modulation_for(symp_target) - 0.55).abs() < 1e-5);
        assert!(
            (m1.modulation_for(ModTarget::InsertParam {
                track: 1,
                slot: 0,
                param: 2,
            }) - 0.30)
                .abs()
                < 1e-5
        );

        // Deterministic RandomWalk trajectory across 120 ticks.
        for _ in 0..120 {
            m1.tick(0.01, &[0.5]);
            m2.tick(0.01, &[0.5]);
            assert_eq!(
                m1.modulation_for(ModTarget::TrackPan(0)),
                m2.modulation_for(ModTarget::TrackPan(0))
            );
        }
        m1.set_macro_value(0, -0.5);
        assert!((m1.source_value(0) - (-0.5)).abs() < 1e-6);
    }

    #[test]
    fn empty_out_of_range_and_nan_inputs_never_panic() {
        let mut m = DawModMatrix::new();
        // Route referencing non-existent source.
        m.add_route(99, ModTarget::TrackPan(42), 1.0);
        m.tick(f32::NAN, &[]);
        m.tick(-1.0, &[f32::NAN, f32::INFINITY]);
        assert_eq!(m.modulation_for(ModTarget::TrackPan(42)), 0.0);
        assert_eq!(m.modulation_for(ModTarget::TrackVolume(999)), 0.0);
        assert_eq!(m.source_value(99), 0.0);
    }
}
