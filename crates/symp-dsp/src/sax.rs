//! Physical-Modeling Saxophone Engine v2 (True Conical Bore + Cane-Reed Beating + Tonehole Lattice).
//!
//! Fixes the "hollow flute" bug of v1 (which used a half-period cylindrical pipe = odd harmonics only):
//! - True conical-bore waveguide (`T0 = fs / f0`) with conical high-pass spherical-wave coupling
//!   -> excites the FULL even + odd harmonic series (1f, 2f, 3f, 4f, 5f, 6f...) and overblows at the octave!
//! - Asymmetric cane-reed beating against the mouthpiece lay ("bite" / embouchure + brassy edge)
//! - Open-tonehole high-pass radiation lattice (radiates bright brassy harmonics > 1 kHz while reflecting lows)
//! - Zero external dependencies, zero heap allocations in `process()`, bit-deterministic.

#[allow(unused_imports)]
use crate::no_std_math::{F64Ext, FloatExt};

use core::f32::consts::TAU;

use symp_model::{
    midi_note_to_hz, CurveMap, ParamId, ParamValues, SympEvent, SympEventKind,
};

use crate::rng::DetRng;
use crate::smoother::{ParamBank, Smoother};
use crate::space::{soft_limit, FdnSpace};
use crate::waveguide::{DcBlocker, FracDelayLine, LossFilter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaxProfile {
    TenorSax,
    AltoSax,
}

#[derive(Debug, Clone, Copy)]
struct SaxFormant {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl SaxFormant {
    fn peaking(sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) -> Self {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = TAU * freq_hz.clamp(40.0, sample_rate * 0.44) / sample_rate;
        let alpha = w0.sin() / (2.0 * q.max(0.4));
        let cos_w0 = w0.cos();
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn lowpass(sample_rate: f32, freq_hz: f32, q: f32) -> Self {
        let w0 = TAU * freq_hz.clamp(40.0, sample_rate * 0.44) / sample_rate;
        let alpha = w0.sin() / (2.0 * q.max(0.5));
        let cos_w0 = w0.cos();
        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn clear(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Monophonic expressive Saxophone Voice (True Conical Bore + Brassy Reed Beating).
#[derive(Clone)]
pub struct SaxVoice {
    sample_rate: f32,
    rng: DetRng,

    // Full-period conical bore waveguide (`T0 = fs / f0`) + tonehole reflection filter
    delay_bore: FracDelayLine,
    tonehole_lp: LossFilter,
    conical_hp_x1: f32,
    conical_hp_y1: f32,
    reed_lp: f32,
    dc_blocker: DcBlocker,

    // Breath turbulence & key-click transient filters
    breath_lp: f32,
    breath_hp_x1: f32,
    breath_hp_y1: f32,
    key_click_env: f32,
    key_click_lp: f32,

    // Brassy conical saxophone body & tonehole radiation formants
    formant_chest: SaxFormant,
    formant_honk: SaxFormant,
    formant_brass: SaxFormant,
    bell_rolloff: SaxFormant,

    // Pitch / jaw vibrato / growl / breath state
    active_note: Option<u8>,
    target_midi: f32,
    pitch_smoother: Smoother,
    pitch_bend_semitones: f32,
    scoop_env: f32,
    vibrato_phase: f32,
    vibrato_onset: f32,
    growl_phase: f32,
    human_drift_lp: f32,
    breath_env: Smoother,
    note_velocity: f32,
    denormal_flip: f32,
}

impl SaxVoice {
    pub fn new(sample_rate: f32, profile: SaxProfile, seed: u64) -> Self {
        let (f_chest, f_honk, f_brass, f_roll) = match profile {
            SaxProfile::TenorSax => (
                SaxFormant::peaking(sample_rate, 310.0, 1.3, 4.5),  // Warm brass body
                SaxFormant::peaking(sample_rate, 920.0, 1.6, 5.5),  // Signature Tenor Sax vocal formant
                SaxFormant::peaking(sample_rate, 1950.0, 1.8, 3.8), // Brassy cane-reed bite
                SaxFormant::lowpass(sample_rate, 3400.0, 0.72),     // Warm brass bell roll-off
            ),
            SaxProfile::AltoSax => (
                SaxFormant::peaking(sample_rate, 420.0, 1.4, 3.8),
                SaxFormant::peaking(sample_rate, 1220.0, 1.7, 5.5),
                SaxFormant::peaking(sample_rate, 2500.0, 1.8, 4.2),
                SaxFormant::lowpass(sample_rate, 4200.0, 0.72),
            ),
        };

        Self {
            sample_rate,
            rng: DetRng::new(seed),
            delay_bore: FracDelayLine::new(),
            tonehole_lp: LossFilter::new(),
            conical_hp_x1: 0.0,
            conical_hp_y1: 0.0,
            reed_lp: 0.0,
            dc_blocker: DcBlocker::new(),
            breath_lp: 0.0,
            breath_hp_x1: 0.0,
            breath_hp_y1: 0.0,
            key_click_env: 0.0,
            key_click_lp: 0.0,
            formant_chest: f_chest,
            formant_honk: f_honk,
            formant_brass: f_brass,
            bell_rolloff: f_roll,
            active_note: None,
            target_midi: 58.0,
            pitch_smoother: Smoother::new(58.0, 18.0, sample_rate),
            pitch_bend_semitones: 0.0,
            scoop_env: 0.0,
            vibrato_phase: 0.0,
            vibrato_onset: 0.0,
            growl_phase: 0.0,
            human_drift_lp: 0.0,
            breath_env: Smoother::new(0.0, 22.0, sample_rate),
            note_velocity: 0.8,
            denormal_flip: 1e-20,
        }
    }

    pub fn reset(&mut self) {
        self.delay_bore.clear();
        self.tonehole_lp.clear();
        self.conical_hp_x1 = 0.0;
        self.conical_hp_y1 = 0.0;
        self.reed_lp = 0.0;
        self.dc_blocker.clear();
        self.breath_lp = 0.0;
        self.breath_hp_x1 = 0.0;
        self.breath_hp_y1 = 0.0;
        self.key_click_env = 0.0;
        self.key_click_lp = 0.0;
        self.formant_chest.clear();
        self.formant_honk.clear();
        self.formant_brass.clear();
        self.bell_rolloff.clear();
        self.active_note = None;
        self.breath_env.reset(0.0);
        self.vibrato_onset = 0.0;
        self.scoop_env = 0.0;
    }

    pub fn note_on(&mut self, note: u8, velocity: f32, portamento_ms: f32) {
        let was_active = self.active_note.is_some();
        self.active_note = Some(note);
        self.target_midi = note as f32;
        self.note_velocity = velocity.clamp(0.05, 1.0);
        self.key_click_env = 1.0;

        if was_active {
            self.pitch_smoother
                .set_time_ms(portamento_ms.max(12.0), self.sample_rate);
            self.pitch_smoother.set_target(self.target_midi);
            self.vibrato_onset *= 0.45;
        } else {
            self.pitch_smoother.reset(self.target_midi);
            self.scoop_env = 1.0;
            self.vibrato_onset = 0.0;
            let attack_ms = 36.0 - 24.0 * self.note_velocity;
            self.breath_env
                .set_time_ms(attack_ms.max(7.0), self.sample_rate);
        }
        self.breath_env.set_target(1.0);
    }

    pub fn note_off(&mut self, note: u8) {
        if self.active_note == Some(note) {
            self.active_note = None;
            self.breath_env.set_time_ms(28.0, self.sample_rate);
            self.breath_env.set_target(0.0);
        }
    }

    pub fn set_pitch_bend(&mut self, semitones: f32) {
        self.pitch_bend_semitones = semitones.clamp(-24.0, 24.0);
    }

    #[inline]
    pub fn process_sample(&mut self, params: &mut ParamBank, expr_curve: &CurveMap) -> f32 {
        let expr = expr_curve.map(params.next(ParamId::Expression));
        let bite = params.next(ParamId::BowPressure);       // Embouchure "bite" / reed stiffness
        let breath_amt = params.next(ParamId::RosinNoise);  // Sub-tone breathiness
        let vib_depth = params.next(ParamId::VibratoDepth);
        let vib_rate = 3.8 + 2.8 * params.next(ParamId::VibratoRate);
        let growl_amt = params.next(ParamId::Dispersion);   // Throat growl (28 Hz)
        let damping = params.next(ParamId::StringDamping);

        let white = self.rng.next_bipolar();
        self.human_drift_lp += (1.6 / self.sample_rate) * (white - self.human_drift_lp);
        let human_drift = (self.human_drift_lp * 14.0).clamp(-1.0, 1.0);

        self.scoop_env *= 1.0 - (1.0 / (0.036 * self.sample_rate));
        self.key_click_env *= 1.0 - (1.0 / (0.004 * self.sample_rate));

        // Authentic Sax Jaw Vibrato
        if self.active_note.is_some() {
            self.vibrato_onset = (self.vibrato_onset + 1.0 / (0.36 * self.sample_rate)).min(1.0);
        } else {
            self.vibrato_onset = (self.vibrato_onset - 1.0 / (0.08 * self.sample_rate)).max(0.0);
        }
        self.vibrato_phase += (vib_rate + 0.20 * human_drift) / self.sample_rate;
        if self.vibrato_phase >= 1.0 {
            self.vibrato_phase -= 1.0;
        }
        let vib_wave = (self.vibrato_phase * TAU).sin();
        let vib_env = self.vibrato_onset * self.vibrato_onset;
        let vib_semi = (vib_wave - 0.25) * vib_depth * 0.22 * vib_env;

        // 28 Hz jazz throat growl
        self.growl_phase += (28.0 + 3.0 * human_drift) / self.sample_rate;
        if self.growl_phase >= 1.0 {
            self.growl_phase -= 1.0;
        }
        let growl_mod = 1.0 - growl_amt * 0.34 * (0.5 + 0.5 * (self.growl_phase * TAU).sin());

        let scoop_semi = -0.22 * self.scoop_env;
        let midi_pitch =
            self.pitch_smoother.next() + self.pitch_bend_semitones + vib_semi + scoop_semi;
        let freq_hz = midi_note_to_hz(midi_pitch).clamp(65.0, 2200.0);

        // ====================================================================
        // TRUE CONICAL BORE WAVEGUIDE (Full Period T0 = fs / f0!)
        // Unlike a cylindrical clarinet (T0/2 inverting -> odd harmonics only),
        // a conical bore reflects in-phase around the full period T0 -> ALL
        // harmonics (1f, 2f, 3f, 4f, 5f, 6f...) with brassy sawtooth richness!
        // ====================================================================
        let brightness = (0.84 + 0.10 * expr - 0.30 * damping).clamp(0.35, 0.94);
        let filter_delay = LossFilter::phase_delay_samples(brightness) + 1.15;
        let d_bore = (self.sample_rate / freq_hz - filter_delay).clamp(6.0, 1950.0);

        let raw_bore = self.delay_bore.read(d_bore);

        let gate = self.breath_env.next();
        let refl_gain = if gate > 0.01 { 0.955 } else { 0.85 };
        // Tonehole lattice low-pass reflection (lows reflect back, highs radiate out!)
        let bore_lp_refl = self.tonehole_lp.process(raw_bore, brightness, refl_gain);

        // Conical spherical-wave high-pass coupling (cutoff ~60 Hz so fundamental stays locked without accidental octave overblow!)
        let conical_return = bore_lp_refl - self.conical_hp_x1 + 0.992 * self.conical_hp_y1;
        self.conical_hp_x1 = bore_lp_refl;
        self.conical_hp_y1 = conical_return;

        // Band-passed breath turbulence (~1.2 kHz - 5.5 kHz)
        self.breath_lp += 0.38 * (white - self.breath_lp);
        let breath_hp = self.breath_lp - self.breath_hp_x1 + 0.82 * self.breath_hp_y1;
        self.breath_hp_x1 = self.breath_lp;
        self.breath_hp_y1 = breath_hp;

        let breath_dyn = gate
            * (0.32 + 0.68 * expr)
            * (0.50 + 0.50 * self.note_velocity)
            * (1.0 + 0.03 * human_drift + 0.05 * vib_wave * vib_depth * vib_env)
            * growl_mod;
        let p_mouth = breath_dyn * 0.96 + breath_hp * breath_amt * (0.045 + 0.05 * gate);

        // ====================================================================
        // Asymmetric Cane-Reed Beating Junction ("Bite" & Brassy Sawtooth Edge)
        // Reed slams asymmetrically against the hard mouthpiece facing -> strong
        // even + odd harmonics and brassy brightness bloom with CC11!
        // ====================================================================
        self.denormal_flip = -self.denormal_flip;
        let p_bore = conical_return + self.denormal_flip;
        let delta_p = p_mouth - p_bore;

        // Reed opening h_reed: hits negative-resistance beating slope cleanly while staying >= 0.05
        let p_close = 0.96 - 0.30 * bite;
        let opening = (1.0 - delta_p / p_close.max(0.32)).clamp(0.05, 1.45);
        // Bernoulli-like asymmetric reed flow + sharp beating knee
        let reed_flow = opening * delta_p.signum() * delta_p.abs().sqrt() * (1.28 + 0.50 * expr);

        // Brassy nonlinear wave steepening inside the conical brass body
        let drive = 0.85 + 1.5 * expr * (0.4 + 0.6 * bite);
        let injected = ((p_bore * 0.84 + reed_flow * 0.60) * drive).tanh() / drive;

        // Reed-tip compliance LP (~4.0 kHz) keeps brassy sax presence without 3 kHz fizz
        self.reed_lp += 0.44 * (injected - self.reed_lp);
        let p_out = self.reed_lp.clamp(-2.5, 2.5);
        self.delay_bore.push(p_out);

        // Open-tonehole high-pass radiation + warm bore core + sub-tone air + key-click
        let tonehole_hp = raw_bore - 0.78 * bore_lp_refl;
        let subtone_air = breath_hp * breath_amt * gate * (0.032 * (1.15 - 0.5 * expr));
        self.key_click_lp += 0.16 * (white * self.key_click_env - self.key_click_lp);
        let key_click = self.key_click_lp * 0.024;

        let raw_out = self.dc_blocker.process(tonehole_hp * 0.65 + p_out * 0.55 + subtone_air + key_click);
        let shaped = self.formant_chest.process(raw_out);
        let shaped = self.formant_honk.process(shaped);
        let shaped = self.formant_brass.process(shaped);
        let out = self.bell_rolloff.process(shaped) * 0.65;

        if out.is_finite() {
            out
        } else {
            self.reset();
            0.0
        }
    }
}

/// Standalone Saxophone Engine wrapper with integrated FDN Space (zero-alloc `process`).
#[derive(Clone)]
pub struct SaxEngine {
    params: ParamBank,
    expr_curve: CurveMap,
    voice: SaxVoice,
    space: FdnSpace,
}

impl SaxEngine {
    pub fn new(sample_rate: f32, profile: SaxProfile) -> Self {
        let mut initial = ParamValues::default();
        match profile {
            SaxProfile::TenorSax => {
                initial.set(ParamId::Expression, 0.76);
                initial.set(ParamId::BowPressure, 0.58); // Embouchure "bite"
                initial.set(ParamId::RosinNoise, 0.28);  // Breathiness
                initial.set(ParamId::VibratoDepth, 0.22);
                initial.set(ParamId::VibratoRate, 0.42);
                initial.set(ParamId::StringDamping, 0.26);
                initial.set(ParamId::Dispersion, 0.08);  // Growl
                initial.set(ParamId::RoomMix, 0.24);
                initial.set(ParamId::MasterGain, 0.80);
            }
            SaxProfile::AltoSax => {
                initial.set(ParamId::Expression, 0.78);
                initial.set(ParamId::BowPressure, 0.62);
                initial.set(ParamId::RosinNoise, 0.22);
                initial.set(ParamId::VibratoDepth, 0.24);
                initial.set(ParamId::VibratoRate, 0.46);
                initial.set(ParamId::StringDamping, 0.22);
                initial.set(ParamId::Dispersion, 0.05);
                initial.set(ParamId::RoomMix, 0.24);
                initial.set(ParamId::MasterGain, 0.80);
            }
        }
        Self {
            params: ParamBank::new(&initial, sample_rate),
            expr_curve: CurveMap {
                gamma: 1.05,
                min_out: 0.0,
                max_out: 1.0,
            },
            voice: SaxVoice::new(sample_rate, profile, 0x5341_5858_0002_0001),
            space: FdnSpace::new(sample_rate),
        }
    }

    #[inline]
    fn handle_event(&mut self, kind: SympEventKind) {
        match kind {
            SympEventKind::NoteOn { note, velocity } => {
                let port_ms = self.params.current(ParamId::PortamentoMs) * 180.0;
                self.voice.note_on(note, velocity, port_ms);
            }
            SympEventKind::NoteOff { note } => self.voice.note_off(note),
            SympEventKind::PitchBend { semitones } => self.voice.set_pitch_bend(semitones),
            SympEventKind::ControlChange { cc, value } => match cc {
                1 => self.params.set_target(ParamId::VibratoDepth, value),
                2 | 11 => self.params.set_target(ParamId::Expression, value),
                74 => self.params.set_target(ParamId::Dispersion, value),
                _ => {}
            },
            SympEventKind::ChannelPressure { pressure } => {
                self.params.set_target(ParamId::Dispersion, pressure);
            }
            SympEventKind::ParamSet { id, norm } => self.params.set_target(id, norm),
        }
    }

    pub fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;

        for i in 0..frames {
            while ev_idx < events.len() && (events[ev_idx].sample_offset as usize) <= i {
                self.handle_event(events[ev_idx].kind);
                ev_idx += 1;
            }

            let mono = self.voice.process_sample(&mut self.params, &self.expr_curve);
            let room_mix = self.params.next(ParamId::RoomMix);
            let master_norm = self.params.next(ParamId::MasterGain);
            let master_db = -24.0 + 30.0 * master_norm;
            let master_lin = 10.0_f32.powf(master_db * 0.05);

            let (wet_l, wet_r) = self.space.process(mono);
            let dry_gain = 1.0 - room_mix * 0.38;
            out_l[i] = soft_limit((mono * dry_gain + wet_l * room_mix) * master_lin);
            out_r[i] = soft_limit((mono * dry_gain + wet_r * room_mix) * master_lin);
        }

        while ev_idx < events.len() {
            self.handle_event(events[ev_idx].kind);
            ev_idx += 1;
        }
    }
}
