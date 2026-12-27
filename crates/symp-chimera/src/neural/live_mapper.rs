//! Zero-allocation `LiveVoiceMapperV15` (~100 KiB FP16) and expressive `LiveMidiVoiceV15`.
//!
//! Maps live MIDI + Singer + Vowel + Expression controls (`ctrl_dim = 8`) directly to the exact
//! 55-dimensional frame feature vector consumed by [`CausalWavehaxV15`]:
//! - `ctrl = [log_f0_norm, vuv, effort, breathiness, tension, vowel_x, vowel_y, note_age_norm]`
//! - `out_53 = [log_mel_48, band_aper_4, gci_mod_1]`
//! - `out_55 = [log_mel_48, log_f0_norm, vuv, band_aper_4, gci_mod_1]`

use crate::neural::fft1024::HOP;
use crate::neural::mvx1::{Mvx1Error, Mvx1File, Mvx1Writer};
use crate::neural::wavehax::{
    CausalWavehaxV15, gelu_tanh_f32, layer_norm_inplace, matvec_add_bias,
};
use core::f64::consts::TAU;
use std::path::Path;

const LN_EPS: f32 = 1e-5;

/// Clean-room generic singer archetypes (`0..8`) matching `MEGAWAVE_PLAN.md` §1.
pub const SINGER_ARCHETYPES: [&str; 8] = [
    "soprano_bright",
    "opera_diva",
    "tenor_rock",
    "baritone_warm",
    "alto_soul",
    "soprano_light",
    "bass_deep",
    "tenor_clear",
];

#[derive(Debug, Clone)]
pub struct LiveMapperConfig {
    pub num_singers: usize,
    pub ctrl_dim: usize,
    pub embed_dim: usize,
    pub hidden: usize,
    pub out_dim: usize,
}

/// Zero-allocation live control-to-acoustic feature mapper (`~100 KiB` FP16).
#[derive(Clone)]
pub struct LiveVoiceMapperV15 {
    cfg: LiveMapperConfig,

    singer_embed: Vec<f32>,
    fc1_w: Vec<f32>,
    fc1_b: Vec<f32>,
    ln1_w: Vec<f32>,
    ln1_b: Vec<f32>,
    fc2_w: Vec<f32>,
    fc2_b: Vec<f32>,
    ln2_w: Vec<f32>,
    ln2_b: Vec<f32>,
    fc3_w: Vec<f32>,
    fc3_b: Vec<f32>,

    // Pre-allocated RT scratch buffers (0 heap allocations in `predict_frame`!)
    in_buf: Vec<f32>,
    h1_buf: Vec<f32>,
    h2_buf: Vec<f32>,
    out_53: Vec<f32>,
}

impl LiveVoiceMapperV15 {
    pub fn from_mvx1(file: &Mvx1File) -> Result<Self, Mvx1Error> {
        let hdr = file.header();
        if hdr.kind != "live_mapper_v15" {
            return Err(Mvx1Error::InvalidModelKind {
                expected: "live_mapper_v15".to_string(),
                actual: hdr.kind.clone(),
            });
        }

        let num_singers = file.header_usize("num_singers", 8)?;
        let ctrl_dim = file.header_usize("ctrl_dim", 8)?;
        let embed_dim = file.header_usize("embed_dim", 16)?;
        let hidden = file.header_usize("hidden", 160)?;
        let out_dim = file.header_usize("out_dim", 53)?;

        if num_singers == 0 || ctrl_dim != 8 || embed_dim == 0 || hidden == 0 || out_dim != 53 {
            return Err(Mvx1Error::InvalidConfig(format!(
                "unexpected live_mapper_v15 dims: singers={num_singers}, ctrl={ctrl_dim}, embed={embed_dim}, hidden={hidden}, out={out_dim}"
            )));
        }

        let in_total = ctrl_dim + embed_dim;
        let singer_embed = file.tensor_f32_with_shape("singer_embed", &[num_singers, embed_dim])?;
        let fc1_w = file.tensor_f32_with_shape("fc1.weight", &[hidden, in_total])?;
        let fc1_b = file.tensor_f32_with_shape("fc1.bias", &[hidden])?;
        let ln1_w = file.tensor_f32_with_shape("ln1.weight", &[hidden])?;
        let ln1_b = file.tensor_f32_with_shape("ln1.bias", &[hidden])?;
        let fc2_w = file.tensor_f32_with_shape("fc2.weight", &[hidden, hidden])?;
        let fc2_b = file.tensor_f32_with_shape("fc2.bias", &[hidden])?;
        let ln2_w = file.tensor_f32_with_shape("ln2.weight", &[hidden])?;
        let ln2_b = file.tensor_f32_with_shape("ln2.bias", &[hidden])?;
        let fc3_w = file.tensor_f32_with_shape("fc3.weight", &[out_dim, hidden])?;
        let fc3_b = file.tensor_f32_with_shape("fc3.bias", &[out_dim])?;

        Ok(Self {
            cfg: LiveMapperConfig { num_singers, ctrl_dim, embed_dim, hidden, out_dim },
            singer_embed,
            fc1_w,
            fc1_b,
            ln1_w,
            ln1_b,
            fc2_w,
            fc2_b,
            ln2_w,
            ln2_b,
            fc3_w,
            fc3_b,
            in_buf: vec![0.0f32; in_total],
            h1_buf: vec![0.0f32; hidden],
            h2_buf: vec![0.0f32; hidden],
            out_53: vec![0.0f32; out_dim],
        })
    }

    pub fn from_mvx1_bytes(bytes: &[u8]) -> Result<Self, Mvx1Error> {
        let file = Mvx1File::from_bytes(bytes)?;
        Self::from_mvx1(&file)
    }

    pub fn from_mvx1_path(path: impl AsRef<Path>) -> Result<Self, Mvx1Error> {
        let file = Mvx1File::from_path(path)?;
        Self::from_mvx1(&file)
    }

    pub fn config(&self) -> &LiveMapperConfig {
        &self.cfg
    }

    /// Predict raw 53-dim acoustic features `[log_mel_48, band_aper_4, gci_mod_1]` from
    /// `(singer_id, ctrl[8])` using exact `[ctrl, embed]` concatenation. Zero heap allocations.
    pub fn predict_out53(&mut self, singer_id: usize, ctrl: &[f32; 8], out_53: &mut [f32; 53]) {
        let sid = singer_id.min(self.cfg.num_singers - 1);
        let embed_dim = self.cfg.embed_dim;

        for i in 0..8 {
            let v = ctrl[i];
            self.in_buf[i] = if v.is_finite() { v } else { 0.0 };
        }
        let emb_off = sid * embed_dim;
        self.in_buf[8..8 + embed_dim]
            .copy_from_slice(&self.singer_embed[emb_off..emb_off + embed_dim]);

        matvec_add_bias(&self.fc1_w, &self.fc1_b, &self.in_buf, &mut self.h1_buf);
        layer_norm_inplace(&mut self.h1_buf, &self.ln1_w, &self.ln1_b, LN_EPS);
        for v in self.h1_buf.iter_mut() {
            *v = gelu_tanh_f32(*v);
        }

        matvec_add_bias(&self.fc2_w, &self.fc2_b, &self.h1_buf, &mut self.h2_buf);
        layer_norm_inplace(&mut self.h2_buf, &self.ln2_w, &self.ln2_b, LN_EPS);
        for v in self.h2_buf.iter_mut() {
            *v = gelu_tanh_f32(*v);
        }

        matvec_add_bias(&self.fc3_w, &self.fc3_b, &self.h2_buf, &mut self.out_53);
        out_53.copy_from_slice(&self.out_53[0..53]);
    }

    /// Predict one 55-dim `CausalWavehaxV15` feature frame from `(singer_id, ctrl[8])`.
    ///
    /// Concatenates predicted `[log_mel_48, band_aper_4, gci_mod_1]` with live
    /// `[log_f0_norm, vuv]` (`ctrl[0]`, `ctrl[1]`) into `out_55` with **zero heap allocations**.
    pub fn predict_frame(&mut self, singer_id: usize, ctrl: &[f32; 8], out_55: &mut [f32; 55]) {
        let mut raw_53 = [0.0f32; 53];
        self.predict_out53(singer_id, ctrl, &mut raw_53);

        // Assemble exact 55-dim vector: [log_mel_48, log_f0_norm, vuv, band_aper_4, gci_mod_1].
        out_55[0..48].copy_from_slice(&raw_53[0..48]);
        out_55[48] = self.in_buf[0];
        out_55[49] = self.in_buf[1].clamp(0.0, 1.0);
        out_55[50..54].copy_from_slice(&raw_53[48..52]);
        out_55[54] = raw_53[52];
    }

    /// Generate a deterministic synthetic `live_mapper_v15` `MVX1` binary blob for tests & benches.
    pub fn synthetic_v15_mvx1(seed: u32) -> Result<Vec<u8>, Mvx1Error> {
        let num_singers = 8usize;
        let ctrl_dim = 8usize;
        let embed_dim = 16usize;
        let hidden = 160usize;
        let out_dim = 53usize;
        let in_total = ctrl_dim + embed_dim;

        let mut s = (seed as u64) ^ 0xdead_beef_cafe_1515;
        let mut next_f32 = |scale: f32| -> f32 {
            s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            let u = (((z ^ (z >> 31)) >> 40) as f32) * (1.0 / 16_777_216.0);
            (u * 2.0 - 1.0) * scale
        };
        let mut fill = |n: usize, scale: f32| -> Vec<f32> { (0..n).map(|_| next_f32(scale)).collect() };

        let mut w = Mvx1Writer::new("live_mapper_v15");
        w.set_meta_usize("num_singers", num_singers);
        w.set_meta_usize("ctrl_dim", ctrl_dim);
        w.set_meta_usize("embed_dim", embed_dim);
        w.set_meta_usize("hidden", hidden);
        w.set_meta_usize("out_dim", out_dim);

        w.add_f16("singer_embed", &[num_singers, embed_dim], &fill(num_singers * embed_dim, 0.5))?;
        w.add_f16("fc1.weight", &[hidden, in_total], &fill(hidden * in_total, 0.15))?;
        w.add_f16("fc1.bias", &[hidden], &vec![0.0; hidden])?;
        w.add_f16("ln1.weight", &[hidden], &vec![1.0; hidden])?;
        w.add_f16("ln1.bias", &[hidden], &vec![0.0; hidden])?;
        w.add_f16("fc2.weight", &[hidden, hidden], &fill(hidden * hidden, 0.08))?;
        w.add_f16("fc2.bias", &[hidden], &vec![0.0; hidden])?;
        w.add_f16("ln2.weight", &[hidden], &vec![1.0; hidden])?;
        w.add_f16("ln2.bias", &[hidden], &vec![0.0; hidden])?;
        w.add_f16("fc3.weight", &[out_dim, hidden], &fill(out_dim * hidden, 0.08))?;
        let mut fc3_b = vec![-2.5f32; out_dim];
        fc3_b[48] = 0.15;
        fc3_b[49] = 0.25;
        fc3_b[50] = 0.45;
        fc3_b[51] = 0.65;
        fc3_b[52] = 0.70;
        w.add_f16("fc3.bias", &[out_dim], &fc3_b)?;

        w.finish()
    }
}

/// Complete real-time MIDI-playable vocal voice combining [`LiveVoiceMapperV15`] +
/// [`CausalWavehaxV15`] with smooth portamento, onset-delayed vibrato, clickless envelope, and
/// arbitrary block-size rendering (`0` RT heap allocations!).
#[derive(Clone)]
pub struct LiveMidiVoiceV15 {
    mapper: LiveVoiceMapperV15,
    vocoder: CausalWavehaxV15,

    singer_id: usize,
    active_midi: Option<u8>,
    gate: bool,
    target_f0_hz: f64,
    smooth_f0_hz: f64,
    velocity: f32,

    target_effort: f32,
    smooth_effort: f32,
    target_breath: f32,
    smooth_breath: f32,
    target_tension: f32,
    smooth_tension: f32,
    target_vx: f32,
    smooth_vx: f32,
    target_vy: f32,
    smooth_vy: f32,

    vib_depth_cents: f32,
    vib_rate_hz: f32,
    pitch_bend_semitones: f32,

    note_age_sec: f32,
    vib_phase: f64,
    env_gain: f32,
    prev_env_gain: f32,

    feat_55: [f32; 55],
    frame_buf: [f32; HOP],
    frame_pos: usize,
}

impl LiveMidiVoiceV15 {
    pub fn new(mapper: LiveVoiceMapperV15, vocoder: CausalWavehaxV15) -> Self {
        Self {
            mapper,
            vocoder,
            singer_id: 0,
            active_midi: None,
            gate: false,
            target_f0_hz: 261.6256,
            smooth_f0_hz: 261.6256,
            velocity: 0.8,
            target_effort: 0.80,
            smooth_effort: 0.80,
            target_breath: 0.12,
            smooth_breath: 0.12,
            target_tension: 0.10,
            smooth_tension: 0.10,
            target_vx: 0.05,
            smooth_vx: 0.05,
            target_vy: 0.65,
            smooth_vy: 0.65,
            vib_depth_cents: 26.0,
            vib_rate_hz: 5.5,
            pitch_bend_semitones: 0.0,
            note_age_sec: 0.0,
            vib_phase: 0.0,
            env_gain: 0.0,
            prev_env_gain: 0.0,
            feat_55: [0.0; 55],
            frame_buf: [0.0; HOP],
            frame_pos: HOP,
        }
    }

    #[inline]
    pub fn set_singer(&mut self, id: usize) {
        self.singer_id = id.min(self.mapper.config().num_singers.saturating_sub(1));
    }

    /// Set normalized vowel coordinates in calibrated mapper space `[-1.5, 1.5]`
    /// (canonical vowels: `/a/ = (0.0, 0.80)`, `/e/ = (0.55, 0.30)`, `/i/ = (0.85, -0.10)`,
    /// `/o/ = (-0.55, 0.20)`, `/u/ = (-0.80, -0.25)`).
    #[inline]
    pub fn set_vowel(&mut self, vx: f32, vy: f32) {
        if vx.is_finite() {
            self.target_vx = vx.clamp(-1.5, 1.5);
        }
        if vy.is_finite() {
            self.target_vy = vy.clamp(-1.5, 1.5);
        }
    }

    /// Set live expression controls: `effort in [0, 1.2]`, `breath in [0, 1]`,
    /// `tension in [-1.5, 1.5]` (spectral tilt calibration).
    #[inline]
    pub fn set_expression(&mut self, effort: f32, breath: f32, tension: f32) {
        if effort.is_finite() {
            self.target_effort = effort.clamp(0.0, 1.2);
        }
        if breath.is_finite() {
            self.target_breath = breath.clamp(0.0, 1.0);
        }
        if tension.is_finite() {
            self.target_tension = tension.clamp(-1.5, 1.5);
        }
    }

    #[inline]
    pub fn set_vibrato(&mut self, depth_cents: f32, rate_hz: f32) {
        if depth_cents.is_finite() {
            self.vib_depth_cents = depth_cents.clamp(0.0, 120.0);
        }
        if rate_hz.is_finite() {
            self.vib_rate_hz = rate_hz.clamp(1.0, 12.0);
        }
    }

    #[inline]
    pub fn set_pitch_bend_semitones(&mut self, semitones: f32) {
        if semitones.is_finite() {
            self.pitch_bend_semitones = semitones.clamp(-24.0, 24.0);
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.gate || self.env_gain > 1e-4 || self.prev_env_gain > 1e-4
    }

    #[inline]
    pub fn is_gated(&self) -> bool {
        self.gate
    }

    #[inline]
    pub fn active_midi(&self) -> Option<u8> {
        self.active_midi
    }

    #[inline]
    pub fn env_gain(&self) -> f32 {
        self.env_gain
    }

    #[inline]
    pub fn note_on(&mut self, midi: u8, vel: f32) {
        let hz = 440.0 * libm::pow(2.0, (midi as f64 - 69.0) / 12.0);
        if !self.gate {
            // Fresh phrase: snap pitch & controls immediately so onset starts cleanly in tune.
            if self.env_gain <= 1e-4 {
                self.vocoder.reset();
                self.smooth_effort = self.target_effort * vel.clamp(0.05, 1.0);
                self.smooth_breath = self.target_breath;
                self.smooth_tension = self.target_tension;
                self.smooth_vx = self.target_vx;
                self.smooth_vy = self.target_vy;
            }
            self.smooth_f0_hz = hz;
            self.note_age_sec = 0.0;
            self.vib_phase = 0.0;
        } else {
            // Legato transition: keep smooth portamento & reset vibrato onset gently.
            self.note_age_sec = self.note_age_sec.min(0.12);
        }
        self.active_midi = Some(midi);
        self.target_f0_hz = hz;
        self.velocity = vel.clamp(0.05, 1.0);
        self.gate = true;
    }

    #[inline]
    pub fn note_off(&mut self, midi: u8) {
        if self.active_midi == Some(midi) {
            self.gate = false;
            self.active_midi = None;
        }
    }

    #[inline]
    pub fn force_release(&mut self) {
        self.gate = false;
        self.active_midi = None;
    }

    pub fn reset(&mut self) {
        self.vocoder.reset();
        self.gate = false;
        self.active_midi = None;
        self.note_age_sec = 0.0;
        self.vib_phase = 0.0;
        self.env_gain = 0.0;
        self.prev_env_gain = 0.0;
        self.pitch_bend_semitones = 0.0;
        self.frame_buf.fill(0.0);
        self.frame_pos = HOP;
    }

    #[inline]
    fn render_next_frame(&mut self) {
        const FRAME_DT: f32 = (HOP as f32) / 48_000.0; // 0.005 s

        // Idle fast-path: skip neural inference when fully silent (zero idle CPU & zero noise floor).
        if !self.gate && self.env_gain <= 1e-4 && self.prev_env_gain <= 1e-4 {
            self.env_gain = 0.0;
            self.prev_env_gain = 0.0;
            self.frame_buf.fill(0.0);
            self.frame_pos = 0;
            return;
        }

        // Smooth pitch portamento (tau ~ 24 ms) & control parameters (tau ~ 22 ms).
        let a_pitch = 1.0 - libm::exp(-(FRAME_DT as f64) / 0.024);
        let a_ctrl = 1.0 - libm::expf(-FRAME_DT / 0.022);

        self.smooth_f0_hz += (self.target_f0_hz - self.smooth_f0_hz) * a_pitch;
        self.smooth_effort += (self.target_effort * self.velocity - self.smooth_effort) * a_ctrl;
        self.smooth_breath += (self.target_breath - self.smooth_breath) * a_ctrl;
        self.smooth_tension += (self.target_tension - self.smooth_tension) * a_ctrl;
        self.smooth_vx += (self.target_vx - self.smooth_vx) * a_ctrl;
        self.smooth_vy += (self.target_vy - self.smooth_vy) * a_ctrl;

        // Natural delayed singing vibrato (ramps in smoothly after 0.14 s).
        if self.gate {
            self.note_age_sec += FRAME_DT;
        }
        self.vib_phase += TAU * (self.vib_rate_hz as f64) * (FRAME_DT as f64);
        if self.vib_phase >= TAU {
            self.vib_phase -= TAU;
        }
        let vib_depth = ((self.note_age_sec - 0.14) / 0.28).clamp(0.0, 1.0);
        let vib_semitones =
            ((self.vib_depth_cents as f64) / 100.0) * (vib_depth as f64) * libm::sin(self.vib_phase);
        let bend_semi = self.pitch_bend_semitones as f64;
        let f0_inst = self.smooth_f0_hz * libm::pow(2.0, (vib_semitones + bend_semi) / 12.0);

        // Smooth clickless attack (~25 ms) / release (~75 ms) envelope.
        self.prev_env_gain = self.env_gain;
        let target_env = if self.gate { self.velocity } else { 0.0 };
        let env_tau = if self.gate { 0.025 } else { 0.075 };
        let a_env = 1.0 - libm::expf(-FRAME_DT / env_tau);
        self.env_gain += (target_env - self.env_gain) * a_env;
        if !self.gate && self.env_gain < 1e-4 {
            self.env_gain = 0.0;
        }

        let vuv = if self.gate || self.env_gain > 0.01 { 1.0 } else { 0.0 };
        let log_f0_norm = if vuv > 0.5 {
            libm::log2(f0_inst.max(65.0) / 220.0) as f32
        } else {
            0.0
        };
        // Keep mapper F0 query inside trained tessitura while harmonic prior sings exact target F0!
        let log_f0_mapper = if vuv > 0.5 { log_f0_norm.clamp(-0.65, 1.15) } else { 0.0 };
        let note_age_norm = (self.note_age_sec / 1.5).clamp(0.0, 1.0);

        let ctrl = [
            log_f0_mapper,
            vuv,
            self.smooth_effort.clamp(0.08, 1.15),
            self.smooth_breath.clamp(0.05, 0.70),
            self.smooth_tension.clamp(-1.2, 1.2),
            self.smooth_vx,
            self.smooth_vy,
            note_age_norm,
        ];

        self.mapper.predict_frame(self.singer_id, &ctrl, &mut self.feat_55);
        // Restore exact target pitch & sanitize mapper acoustic hints for CausalWavehaxV15.
        self.feat_55[48] = log_f0_norm;
        self.feat_55[49] = vuv;
        for a in &mut self.feat_55[50..54] {
            *a = a.clamp(0.0, 1.0);
        }
        self.feat_55[54] = if vuv > 0.5 { self.feat_55[54].clamp(0.15, 0.95) } else { 0.0 };

        self.vocoder.process_frame(&self.feat_55, &mut self.frame_buf);

        // Clickless per-sample envelope ramp across the 240-sample hop.
        let g0 = self.prev_env_gain;
        let dg = (self.env_gain - g0) / (HOP as f32);
        for i in 0..HOP {
            let s = self.frame_buf[i] * (g0 + dg * (i as f32));
            self.frame_buf[i] = if s.is_finite() && s.abs() >= 1e-30 { s } else { 0.0 };
        }
        self.frame_pos = 0;
    }

    /// Render an arbitrary-length audio block into `out` with **zero heap allocations**.
    pub fn process_block(&mut self, out: &mut [f32]) {
        let mut written = 0usize;
        let total = out.len();
        while written < total {
            if self.frame_pos >= HOP {
                self.render_next_frame();
            }
            let avail = HOP - self.frame_pos;
            let take = avail.min(total - written);
            out[written..written + take]
                .copy_from_slice(&self.frame_buf[self.frame_pos..self.frame_pos + take]);
            self.frame_pos += take;
            written += take;
        }
    }
}
