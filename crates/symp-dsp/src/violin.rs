//! Bowed Violin Voice & Unified SYMP Engine (v0.2 Natural Acoustic Voicing).
//!
//! Improvements over v0.1:
//! - Human bow-arm attack choreography (42 ms natural Helmholtz lock-in + legato finger-stop dip)
//! - Organic vibrato (slow 1/f rate/bow micro-drift + sympathetic amplitude/timbre modulation)
//! - Wooden bridge compliance filter before the 64-mode spruce/maple body

#[allow(unused_imports)]
use crate::no_std_math::{F64Ext, FloatExt};

use core::f32::consts::TAU;

use symp_model::{
    midi_note_to_hz, CurveMap, ParamId, ParamValues, SympEvent, SympEventKind, SympTelemetry,
};

use crate::bow::BowExciter;
use crate::modal::ModalBody;
use crate::rng::DetRng;
use crate::smoother::{ParamBank, Smoother};
use crate::space::{soft_limit, FdnSpace};
use crate::waveguide::{Allpass1, DcBlocker, FracDelayLine, LossFilter};

/// Monophonic expressive Bowed Violin voice (SYMP continuous legato & bowing).
#[derive(Clone)]
pub struct BowedViolinVoice {
    sample_rate: f32,
    rng: DetRng,

    // Dual-segment waveguide: bridge side (length beta * D) and nut side ((1 - beta) * D)
    delay_bridge: FracDelayLine,
    delay_nut: FracDelayLine,
    loss_bridge: LossFilter,
    loss_nut: LossFilter,
    dispersion_1: Allpass1,
    dispersion_2: Allpass1,
    dc_blocker: DcBlocker,
    bridge_compliance_lp: f32,

    // Exciter & modal body
    bow: BowExciter,
    body: ModalBody,

    // Pitch / vibrato / human bow-arm state
    active_note: Option<u8>,
    target_midi: f32,
    pitch_smoother: Smoother,
    pitch_bend_semitones: f32,
    vibrato_phase: f32,
    vibrato_onset: f32,
    human_drift_lp: f32,
    legato_dip_env: f32,
    bow_direction: f32, // +1.0 down-bow, -1.0 up-bow
    gate_env: Smoother,
    note_velocity: f32,
    denormal_flip: f32,

    // Cached state for telemetry
    last_freq_hz: f32,
    last_beta: f32,
    last_bow_vel: f32,
    last_bow_force: f32,
    last_delay_nut: f32,
}

impl BowedViolinVoice {
    pub fn new(sample_rate: f32, seed: u64) -> Self {
        Self {
            sample_rate,
            rng: DetRng::new(seed),
            delay_bridge: FracDelayLine::new(),
            delay_nut: FracDelayLine::new(),
            loss_bridge: LossFilter::new(),
            loss_nut: LossFilter::new(),
            dispersion_1: Allpass1::new(),
            dispersion_2: Allpass1::new(),
            dc_blocker: DcBlocker::new(),
            bridge_compliance_lp: 0.0,
            bow: BowExciter::new(),
            body: ModalBody::new(sample_rate),
            active_note: None,
            target_midi: 69.0,
            pitch_smoother: Smoother::new(69.0, 28.0, sample_rate),
            pitch_bend_semitones: 0.0,
            vibrato_phase: 0.0,
            vibrato_onset: 0.0,
            human_drift_lp: 0.0,
            legato_dip_env: 0.0,
            bow_direction: 1.0,
            gate_env: Smoother::new(0.0, 42.0, sample_rate),
            note_velocity: 0.8,
            denormal_flip: 1e-20,
            last_freq_hz: 440.0,
            last_beta: 0.12,
            last_bow_vel: 0.0,
            last_bow_force: 0.0,
            last_delay_nut: 90.0,
        }
    }

    pub fn reset(&mut self) {
        self.delay_bridge.clear();
        self.delay_nut.clear();
        self.loss_bridge.clear();
        self.loss_nut.clear();
        self.dispersion_1.clear();
        self.dispersion_2.clear();
        self.dc_blocker.clear();
        self.bridge_compliance_lp = 0.0;
        self.bow.clear();
        self.body.clear();
        self.active_note = None;
        self.gate_env.reset(0.0);
        self.vibrato_onset = 0.0;
        self.legato_dip_env = 0.0;
    }

    pub fn note_on(&mut self, note: u8, velocity: f32, portamento_ms: f32) {
        let was_active = self.active_note.is_some();
        self.active_note = Some(note);
        self.target_midi = note as f32;
        self.note_velocity = velocity.clamp(0.05, 1.0);

        if was_active {
            // Legato transition: smooth glide + brief human finger-stop bow dip
            self.pitch_smoother
                .set_time_ms(portamento_ms.max(14.0), self.sample_rate);
            self.pitch_smoother.set_target(self.target_midi);
            self.legato_dip_env = 1.0;
            self.vibrato_onset *= 0.45; // brief vibrato settle on new finger stop
        } else {
            // Fresh articulation: snap pitch, alternate bow direction, natural velocity-scaled attack
            self.pitch_smoother.reset(self.target_midi);
            self.bow_direction = -self.bow_direction;
            self.vibrato_onset = 0.0;
            self.legato_dip_env = 0.0;
            // Faster attack for high velocity (martele), softer 65 ms bloom for gentle notes
            let attack_ms = 68.0 - 46.0 * self.note_velocity;
            self.gate_env.set_time_ms(attack_ms.max(16.0), self.sample_rate);
        }
        self.gate_env.set_target(1.0);
    }

    pub fn note_off(&mut self, note: u8) {
        if self.active_note == Some(note) {
            self.active_note = None;
            self.gate_env.set_time_ms(32.0, self.sample_rate);
            self.gate_env.set_target(0.0);
        }
    }

    pub fn set_pitch_bend(&mut self, semitones: f32) {
        self.pitch_bend_semitones = semitones.clamp(-24.0, 24.0);
    }

    /// Process a single audio sample through the bowed string + 64-mode spruce/maple body.
    #[inline]
    pub fn process_sample(&mut self, params: &mut ParamBank, expr_curve: &CurveMap) -> f32 {
        // Pull smoothed parameters
        let expr = expr_curve.map(params.next(ParamId::Expression));
        let bow_press_param = params.next(ParamId::BowPressure);
        let bow_pos_param = params.next(ParamId::BowPosition);
        let bow_vel_param = params.next(ParamId::BowVelocity);
        let rosin = params.next(ParamId::RosinNoise);
        let vib_depth = params.next(ParamId::VibratoDepth);
        let vib_rate_base = 3.8 + 3.6 * params.next(ParamId::VibratoRate);
        let body_mix = params.next(ParamId::BodyResonance);
        let body_size = params.next(ParamId::BodySize);
        let damping = params.next(ParamId::StringDamping);
        let dispersion = params.next(ParamId::Dispersion);

        self.body.set_body_size(body_size);

        // Ultra-slow human micro-drift (~1.5 Hz filtered noise) for organic bow arm & vibrato rate
        let drift_in = self.rng.next_bipolar();
        self.human_drift_lp += (1.8 / self.sample_rate) * (drift_in - self.human_drift_lp);
        let human_drift = (self.human_drift_lp * 18.0).clamp(-1.0, 1.0);

        // Decay legato finger-stop dip (~32 ms)
        self.legato_dip_env *= 1.0 - (1.0 / (0.032 * self.sample_rate));

        // Organic Vibrato LFO with delayed onset (~320 ms) & subtle rate wander
        if self.active_note.is_some() {
            self.vibrato_onset = (self.vibrato_onset + 1.0 / (0.32 * self.sample_rate)).min(1.0);
        } else {
            self.vibrato_onset = (self.vibrato_onset - 1.0 / (0.09 * self.sample_rate)).max(0.0);
        }
        let vib_rate = (vib_rate_base + 0.35 * human_drift).clamp(2.5, 8.5);
        self.vibrato_phase += vib_rate / self.sample_rate;
        if self.vibrato_phase >= 1.0 {
            self.vibrato_phase -= 1.0;
        }
        let vib_wave = (self.vibrato_phase * TAU).sin();
        let vib_env = self.vibrato_onset * self.vibrato_onset; // smooth quadratic swell
        let vib_semitones = vib_wave * vib_depth * 0.38 * vib_env;

        // Instantaneous pitch & total round-trip delay
        let midi_pitch = self.pitch_smoother.next() + self.pitch_bend_semitones + vib_semitones;
        let freq_hz = midi_note_to_hz(midi_pitch).clamp(32.0, 4200.0);
        self.last_freq_hz = freq_hz;

        // String brightness: slightly warmer on higher notes & dynamically brighter with expression
        let expr_bright = 0.08 * expr;
        let brightness = (0.82 + expr_bright - 0.46 * damping).clamp(0.22, 0.90);
        let disp_coeff = dispersion * 0.42;
        let filter_delay = LossFilter::phase_delay_samples(brightness) * 2.0
            + Allpass1::phase_delay_samples(disp_coeff) * 2.0;

        let total_delay = (self.sample_rate / freq_hz - filter_delay).clamp(6.0, 1950.0);
        // Subtle vibrato bow-point micro-motion + user bow position beta in [0.07, 0.28]
        let beta = (0.07 + 0.21 * bow_pos_param + 0.004 * human_drift).clamp(0.05, 0.32);
        self.last_beta = beta;

        let d_bridge = (total_delay * beta).max(2.0);
        let d_nut = (total_delay * (1.0 - beta)).max(2.0);
        self.last_delay_nut = d_nut;

        let raw_from_bridge = self.delay_bridge.read(d_bridge);
        let raw_from_nut = self.delay_nut.read(d_nut);

        let gate = self.gate_env.next();
        let refl_gain = if gate > 0.01 { 0.9960 } else { 0.986 };

        let v_from_bridge = -self.loss_bridge.process(raw_from_bridge, brightness, refl_gain);
        let v_disp = self.dispersion_1.process(raw_from_nut, disp_coeff);
        let v_disp = self.dispersion_2.process(v_disp, disp_coeff);
        let v_from_nut = -self.loss_nut.process(v_disp, brightness * 0.94, refl_gain);

        // Bow velocity & pressure with legato finger-stop dip, human arm breath, and sympathetic vibrato AM
        let legato_scale = 1.0 - 0.22 * self.legato_dip_env;
        let vib_am = 1.0 + 0.06 * vib_wave * vib_depth * vib_env;
        let arm_breath = 1.0 + 0.04 * human_drift;

        let dyn_scale = gate * expr * (0.42 + 0.58 * self.note_velocity) * legato_scale * vib_am * arm_breath;
        let bow_vel = self.bow_direction * (0.04 + 0.38 * bow_vel_param) * dyn_scale;
        let bow_force = (bow_press_param * (0.32 + 0.68 * expr) * gate * legato_scale).clamp(0.0, 1.0);
        self.last_bow_vel = bow_vel;
        self.last_bow_force = bow_force;

        self.denormal_flip = -self.denormal_flip;
        let v_incoming = v_from_bridge + v_from_nut + self.denormal_flip;

        let (v_delta, rosin_tap) =
            self.bow
                .excite(v_incoming, bow_vel, bow_force, rosin, &mut self.rng);

        let v_to_bridge = (v_from_nut + v_delta).clamp(-3.5, 3.5);
        let v_to_nut = (v_from_bridge + v_delta).clamp(-3.5, 3.5);

        self.delay_bridge.push(v_to_bridge);
        self.delay_nut.push(v_to_nut);

        // Bridge transverse force pickup -> DC blocker -> wooden bridge compliance LP -> 64-mode Body
        let bridge_raw = self.dc_blocker.process(raw_from_bridge + rosin_tap);
        self.bridge_compliance_lp += 0.44 * (bridge_raw - self.bridge_compliance_lp);
        let bridge_sig = self.bridge_compliance_lp;

        let body_sig = self.body.process(bridge_sig);
        // Heavy acoustic body dominance (eliminates dry direct-string synth buzz)
        let mixed = bridge_sig * (1.0 - body_mix) * 0.38 + body_sig * body_mix * 2.8;

        if mixed.is_finite() {
            mixed
        } else {
            self.reset();
            0.0
        }
    }

    pub fn fill_telemetry(&self, rms_l: f32, rms_r: f32, out: &mut SympTelemetry) {
        out.active = self.active_note.is_some();
        out.current_freq_hz = self.last_freq_hz;
        out.bow_velocity = self.last_bow_vel;
        out.bow_force = self.last_bow_force;
        out.bow_position_beta = self.last_beta;
        out.string_velocity_at_bow = self.bow.last_string_vel();
        out.friction_force = self.bow.last_friction_force();
        out.rms_left = rms_l;
        out.rms_right = rms_r;
        self.delay_nut
            .snapshot_into(self.last_delay_nut, &mut out.string_profile);
    }
}

/// Top-level SYMP DSP Engine (zero allocations inside `process()`).
#[derive(Clone)]
pub struct SympEngine {
    sample_rate: f32,
    params: ParamBank,
    expr_curve: CurveMap,
    voice: BowedViolinVoice,
    space: FdnSpace,
    telemetry: SympTelemetry,
}

impl SympEngine {
    pub fn new(sample_rate: f32) -> Self {
        let initial = ParamValues::solo_violin();
        Self {
            sample_rate,
            params: ParamBank::new(&initial, sample_rate),
            expr_curve: CurveMap {
                gamma: 1.15,
                min_out: 0.0,
                max_out: 1.0,
            },
            voice: BowedViolinVoice::new(sample_rate, 0x5359_4D50_0001_0001),
            space: FdnSpace::new(sample_rate),
            telemetry: SympTelemetry::default(),
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn load_preset(&mut self, preset: &ParamValues) {
        self.params.apply_values(preset);
    }

    pub fn reset_preset(&mut self, preset: &ParamValues) {
        self.params.reset_values(preset);
        self.voice.reset();
        self.space.clear();
    }

    pub fn set_param(&mut self, id: ParamId, norm: f32) {
        self.params.set_target(id, norm);
    }

    pub fn telemetry(&self) -> &SympTelemetry {
        &self.telemetry
    }

    #[inline]
    fn handle_event(&mut self, kind: SympEventKind) {
        match kind {
            SympEventKind::NoteOn { note, velocity } => {
                let port_ms = self.params.current(ParamId::PortamentoMs) * 250.0;
                self.voice.note_on(note, velocity, port_ms);
            }
            SympEventKind::NoteOff { note } => {
                self.voice.note_off(note);
            }
            SympEventKind::PitchBend { semitones } => {
                self.voice.set_pitch_bend(semitones);
            }
            SympEventKind::ControlChange { cc, value } => match cc {
                1 => self.params.set_target(ParamId::VibratoDepth, value),
                2 => self.params.set_target(ParamId::BowPosition, value),
                11 => self.params.set_target(ParamId::Expression, value),
                74 => self.params.set_target(ParamId::BowPressure, value),
                _ => {}
            },
            SympEventKind::ChannelPressure { pressure } => {
                self.params.set_target(ParamId::BowPressure, pressure);
            }
            SympEventKind::ParamSet { id, norm } => {
                self.params.set_target(id, norm);
            }
        }
    }

    /// Real-time audio-thread processing entry point.
    /// Guaranteed zero heap allocations, zero locks, and zero syscalls.
    pub fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len());
        let mut ev_idx = 0usize;
        let mut sum_sq_l = 0.0_f32;
        let mut sum_sq_r = 0.0_f32;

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
            let dry_gain = 1.0 - room_mix * 0.40;
            let l = soft_limit((mono * dry_gain + wet_l * room_mix) * master_lin);
            let r = soft_limit((mono * dry_gain + wet_r * room_mix) * master_lin);

            out_l[i] = l;
            out_r[i] = r;
            sum_sq_l += l * l;
            sum_sq_r += r * r;
        }

        while ev_idx < events.len() {
            self.handle_event(events[ev_idx].kind);
            ev_idx += 1;
        }

        if frames > 0 {
            let inv = 1.0 / frames as f32;
            self.voice
                .fill_telemetry((sum_sq_l * inv).sqrt(), (sum_sq_r * inv).sqrt(), &mut self.telemetry);
        }
    }
}
