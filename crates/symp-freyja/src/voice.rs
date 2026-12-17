// SPDX-License-Identifier: GPL-3.0-or-later
//! One synth voice and the voice allocator, ported from Odin 2's `Source/audio/Voice.h`.
//!
//! Odin wires modulation through raw pointers; here the processor hands every voice a
//! [`VoiceDest`] (the summed mod-matrix outputs for that voice) and a [`VoiceCtx`] (the shared,
//! per-sample instrument state) each sample.

use crate::filters::{Comb, Diode, FilterBase, FilterMods, Formant, Korg35, Ladder, OnePole, Sem12};
use crate::fx::{Distortion, RingMod, RingMods};
use crate::math::{pitch_shift, Rng};
use crate::modsrc::{Adsr, AmpMods, Amplifier, EnvMods, Lfo, LfoBank};
use crate::osc::{Analog, Chiptune, Fm, Multi, OscBase, PitchMods, Pm, SyncState, Vector, Wavetable1D, Wavetable2D};
use crate::tables::{Tables, NUM_WAVETABLES};

pub const VOICES: usize = 24;

// Odin oscillator type ids (`GlobalIncludes.h`).
pub const OSC_ANALOG: i32 = 2;
pub const OSC_WAVETABLE: i32 = 3;
pub const OSC_MULTI: i32 = 4;
pub const OSC_VECTOR: i32 = 5;
pub const OSC_CHIPTUNE: i32 = 6;
pub const OSC_FM: i32 = 7;
pub const OSC_PM: i32 = 8;
pub const OSC_NOISE: i32 = 15;
pub const OSC_WAVEDRAW: i32 = 20;
pub const OSC_CHIPDRAW: i32 = 21;
pub const OSC_SPECDRAW: i32 = 22;

// Odin filter type ids.
pub const FIL_NONE: i32 = 1;
pub const FIL_LP24: i32 = 2;
pub const FIL_HP12: i32 = 7;
pub const FIL_SEM12: i32 = 15;
pub const FIL_DIODE: i32 = 19;
pub const FIL_KORG_LP: i32 = 24;
pub const FIL_KORG_HP: i32 = 25;
pub const FIL_COMB: i32 = 30;
pub const FIL_FORMANT: i32 = 35;
pub const FIL_RINGMOD: i32 = 40;

pub const MINUS_12_DB_GAIN: f32 = 0.251_189;
pub const PLUS_12_DB_GAIN: f32 = 3.981_072;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMode {
    Legato = 1,
    Poly = 2,
    Retrig = 3,
}

/// Odin's volume-modulation law (used for osc, filter and master levels).
#[inline]
pub fn vol_mod(smooth: f32, m: f32) -> f32 {
    if m == 0.0 {
        return smooth;
    }
    if m < 0.0 {
        return (smooth * (1.0 + m)).max(0.0);
    }
    let mut v = smooth;
    if smooth > MINUS_12_DB_GAIN {
        v *= libm::powf(PLUS_12_DB_GAIN, m);
    } else {
        v += (1.0 - v) * m;
    }
    v.min(PLUS_12_DB_GAIN)
}

/// Odin `NoiseOscillator`: white noise through a one-pole low-pass and high-pass.
#[derive(Clone, Debug)]
pub struct Noise {
    lp_base: FilterBase,
    hp_base: FilterBase,
    lp: OnePole,
    hp: OnePole,
    sr: f64,
}

impl Default for Noise {
    fn default() -> Self {
        let mut lp_base = FilterBase::default();
        lp_base.freq_base = crate::filters::FILTER_FC_MAX;
        let mut hp_base = FilterBase::default();
        hp_base.freq_base = crate::filters::FILTER_FC_MIN;
        Noise { lp_base, hp_base, lp: OnePole::default(), hp: OnePole { lowpass: false, ..OnePole::default() }, sr: 48_000.0 }
    }
}

impl Noise {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr as f64;
        self.lp_base.set_sample_rate(sr as f64);
        self.hp_base.set_sample_rate(sr as f64);
    }
    pub fn set_lp(&mut self, f: f32) {
        self.lp_base.freq_base = f as f64;
    }
    pub fn set_hp(&mut self, f: f32) {
        self.hp_base.freq_base = f as f64;
    }
    pub fn tick(&mut self, rng: &mut Rng, lp_mod: f32, hp_mod: f32) -> f32 {
        self.lp_base.update(&FilterMods { freq: lp_mod, ..FilterMods::default() });
        self.hp_base.update(&FilterMods { freq: hp_mod, ..FilterMods::default() });
        self.lp.set_cutoff(self.lp_base.freq_modded, self.sr);
        self.hp.set_cutoff(self.hp_base.freq_modded, self.sr);
        let w = rng.bipolar() as f64;
        self.hp.tick(self.lp.tick(w)) as f32
    }
}

/// Every oscillator model for one of the three oscillator slots (Odin keeps all of them alive so
/// switching type keeps state).
#[derive(Clone, Debug, Default)]
pub struct OscSlot {
    pub analog: Analog,
    pub wavetable: Wavetable2D,
    pub multi: Multi,
    pub vector: Vector,
    pub chiptune: Chiptune,
    pub fm: Fm,
    pub pm: Pm,
    pub noise: Noise,
    pub wavedraw: Wavetable1D,
    pub chipdraw: Wavetable1D,
    pub specdraw: Wavetable1D,
}

impl OscSlot {
    fn new(slot: usize) -> Self {
        let mut s = OscSlot::default();
        s.wavedraw.wavetable = NUM_WAVETABLES + slot;
        s.chipdraw.wavetable = NUM_WAVETABLES + 3 + slot;
        s.specdraw.wavetable = NUM_WAVETABLES + 6 + slot;
        s.fm.carrier_ratio = 1;
        s.fm.modulator_ratio = 1;
        s.pm.carrier_ratio = 1;
        s.pm.modulator_ratio = 1;
        s
    }
    /// The `Oscillator` base of every model (pitch, glide and reset settings apply to all).
    pub fn bases_mut(&mut self) -> [&mut OscBase; 10] {
        [
            &mut self.analog.wt.base,
            &mut self.wavetable.wt.base,
            &mut self.multi.w2d.wt.base,
            &mut self.vector.wt.base,
            &mut self.chiptune.wt.base,
            &mut self.fm.base,
            &mut self.pm.base,
            &mut self.wavedraw.base,
            &mut self.chipdraw.base,
            &mut self.specdraw.base,
        ]
    }
    /// Odin `setOscSyncEnabled` (FM, PM and multi have no sync input).
    pub fn set_sync_enabled(&mut self, on: bool) {
        self.analog.wt.sync_enabled = on;
        self.wavetable.wt.sync_enabled = on;
        self.wavedraw.sync_enabled = on;
        self.specdraw.sync_enabled = on;
        self.chipdraw.sync_enabled = on;
        self.chiptune.wt.sync_enabled = on;
        self.vector.wt.sync_enabled = on;
    }
    fn set_sample_rate(&mut self, sr: f32, rng: &mut Rng) {
        self.analog.set_sample_rate(sr, rng);
        self.wavetable.wt.set_sample_rate(sr);
        self.multi.w2d.wt.set_sample_rate(sr);
        self.vector.wt.set_sample_rate(sr);
        self.chiptune.set_sample_rate(sr);
        self.fm.set_sample_rate(sr);
        self.pm.set_sample_rate(sr);
        self.noise.set_sample_rate(sr);
        self.wavedraw.set_sample_rate(sr);
        self.chipdraw.set_sample_rate(sr);
        self.specdraw.set_sample_rate(sr);
    }
    fn hard_reset(&mut self) {
        self.analog.wt.reset();
        self.wavetable.wt.reset();
        self.multi.reset();
        self.vector.wt.reset();
        self.chiptune.reset();
        self.fm.reset();
        self.pm.reset();
        self.wavedraw.reset();
        self.chipdraw.reset();
        self.specdraw.reset();
    }
    /// Odin `Oscillator::voiceStart` on every model.
    fn voice_start(&mut self, reset_phase: bool, envelope_off: bool, rng: &mut Rng) {
        self.analog.wt.voice_start(reset_phase, rng);
        self.wavetable.wt.voice_start(reset_phase, rng);
        self.wavedraw.voice_start(reset_phase, rng);
        self.chipdraw.voice_start(reset_phase, rng);
        self.specdraw.voice_start(reset_phase, rng);
        // Multi uses `envelope_off`, not the unison flag (as in Odin).
        if envelope_off {
            self.multi.randomize_phase(rng);
        }
        if self.multi.w2d.wt.base.reset_active {
            self.multi.reset();
        }
        self.vector.wt.voice_start(reset_phase, rng);
        if reset_phase {
            self.chiptune.wt.randomize_phase(rng);
        }
        if self.chiptune.wt.base.reset_active {
            self.chiptune.reset();
        }
        if reset_phase {
            self.fm.carrier.randomize_phase(rng);
            self.fm.modulator.randomize_phase(rng);
            self.pm.carrier.randomize_phase(rng);
        }
        // FM/PM override `reset()` and do not clear their own base mods.
        if self.fm.base.reset_active {
            self.fm.reset();
        }
        if self.pm.base.reset_active {
            self.pm.reset();
        }
        // Odin calls voiceStart on the draw oscillators twice; the second call only repeats a
        // phase randomisation, so it is reproduced for identical random-number usage.
        self.wavedraw.voice_start(reset_phase, rng);
        self.specdraw.voice_start(reset_phase, rng);
        self.chipdraw.voice_start(reset_phase, rng);
    }
    /// Reset flag and position of the model currently selected, used as the hard-sync source.
    fn sync_state(&self, osc_type: i32) -> Option<SyncState> {
        let b = match osc_type {
            OSC_ANALOG => &self.analog.wt.base,
            OSC_WAVETABLE => &self.wavetable.wt.base,
            OSC_MULTI => &self.multi.w2d.wt.base,
            OSC_VECTOR => &self.vector.wt.base,
            OSC_CHIPTUNE => &self.chiptune.wt.base,
            OSC_FM => &self.fm.base,
            OSC_PM => &self.pm.base,
            OSC_WAVEDRAW => &self.wavedraw.base,
            OSC_CHIPDRAW => &self.chipdraw.base,
            OSC_SPECDRAW => &self.specdraw.base,
            _ => return None,
        };
        Some(SyncState { flag: b.reset_flag, position: b.reset_position })
    }
}

/// One filter slot: all of Odin's filter models for slot 1 or 2 (also used for the stereo
/// filter 3).
#[derive(Clone, Debug)]
pub struct FilterSlot {
    pub ladder: Ladder,
    pub sem: Sem12,
    pub korg: Korg35,
    pub diode: Diode,
    pub formant: Formant,
    pub comb: Comb,
    pub ring: RingMod,
}

impl Default for FilterSlot {
    fn default() -> Self {
        FilterSlot {
            ladder: Ladder::default(),
            sem: Sem12::default(),
            korg: Korg35::default(),
            diode: Diode::default(),
            formant: Formant::default(),
            comb: Comb::default(),
            ring: RingMod::new(),
        }
    }
}

/// Modulation of one filter slot as summed by the mod matrix.
#[derive(Clone, Copy, Debug, Default)]
pub struct FilterDest {
    pub freq: f32,
    pub res: f32,
    pub gain: f32,
    pub env: f32,
    pub vel: f32,
    pub kbd: f32,
    pub saturation: f32,
    pub sem_transition: f32,
    pub formant_transition: f32,
    pub ringmod_amount: f32,
}

impl FilterSlot {
    pub fn set_sample_rate(&mut self, sr: f32) {
        let s = sr as f64;
        self.ladder.set_sample_rate(s);
        self.sem.set_sample_rate(s);
        self.korg.set_sample_rate(s);
        self.diode.set_sample_rate(s);
        self.formant.set_sample_rate(sr);
        self.comb.set_sample_rate(sr);
        self.ring.base.set_sample_rate(sr);
    }
    pub fn reset(&mut self) {
        self.ladder.reset();
        self.diode.reset();
        self.formant.reset();
        self.korg.reset();
        self.sem.reset();
        self.comb.reset();
    }
    pub fn set_midi(&mut self, note: i32, vel: i32) {
        for b in [&mut self.ladder.base, &mut self.diode.base, &mut self.korg.base, &mut self.sem.base] {
            b.midi_note = note;
            b.midi_velocity = vel;
        }
        self.comb.midi_note = note;
        self.comb.midi_velocity = vel;
        self.ring.midi_note = note;
        self.ring.midi_velocity = vel;
        // Odin never sets the formant filter's MIDI velocity (it stays 0), reproduced.
    }
    pub fn set_kbd(&mut self, v: f32) {
        for b in [&mut self.ladder.base, &mut self.sem.base, &mut self.korg.base, &mut self.diode.base] {
            b.kbd_amount = v;
        }
        self.comb.kbd_amount = v;
        self.ring.kbd_amount = v;
    }
    pub fn set_vel(&mut self, v: f32) {
        for b in [&mut self.ladder.base, &mut self.sem.base, &mut self.korg.base, &mut self.diode.base, &mut self.formant.base] {
            b.vel_amount = v;
        }
        self.comb.vel_amount = v;
        self.ring.vel_amount = v;
    }
    pub fn set_env_amount(&mut self, v: f32) {
        for b in [&mut self.ladder.base, &mut self.sem.base, &mut self.korg.base, &mut self.diode.base, &mut self.formant.base] {
            b.env_amount = v;
        }
        self.comb.env_amount = v;
        self.ring.env_amount = v;
    }
    pub fn set_env_value(&mut self, v: f32) {
        for b in [&mut self.ladder.base, &mut self.sem.base, &mut self.korg.base, &mut self.diode.base, &mut self.formant.base] {
            b.env_value = v;
        }
        self.comb.env_value = v;
        self.ring.env_value = v;
    }
    pub fn set_saturation(&mut self, v: f32) {
        for b in [&mut self.ladder.base, &mut self.sem.base, &mut self.korg.base, &mut self.diode.base] {
            b.overdrive = v;
        }
    }
    pub fn set_res(&mut self, r: f32) {
        let r = r as f64;
        self.ladder.set_res(r);
        self.sem.set_res(r);
        self.korg.set_res(r);
        self.diode.set_res(r);
        self.comb.feedback = r as f32;
    }
    pub fn set_type(&mut self, t: i32) {
        if (FIL_LP24..=FIL_HP12).contains(&t) {
            use crate::filters::LadderMode::*;
            self.ladder.set_mode([Lp4, Lp2, Bp4, Bp2, Hp4, Hp2][(t - FIL_LP24) as usize]);
        } else if t == FIL_KORG_LP {
            self.korg.set_lowpass(true);
        } else if t == FIL_KORG_HP {
            self.korg.set_lowpass(false);
        }
    }

    /// One sample through the selected model (no output gain).
    pub fn process(&mut self, t: &Tables, ftype: i32, freq: f32, x: f32, d: &FilterDest) -> f32 {
        let fm = FilterMods {
            freq: d.freq,
            res: d.res,
            saturation: d.saturation,
            env: d.env,
            vel: d.vel,
            kbd: d.kbd,
            transition: if ftype == FIL_SEM12 { d.sem_transition } else { d.formant_transition },
        };
        match ftype {
            FIL_LP24..=FIL_HP12 => {
                self.ladder.base.freq_base = freq as f64;
                self.ladder.update(&fm);
                self.ladder.tick(x as f64, &fm) as f32
            }
            FIL_SEM12 => {
                self.sem.base.freq_base = freq as f64;
                self.sem.update(&fm);
                self.sem.tick(x as f64, &fm) as f32
            }
            FIL_KORG_LP | FIL_KORG_HP => {
                self.korg.base.freq_base = freq as f64;
                self.korg.update(&fm);
                self.korg.tick(x as f64, &fm) as f32
            }
            FIL_DIODE => {
                self.diode.base.freq_base = freq as f64;
                self.diode.update(&fm);
                self.diode.tick(x as f64, &fm) as f32
            }
            FIL_FORMANT => {
                // Odin connects no frequency mod to the formant filter; only transition, env, vel.
                self.formant.base.freq_base = freq as f64;
                let fm = FilterMods { freq: 0.0, kbd: 0.0, ..fm };
                self.formant.update(&fm);
                self.formant.tick(x as f64) as f32
            }
            FIL_COMB => {
                self.comb.set_freq(freq);
                self.comb.tick(x, &fm)
            }
            FIL_RINGMOD => {
                let rm = RingMods { freq: d.freq, amount: d.ringmod_amount, env: d.env, vel: d.vel, kbd: d.kbd };
                self.ring.update(freq, &rm);
                self.ring.tick(t, x, &rm)
            }
            _ => x,
        }
    }
}

/// Mod-matrix destinations of one oscillator slot.
#[derive(Clone, Copy, Debug, Default)]
pub struct OscDest {
    pub pitch_exp: f32,
    pub pitch_lin: f32,
    pub vol: f32,
    pub pulse_width: f32,
    pub position: f32,
    pub detune: f32,
    pub spread: f32,
    pub x: f32,
    pub y: f32,
    pub arp_speed: f32,
    pub fm_amount: f32,
    pub carrier_ratio: f32,
    pub modulator_ratio: f32,
    pub lp_freq: f32,
    pub hp_freq: f32,
}

/// All per-voice mod-matrix destinations.
#[derive(Clone, Copy, Debug, Default)]
pub struct VoiceDest {
    pub osc: [OscDest; 3],
    pub filter: [FilterDest; 2],
    pub env: [EnvMods; 3],
    pub lfo_freq: [f32; 3],
    pub amp_gain: f32,
    pub amp_pan: f32,
    pub amp_vel: f32,
    pub dist_boost: f32,
    pub dist_drywet: f32,
}

/// Instrument-wide state each voice reads while rendering one sample.
#[derive(Clone, Copy, Debug)]
pub struct VoiceCtx {
    pub osc_type: [i32; 3],
    pub fil_type: [i32; 2],
    pub osc_vol: [f32; 3],
    pub fil_gain: [f32; 2],
    pub fil_freq: [f32; 2],
    /// `[filter][osc]` routing switches.
    pub fil_osc: [[bool; 3]; 2],
    pub fil2_fil1: bool,
    pub fil_to_amp: [bool; 2],
    pub wt_source_lfo: [bool; 3],
    pub pitchbend: f32,
    pub glide_mod: f32,
    pub dist_on: bool,
}

/// One Odin voice.
#[derive(Clone, Debug)]
pub struct Voice {
    pub osc: [OscSlot; 3],
    pub filter: [FilterSlot; 2],
    pub env: [Adsr; 3],
    pub lfo: [Lfo; 3],
    pub amp: Amplifier,
    pub distortion: [Distortion; 2],

    pub unison_pan_position: f32,
    pub unison_detune_position: f32,
    pub unison_detune_factor: f32,
    pub unison_detune_amount: f32,
    pub unison_gain_reduction: f32,
    pub arp_mod_1: f32,
    pub arp_mod_2: f32,
    pub play_mode: PlayMode,
    pub key_src: f32,
    pub vel_src: f32,
    pub aftertouch_src: f32,
    pub random_src: f32,
    pub in_release: bool,
    pub active: bool,
    pub midi_key: i32,

    // Mod sources rendered by this voice (read by the mod matrix one sample later).
    pub osc_out: [f32; 3],
    pub fil_out: [f32; 2],
    pub adsr_out: [f32; 3],
    pub lfo_out: [f32; 3],
}

impl Voice {
    pub fn new(sr: f32, rng: &mut Rng) -> Self {
        let mut v = Voice {
            osc: [OscSlot::new(0), OscSlot::new(1), OscSlot::new(2)],
            filter: [FilterSlot::default(), FilterSlot::default()],
            env: [Adsr::default(), Adsr::default(), Adsr::default()],
            lfo: [Lfo::default(), Lfo::default(), Lfo::default()],
            amp: Amplifier::default(),
            distortion: [Distortion::default(), Distortion::default()],
            unison_pan_position: 0.0,
            unison_detune_position: 0.0,
            unison_detune_factor: 1.0,
            unison_detune_amount: 0.08,
            unison_gain_reduction: 1.0,
            arp_mod_1: 0.0,
            arp_mod_2: 0.0,
            play_mode: PlayMode::Poly,
            key_src: 0.0,
            vel_src: 0.0,
            aftertouch_src: 0.0,
            random_src: rng.bipolar(),
            in_release: false,
            active: false,
            midi_key: 0,
            osc_out: [0.0; 3],
            fil_out: [0.0; 2],
            adsr_out: [0.0; 3],
            lfo_out: [0.0; 3],
        };
        v.set_sample_rate(sr, rng);
        v
    }

    pub fn set_sample_rate(&mut self, sr: f32, rng: &mut Rng) {
        for e in &mut self.env {
            e.set_sample_rate(sr);
        }
        for f in &mut self.filter {
            f.set_sample_rate(sr);
        }
        for o in &mut self.osc {
            o.set_sample_rate(sr, rng);
        }
        for l in &mut self.lfo {
            l.set_sample_rate(sr);
        }
    }

    pub fn hard_reset(&mut self) {
        self.aftertouch_src = 0.0;
        for f in &mut self.filter {
            f.reset();
        }
        for o in &mut self.osc {
            o.hard_reset();
        }
        for l in &mut self.lfo {
            l.reset();
        }
        for d in &mut self.distortion {
            d.reset();
        }
        self.active = false;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        key: i32,
        vel: i32,
        last_key: i32,
        unison_pan: f32,
        unison_detune: f32,
        unison_gain: f32,
        unison_active: bool,
        arp_mod_1: f32,
        arp_mod_2: f32,
        rng: &mut Rng,
    ) {
        self.reset(unison_active, rng);
        let (f, last) = (midi_to_freq(key), midi_to_freq(last_key));
        self.set_glide_frequencies(last, f);
        let note = (key - 21).max(0);
        for fil in &mut self.filter {
            fil.set_midi(note, vel);
        }
        self.active = true;
        self.midi_key = key;
        self.key_src = key as f32 / 127.0;
        self.vel_src = vel as f32 / 127.0;
        match self.play_mode {
            PlayMode::Legato => self.env.iter_mut().for_each(|e| e.restart_legato()),
            PlayMode::Retrig => self.env.iter_mut().for_each(|e| e.restart_retrig()),
            PlayMode::Poly => self.env.iter_mut().for_each(|e| e.reset()),
        }
        self.random_src = rng.bipolar();
        self.aftertouch_src = 0.0;
        self.unison_pan_position = unison_pan;
        self.unison_detune_position = unison_detune;
        self.unison_gain_reduction = unison_gain;
        self.in_release = false;
        self.arp_mod_1 = arp_mod_1;
        self.arp_mod_2 = arp_mod_2;
        self.calc_unison_detune_factor();
    }

    pub(crate) fn set_glide_frequencies(&mut self, previous: f32, target: f32) {
        for oscillator in &mut self.osc {
            for base in oscillator.bases_mut() {
                base.set_base_frequency(previous);
                base.set_glide_target(target);
            }
        }
    }

    fn reset(&mut self, unison_active: bool, rng: &mut Rng) {
        self.reset_legato(unison_active, rng);
        if self.play_mode == PlayMode::Poly {
            for f in &mut self.filter {
                f.reset();
            }
        }
    }

    fn reset_legato(&mut self, unison_active: bool, rng: &mut Rng) {
        let envelope_off = self.env[0].is_off();
        let reset_phase = unison_active && envelope_off;
        for o in &mut self.osc {
            o.voice_start(reset_phase, envelope_off, rng);
        }
        for l in &mut self.lfo {
            l.voice_start(rng);
        }
    }

    pub fn calc_unison_detune_factor(&mut self) {
        self.unison_detune_factor = libm::powf(2.0, self.unison_detune_position * self.unison_detune_amount / 12.0);
    }

    pub fn set_unison_detune_amount(&mut self, a: f32) {
        self.unison_detune_amount = a;
        if self.active {
            self.calc_unison_detune_factor();
        }
    }

    pub fn key_up(&mut self, key: i32, d: &VoiceDest) -> bool {
        if self.midi_key == key {
            self.start_release(d);
            return true;
        }
        false
    }

    pub fn start_release(&mut self, d: &VoiceDest) {
        for (e, m) in self.env.iter_mut().zip(d.env.iter()) {
            e.start_release(m);
        }
        self.in_release = true;
    }

    /// Render one sample. Returns the stereo output and whether the amp envelope just ended.
    pub fn render(
        &mut self,
        t: &Tables,
        lfo_bank: &LfoBank,
        rng: &mut Rng,
        c: &VoiceCtx,
        d: &VoiceDest,
    ) -> ([f32; 2], bool) {
        let mut ended = false;
        for m in 0..3 {
            let (v, e) = self.env[m].tick(&d.env[m]);
            self.adsr_out[m] = v;
            if m == 0 {
                ended = e;
            }
            self.lfo[m].update(d.lfo_freq[m]);
            self.lfo_out[m] = self.lfo[m].tick(t, lfo_bank, rng);
        }

        let mut sync: Option<SyncState> = None;
        for i in 0..3 {
            let od = &d.osc[i];
            let pm = PitchMods {
                pitchbend: c.pitchbend,
                pitch_exp: od.pitch_exp,
                pitch_lin: od.pitch_lin,
                glide: c.glide_mod,
                unison_detune: self.unison_detune_factor,
            };
            let s = if i == 0 { None } else { sync };
            let o = &mut self.osc[i];
            let out = match c.osc_type[i] {
                OSC_ANALOG => {
                    o.analog.update(&pm, rng);
                    o.analog.process(t, od.pulse_width, s)
                }
                OSC_WAVETABLE => {
                    o.wavetable.update(&pm);
                    let env = if c.wt_source_lfo[i] { self.lfo_out[0] } else { self.adsr_out[2] };
                    o.wavetable.process(t, od.position, env, s)
                }
                OSC_MULTI => {
                    o.multi.update(&pm, od.detune);
                    o.multi.process(t, od.position, od.spread)
                }
                OSC_VECTOR => {
                    o.vector.update(&pm);
                    o.vector.process(t, od.x, od.y, s)
                }
                OSC_CHIPTUNE => {
                    o.chiptune.update(&pm, od.arp_speed);
                    o.chiptune.process(t, rng, s)
                }
                OSC_FM => {
                    o.fm.update(t, &pm, od.fm_amount, od.carrier_ratio, od.modulator_ratio);
                    o.fm.process(t)
                }
                OSC_PM => {
                    o.pm.update(t, &pm, od.fm_amount, od.carrier_ratio, od.modulator_ratio);
                    o.pm.process(t)
                }
                OSC_NOISE => o.noise.tick(rng, od.lp_freq, od.hp_freq),
                OSC_WAVEDRAW => {
                    o.wavedraw.update(&pm);
                    o.wavedraw.process(t, s)
                }
                OSC_CHIPDRAW => {
                    o.chipdraw.update(&pm);
                    o.chipdraw.process(t, s)
                }
                OSC_SPECDRAW => {
                    o.specdraw.update(&pm);
                    o.specdraw.process(t, s)
                }
                _ => 0.0,
            };
            if i == 0 {
                sync = o.sync_state(c.osc_type[0]);
            }
            self.osc_out[i] = out * vol_mod(c.osc_vol[i], od.vol);
        }

        let env_value = self.adsr_out[1];
        let mut fil_in = [0.0f32; 2];
        for f in 0..2 {
            self.filter[f].set_env_value(env_value);
            for o in 0..3 {
                if c.fil_osc[f][o] {
                    fil_in[f] += self.osc_out[o];
                }
            }
            let ft = c.fil_type[f];
            // Pre-filter OTA/CP3 analog mixer saturation: unity small-signal slope,
            // warm odd + subtle even-harmonic drive into the ZDF filter stage.
            let driven_in = if ft != FIL_NONE {
                let d = fil_in[f] * 0.90;
                libm::tanhf(d + 0.035 * d * d) / 0.90
            } else {
                fil_in[f]
            };
            let mut y = self.filter[f].process(t, ft, c.fil_freq[f], driven_in, &d.filter[f]);
            if ft != FIL_NONE {
                y *= vol_mod(c.fil_gain[f], d.filter[f].gain);
            }
            self.fil_out[f] = y;
            if f == 0 && c.fil2_fil1 {
                fil_in[1] += y;
            }
        }

        let mut mono = 0.0;
        if c.fil_to_amp[0] {
            mono += self.fil_out[0];
        }
        if c.fil_to_amp[1] {
            mono += self.fil_out[1];
        }
        let am = AmpMods {
            gain: d.amp_gain,
            pan: d.amp_pan,
            vel: d.amp_vel,
            unison_pan_position: self.unison_pan_position,
            unison_gain_reduction: self.unison_gain_reduction,
        };
        let (mut l, mut r) = self.amp.tick(mono, &am);
        if c.dist_on {
            l = self.distortion[0].tick(l as f64, d.dist_boost, d.dist_drywet) as f32;
            r = self.distortion[1].tick(r as f64, d.dist_boost, d.dist_drywet) as f32;
        }
        let a = self.adsr_out[0];
        ([l * a, r * a], ended)
    }
}

/// Standard 12-TET tuning, A4 = 440 Hz (Odin's default `Tunings::Tuning`).
pub fn midi_to_freq(note: i32) -> f32 {
    440.0 * libm::powf(2.0, (note - 69) as f32 / 12.0)
}

/// Odin's pitch multiplier for octave/semitone/cent controls.
pub fn pitch_mul(semitones: f32) -> f32 {
    pitch_shift(semitones)
}

/// Odin `VoiceManager`.
#[derive(Clone, Debug)]
pub struct VoiceManager {
    pub busy: [bool; VOICES],
    history: [usize; VOICES],
    kill_list: [bool; VOICES],
    kill_list_note: [i32; VOICES],
    sustain: bool,
    pub sustain_float: f32,
    pub mode: PlayMode,
}

impl Default for VoiceManager {
    fn default() -> Self {
        let mut history = [0; VOICES];
        for (i, h) in history.iter_mut().enumerate() {
            *h = i;
        }
        VoiceManager {
            busy: [false; VOICES],
            history,
            kill_list: [false; VOICES],
            kill_list_note: [0; VOICES],
            sustain: false,
            sustain_float: 0.0,
            mode: PlayMode::Poly,
        }
    }
}

impl VoiceManager {
    /// Odin `getVoices`. Returns the picked voice indices and how many were picked.
    pub fn get_voices(&mut self, note: i32, unison: usize, voices: &mut [Voice]) -> ([usize; VOICES], usize) {
        let mut ret = Picked { v: [0; VOICES], n: 0 };
        let unison = unison.min(VOICES);
        if self.mode != PlayMode::Poly {
            for i in 0..unison {
                ret.push(i);
            }
            return ret.done();
        }
        if self.sustain {
            for v in 0..VOICES {
                if self.kill_list[v] && self.kill_list_note[v] == note {
                    self.kill_list[v] = false;
                    ret.push(v);
                    if ret.n >= unison {
                        return ret.done();
                    }
                }
            }
        }
        for i in 0..VOICES {
            if !self.busy[i] {
                self.busy[i] = true;
                voices[i].in_release = false;
                self.kill_list[i] = false;
                self.update_history(i);
                ret.push(i);
                if ret.n >= unison {
                    return ret.done();
                }
            }
        }
        // Steal voices out of release, oldest first. Odin's loop re-tests the same history slot
        // after a steal (`++i` inside a decrementing loop); reproduced.
        let mut i = VOICES as isize - 1;
        while i >= 0 {
            let v = self.history[i as usize];
            if voices[v].in_release {
                self.kill_list[v] = false;
                ret.push(v);
                self.update_history(v);
                if ret.n >= unison {
                    return ret.done();
                }
                i += 1;
            }
            i -= 1;
        }
        let to_steal = unison.saturating_sub(ret.n);
        for _ in 0..to_steal {
            let v = self.history[VOICES - 1];
            self.kill_list[v] = false;
            ret.push(v);
            self.update_history(v);
        }
        ret.done()
    }
    pub fn newest(&self) -> usize {
        self.history[0]
    }
    pub fn free(&mut self, v: usize) {
        self.busy[v] = false;
    }
    pub fn set_sustain(&mut self, on: bool) {
        self.sustain = on;
        self.sustain_float = if on { 1.0 } else { 0.0 };
    }
    pub fn sustain(&self) -> bool {
        self.sustain
    }
    pub fn add_to_kill_list(&mut self, v: usize, note: i32) {
        self.kill_list_note[v] = note;
        self.kill_list[v] = true;
    }
    pub fn on_kill_list(&self, v: usize) -> bool {
        self.kill_list[v]
    }
    pub fn clear_kill_list(&mut self) {
        self.kill_list = [false; VOICES];
    }
    fn update_history(&mut self, next: usize) {
        let mut idx = 0;
        while self.history[idx] != next {
            idx += 1;
        }
        for v in (1..=idx).rev() {
            self.history[v] = self.history[v - 1];
        }
        self.history[0] = next;
    }
    pub fn reset(&mut self) {
        for v in 0..VOICES {
            self.history[v] = v;
            self.busy[v] = false;
            self.kill_list[v] = false;
        }
        self.set_sustain(false);
    }
}

struct Picked {
    v: [usize; VOICES],
    n: usize,
}

impl Picked {
    fn push(&mut self, i: usize) {
        if self.n < VOICES {
            self.v[self.n] = i;
            self.n += 1;
        }
    }
    fn done(self) -> ([usize; VOICES], usize) {
        (self.v, self.n)
    }
}
