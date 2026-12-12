// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-voice filter block: scalar port of Surge XT `QuadFilterChain.cpp` (`ProcessFBQuad`)
//! (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team and Claes Johanson / Vember Audio).
//!
//! Upstream runs four voices in one SIMD lane set and keeps each voice's registers in
//! `SurgeVoice::FBP`, copying them in (`SetQFB`) and out (`GetQFB`) around the quad. Here every
//! voice owns its chain state directly, so those copies disappear; the arithmetic per sample is
//! the same, in the same order. Voices that are not playing are simply not processed, which is
//! what the upstream `active` lane mask achieves.
//!
//! The chain is generic over the filter-unit state `U` and waveshaper state `W` so it does not
//! depend on how the filter crate lays those out; the synth binds the kernels.
use symp_riptide_core::bb::clippers::softclip;
use symp_riptide_core::consts::{FilterConfig, BLOCK_SIZE_OS, BLOCK_SIZE_OS_INV};

/// A filter kernel (upstream `FilterUnitQFPtr`): advances its state by one sample.
pub type FilterFn<U> = fn(&mut U, f32) -> f32;
/// A waveshaper kernel (upstream `QuadWaveshaperPtr`): `(state, input, drive)`.
pub type ShaperFn<W> = fn(&mut W, f32, f32) -> f32;

/// The kernels a scene's voices share for one block (upstream `fbq_global`).
pub struct ChainKernels<U, W> {
    pub fu1: Option<FilterFn<U>>,
    pub fu2: Option<FilterFn<U>>,
    pub ws: Option<ShaperFn<W>>,
}

impl<U, W> Clone for ChainKernels<U, W> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<U, W> Copy for ChainKernels<U, W> {}

/// A ramped value: current value and per-sample delta (upstream `X` / `dX` pairs).
#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    pub v: f32,
    pub d: f32,
}

impl Ramp {
    /// Upstream: `X = prior; dX = (target - prior) * BLOCK_SIZE_OS_INV`.
    #[inline]
    pub fn set(&mut self, prior: f32, target: f32) {
        self.v = prior;
        self.d = (target - prior) * BLOCK_SIZE_OS_INV;
    }
    #[inline]
    fn step(&mut self) -> f32 {
        self.v += self.d;
        self.v
    }
}

/// One voice's chain state (upstream `QuadFilterChainState` lane plus `SurgeVoice::FBP`).
pub struct FilterChainState<U, W> {
    /// Filter units: 0/1 are filter 1/2 (left), 2/3 their right-hand copies in Wide mode.
    pub fu: [U; 4],
    /// Waveshaper left/right.
    pub ws: [W; 2],
    pub gain: Ramp,
    pub fb: Ramp,
    pub mix1: Ramp,
    pub mix2: Ramp,
    pub drive: Ramp,
    pub out_l: Ramp,
    pub out_r: Ramp,
    pub out2_l: Ramp,
    pub out2_r: Ramp,
    pub ws_lpf: f32,
    pub fbline_l: f32,
    pub fbline_r: f32,
}

impl<U, W> FilterChainState<U, W> {
    pub fn new(fu: [U; 4], ws: [W; 2]) -> Self {
        FilterChainState {
            fu,
            ws,
            gain: Ramp::default(),
            fb: Ramp::default(),
            mix1: Ramp::default(),
            mix2: Ramp::default(),
            drive: Ramp::default(),
            out_l: Ramp::default(),
            out_r: Ramp::default(),
            out2_l: Ramp::default(),
            out2_r: Ramp::default(),
            ws_lpf: 0.0,
            fbline_l: 0.0,
            fbline_r: 0.0,
        }
    }

    /// Reset the scalar registers (upstream `memset(&FBP, 0, ...)` on voice start; the unit
    /// and shaper states are reset by the caller).
    pub fn reset_scalars(&mut self) {
        self.gain = Ramp::default();
        self.fb = Ramp::default();
        self.mix1 = Ramp::default();
        self.mix2 = Ramp::default();
        self.drive = Ramp::default();
        self.out_l = Ramp::default();
        self.out_r = Ramp::default();
        self.out2_l = Ramp::default();
        self.out2_r = Ramp::default();
        self.ws_lpf = 0.0;
        self.fbline_l = 0.0;
        self.fbline_r = 0.0;
    }

    /// Run one oversampled block. `dl`/`dr` are the voice's pre-filter signal; the result is
    /// added into `out_l`/`out_r` (the scene bus).
    pub fn process(
        &mut self,
        config: FilterConfig,
        k: ChainKernels<U, W>,
        dl: &[f32; BLOCK_SIZE_OS],
        dr: &[f32; BLOCK_SIZE_OS],
        out_l: &mut [f32; BLOCK_SIZE_OS],
        out_r: &mut [f32; BLOCK_SIZE_OS],
    ) {
        let a = k.fu1.is_some();
        let b = k.fu2.is_some();
        let wsp = k.ws.is_some();
        // `hb_c` in upstream; the waveshaper sees a two-tap average of its input.
        let hb_c = 0.5f32;
        let [fu0, fu1, fu2, fu3] = &mut self.fu;
        let [ws0, ws1] = &mut self.ws;
        macro_rules! fu1 {
            ($s:expr, $x:expr) => {
                match k.fu1 {
                    Some(f) => f($s, $x),
                    None => $x,
                }
            };
        }
        macro_rules! fu2 {
            ($s:expr, $x:expr) => {
                match k.fu2 {
                    Some(f) => f($s, $x),
                    None => $x,
                }
            };
        }
        macro_rules! shape {
            ($s:expr, $x:expr, $d:expr) => {
                match k.ws {
                    Some(f) => f($s, $x, $d),
                    None => $x,
                }
            };
        }
        macro_rules! write_out {
            ($k:expr, $x:expr) => {{
                let ol = self.out_l.step();
                let or = self.out_r.step();
                out_l[$k] += $x * ol;
                out_r[$k] += $x * or;
            }};
        }
        macro_rules! write_out_dual {
            ($k:expr, $x:expr, $y:expr) => {{
                let ol = self.out_l.step();
                let or = self.out_r.step();
                let o2l = self.out2_l.step();
                let o2r = self.out2_r.step();
                out_l[$k] += $x * ol + $y * o2l;
                out_r[$k] += $x * or + $y * o2r;
            }};
        }

        match config {
            FilterConfig::Serial1 => {
                for kk in 0..BLOCK_SIZE_OS {
                    let input = dl[kk];
                    let mut x = input;
                    let mut y = dr[kk];
                    if a {
                        x = fu1!(fu0, x);
                    }
                    if wsp {
                        self.ws_lpf = hb_c * (self.ws_lpf + x);
                        let d = self.drive.step();
                        x = shape!(ws0, self.ws_lpf, d);
                    }
                    if a || wsp {
                        let m1 = self.mix1.step();
                        x = input * (1.0 - m1) + x * m1;
                    }
                    y = x + y;
                    if b {
                        y = fu2!(fu1, y);
                    }
                    let m2 = self.mix2.step();
                    x = x * (1.0 - m2) + y * m2;
                    let g = self.gain.step();
                    let out = x * g;
                    write_out!(kk, out);
                }
            }
            FilterConfig::Serial2 => {
                for kk in 0..BLOCK_SIZE_OS {
                    let fbv = self.fb.step();
                    let input = dl[kk] + softclip(fbv * self.fbline_l);
                    let mut x = input;
                    let mut y = dr[kk];
                    if a {
                        x = fu1!(fu0, x);
                    }
                    if wsp {
                        self.ws_lpf = hb_c * (self.ws_lpf + x);
                        let d = self.drive.step();
                        x = shape!(ws0, self.ws_lpf, d);
                    }
                    if a || wsp {
                        let m1 = self.mix1.step();
                        x = input * (1.0 - m1) + x * m1;
                    }
                    y = x + y;
                    if b {
                        y = fu2!(fu1, y);
                    }
                    let m2 = self.mix2.step();
                    x = x * (1.0 - m2) + y * m2;
                    let g = self.gain.step();
                    let out = x * g;
                    self.fbline_l = out;
                    write_out!(kk, out);
                }
            }
            FilterConfig::Serial3 => {
                for kk in 0..BLOCK_SIZE_OS {
                    let fbv = self.fb.step();
                    let input = dl[kk] + softclip(fbv * self.fbline_l);
                    let mut x = input;
                    let mut y = dr[kk];
                    if a {
                        x = fu1!(fu0, x);
                    }
                    if wsp {
                        self.ws_lpf = hb_c * (self.ws_lpf + x);
                        let d = self.drive.step();
                        x = shape!(ws0, self.ws_lpf, d);
                    }
                    if a || wsp {
                        let m1 = self.mix1.step();
                        x = input * (1.0 - m1) + x * m1;
                    }
                    let g = self.gain.step();
                    x *= g;
                    write_out!(kk, x);
                    y = x + y;
                    if b {
                        y = fu2!(fu1, y);
                    }
                    let m2 = self.mix2.step();
                    // Upstream computes this mix and discards it (filter 2 only feeds back).
                    let _ = x * (1.0 - m2) + y * m2;
                    self.fbline_l = y;
                }
            }
            FilterConfig::Dual1 => {
                for kk in 0..BLOCK_SIZE_OS {
                    let fbv = self.fb.step();
                    let fbs = softclip(fbv * self.fbline_l);
                    let mut x = dl[kk] + fbs;
                    let mut y = dr[kk] + fbs;
                    if a {
                        x = fu1!(fu0, x);
                    }
                    if b {
                        y = fu2!(fu1, y);
                    }
                    let m1 = self.mix1.step();
                    let m2 = self.mix2.step();
                    x = x * m1 + y * m2;
                    if wsp {
                        self.ws_lpf = hb_c * (self.ws_lpf + x);
                        let d = self.drive.step();
                        x = shape!(ws0, self.ws_lpf, d);
                    }
                    let g = self.gain.step();
                    let out = x * g;
                    self.fbline_l = out;
                    write_out!(kk, out);
                }
            }
            FilterConfig::Dual2 => {
                for kk in 0..BLOCK_SIZE_OS {
                    let fbv = self.fb.step();
                    let fbs = softclip(fbv * self.fbline_l);
                    let mut x = dl[kk] + fbs;
                    let mut y = dr[kk] + fbs;
                    if a {
                        x = fu1!(fu0, x);
                    }
                    if wsp {
                        self.ws_lpf = hb_c * (self.ws_lpf + x);
                        let d = self.drive.step();
                        x = shape!(ws0, self.ws_lpf, d);
                    }
                    if b {
                        y = fu2!(fu1, y);
                    }
                    let m1 = self.mix1.step();
                    let m2 = self.mix2.step();
                    x = x * m1 + y * m2;
                    let g = self.gain.step();
                    let out = x * g;
                    self.fbline_l = out;
                    write_out!(kk, out);
                }
            }
            FilterConfig::Ring => {
                for kk in 0..BLOCK_SIZE_OS {
                    let fbv = self.fb.step();
                    let fbs = softclip(fbv * self.fbline_l);
                    let mut x = dl[kk] + fbs;
                    let mut y = dr[kk] + fbs;
                    if a {
                        x = fu1!(fu0, x);
                    }
                    if b {
                        y = fu2!(fu1, y);
                    }
                    let m1 = self.mix1.step();
                    let m2 = self.mix2.step();
                    x = ((1.0 - m1) * y + x * m1) * ((1.0 - m2) * x + y * m2);
                    if wsp {
                        self.ws_lpf = hb_c * (self.ws_lpf + x);
                        let d = self.drive.step();
                        x = shape!(ws0, self.ws_lpf, d);
                    }
                    let g = self.gain.step();
                    let out = x * g;
                    self.fbline_l = out;
                    write_out!(kk, out);
                }
            }
            FilterConfig::Stereo => {
                for kk in 0..BLOCK_SIZE_OS {
                    let fbv = self.fb.step();
                    let fbs = softclip(fbv * self.fbline_l);
                    let mut x = dl[kk] + fbs;
                    let mut y = dr[kk] + fbs;
                    if a {
                        x = fu1!(fu0, x);
                    }
                    if b {
                        y = fu2!(fu1, y);
                    }
                    if wsp {
                        let d = self.drive.step();
                        x = shape!(ws0, x, d);
                        y = shape!(ws1, y, d);
                    }
                    let m1 = self.mix1.step();
                    let m2 = self.mix2.step();
                    x *= m1;
                    y *= m2;
                    let g = self.gain.step();
                    x *= g;
                    y *= g;
                    self.fbline_l = x + y;
                    write_out_dual!(kk, x, y);
                }
            }
            FilterConfig::Wide => {
                for kk in 0..BLOCK_SIZE_OS {
                    let fbv = self.fb.step();
                    let xin = dl[kk] + softclip(fbv * self.fbline_l);
                    let yin = dr[kk] + softclip(fbv * self.fbline_r);
                    let mut x = xin;
                    let mut y = yin;
                    if a {
                        x = fu1!(fu0, x);
                        y = fu1!(fu2, y);
                    }
                    if wsp {
                        let d = self.drive.step();
                        x = shape!(ws0, x, d);
                        y = shape!(ws1, y, d);
                    }
                    if a || wsp {
                        let m1 = self.mix1.step();
                        let t = 1.0 - m1;
                        x = xin * t + x * m1;
                        y = yin * t + y * m1;
                    }
                    if b {
                        let z = fu2!(fu1, x);
                        let w = fu2!(fu3, y);
                        let m2 = self.mix2.step();
                        let t = 1.0 - m2;
                        x = x * t + z * m2;
                        y = y * t + w * m2;
                    }
                    let g = self.gain.step();
                    x *= g;
                    y *= g;
                    self.fbline_l = x;
                    self.fbline_r = y;
                    write_out_dual!(kk, x, y);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(_: &mut (), x: f32) -> f32 {
        x
    }

    #[test]
    fn serial1_unity() {
        let mut c: FilterChainState<(), ()> = FilterChainState::new([(), (), (), ()], [(), ()]);
        c.gain.set(1.0, 1.0);
        c.mix1.set(1.0, 1.0);
        c.mix2.set(0.0, 0.0);
        c.out_l.set(1.0, 1.0);
        c.out_r.set(1.0, 1.0);
        let dl = [0.5f32; BLOCK_SIZE_OS];
        let dr = [0.0f32; BLOCK_SIZE_OS];
        let mut ol = [0.0f32; BLOCK_SIZE_OS];
        let mut or = [0.0f32; BLOCK_SIZE_OS];
        let k = ChainKernels::<(), ()> { fu1: Some(pass), fu2: None, ws: None };
        c.process(FilterConfig::Serial1, k, &dl, &dr, &mut ol, &mut or);
        assert!(ol.iter().all(|v| (v - 0.5).abs() < 1e-6));
        assert!(or.iter().all(|v| (v - 0.5).abs() < 1e-6));
    }
}
