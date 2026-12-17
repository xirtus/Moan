// SPDX-License-Identifier: GPL-3.0-or-later
//! The instrument: voices, mod matrix, filter 3, FX chain, arpeggiator and patch state.
//! Ported from Odin 2's `PluginProcessor*.cpp`.

use crate::arp::Arpeggiator;
use crate::fx::{Chorus, DelayMods, Delay, DistAlgo, Flanger, ModFxMods, Phaser, ZitaReverb};
use crate::math::{db_to_gain, Rng};
use crate::modmatrix::{GlobalDest, GlobalSources, ModMatrix};
use crate::modsrc::{Adsr, Lfo, LfoBank};
use crate::patch::{self, OdinPatch, Var};
use crate::tables::{DrawTables, Tables, WtBank, CHIPDRAW_STEPS, SPECDRAW_STEPS, WAVEDRAW_STEPS};
use crate::voice::*;
use crate::wt_maps::{map_chiptune, map_fm, map_vector};
use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec::Vec;

const GAIN_SMOOTHING: f32 = 0.995;
const PITCHBEND_SMOOTHING: f32 = 0.998;
const FILTER_FREQ_SMOOTHING: f32 = 0.998;
const PAD_SMOOTHING: f32 = 0.998;
const PATCH_MIGRATION_VERSION: f64 = 5.0;

/// Odin's init patch (GPL-3.0-or-later, from the Odin 2 repository).
pub const INIT_PATCH: &[u8] = include_bytes!("../data/init_patch.odin");

/// Unison layouts: pan positions, detune shuffle and gain per voice count (Odin's tables).
fn unison_layout(n: usize) -> (&'static [f32], &'static [usize], f32) {
    match n {
        2 => (&[-1.0, 1.0], &[0, 1], 0.86),
        3 => (&[-1.0, 0.0, 1.0], &[0, 1, 2], 0.75),
        4 => (&[-1.0, -0.333_33, 0.333_333_3, 1.0], &[2, 0, 3, 1], 0.65),
        6 => (&[-1.0, -0.6, -0.2, 0.2, 0.6, 1.0], &[1, 4, 2, 0, 5, 3], 0.53),
        12 => (
            &[-1.0, -0.8181, -0.6363, -0.454_54, -0.2787, -0.0909, 0.0909, 0.2787, 0.454_54, 0.6363, 0.8181, 1.0],
            &[3, 9, 6, 10, 7, 4, 0, 11, 5, 1, 8, 2],
            0.45,
        ),
        _ => (&[0.0], &[0], 1.0),
    }
}

/// Odin `valueToDenominator` for the sync-time pickers.
fn denominator(v: i32) -> f32 {
    match v {
        0 => 1.0,
        1 => 2.0,
        2 => 4.0,
        3 => 8.0,
        4 => 12.0,
        5 => 16.0,
        6 => 24.0,
        7 => 32.0,
        8 => 48.0,
        _ => 16.0,
    }
}

/// JUCE `Decibels::decibelsToGain` with Odin's -59.99 dB floor for level knobs.
fn level_gain(db: f32) -> f32 {
    if db > -59.99 {
        libm::powf(10.0, db * 0.05)
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MidiEvent {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8 },
    /// 14-bit value, 8192 = centre.
    PitchWheel(u16),
    /// Controller 1, 0..127.
    ModWheel(u8),
    /// Controller 2, 0..127.
    Breath(u8),
    Sustain(bool),
    SoftPedal(bool),
    PolyAftertouch { note: u8, value: u8 },
    ChannelPressure(u8),
    AllNotesOff,
}

/// The rest of Odin's processor state that lives outside the voices.
struct Fx {
    delay: Delay,
    phaser: Phaser,
    flanger: [Flanger; 2],
    chorus: [Chorus; 2],
    reverb: ZitaReverb,
    filter3: [FilterSlot; 2],
}

/// SYMP Freyja: the complete instrument.
pub struct Freyja {
    sr: f32,
    bank: Arc<WtBank>,
    draw: DrawTables,
    lfo_bank: LfoBank,
    rng: Rng,
    voices: Vec<Voice>,
    vdest: Box<[VoiceDest; VOICES]>,
    gdest: GlobalDest,
    gsrc: GlobalSources,
    manager: VoiceManager,
    matrix: ModMatrix,
    arp: Arpeggiator,
    global_env: Adsr,
    global_lfo: Lfo,
    fx: Box<Fx>,

    // Parameter state Odin reads through raw pointers.
    osc_type: [i32; 3],
    fil_type: [i32; 3],
    osc_vol: [f32; 3],
    osc_vol_smooth: [f32; 3],
    fil_gain: [f32; 3],
    fil_gain_smooth: [f32; 3],
    fil_freq: [f32; 3],
    fil_freq_smooth: [f32; 3],
    fil_osc: [[bool; 3]; 2],
    fil2_fil1: bool,
    fil_to_amp: [bool; 2],
    wt_source_lfo: [bool; 3],
    vowels: [[usize; 2]; 3],
    master: f32,
    master_smooth: f32,
    pitchbend: f32,
    pitchbend_smooth: f32,
    pitchbend_amount: f32,
    modwheel: f32,
    modwheel_smooth: f32,
    xy: [f32; 2],
    xy_smooth: [f32; 2],
    dist_on: bool,
    delay_on: bool,
    phaser_on: bool,
    flanger_on: bool,
    chorus_on: bool,
    reverb_on: bool,
    lfo_param_freq: [f32; 4],
    lfo_sync: [bool; 4],
    delay_time_param: f32,
    delay_sync: bool,
    phaser_rate_param: f32,
    phaser_sync: bool,
    flanger_rate_param: f32,
    flanger_sync: bool,
    chorus_rate_param: f32,
    chorus_sync: bool,
    lfo4_reset: bool,
    phaser_reset: bool,
    flanger_reset: bool,
    chorus_reset: bool,
    fx_position: [usize; 5], // delay, phaser, flanger, chorus, reverb
    bpm: f32,
    arp_on: bool,
    unison_voices: usize,
    play_mode: PlayMode,
    mono_notes: Vec<(i32, i32)>,
    last_note: i32,
    pub(crate) tuning_hz: [f32; 128],
    breath: f32,
    channel_pressure: f32,
    soft_pedal: f32,
    wavedraw: [[f32; WAVEDRAW_STEPS]; 3],
    chipdraw: [[f32; CHIPDRAW_STEPS]; 3],
    specdraw: [[f32; SPECDRAW_STEPS]; 3],
    draw_dirty: u16,
    patch_name: alloc::string::String,
    scratch_offs: Vec<i32>,
    /// Stereo DC blocker states for output warmth stage (~10 Hz high-pass).
    out_dc_x: [f32; 2],
    out_dc_y: [f32; 2],
    /// Arp step for the UI's step LEDs (-1 when idle).
    pub arp_step: i32,
}

impl Freyja {
    /// Build an instance with its own wavetable bank (allocates ~11 MB; call off the audio thread).
    pub fn new(sr: f32) -> Self {
        Self::with_bank(Arc::new(WtBank::new(sr)), sr)
    }

    /// Build an instance sharing a wavetable bank built for `sr`.
    pub fn with_bank(bank: Arc<WtBank>, sr: f32) -> Self {
        let mut rng = Rng::new(0x5EED_F2E1);
        let voices = (0..VOICES).map(|_| Voice::new(sr, &mut rng)).collect();
        let mut fx = Box::new(Fx {
            delay: Delay::default(),
            phaser: Phaser::default(),
            flanger: [Flanger::default(), Flanger::default()],
            chorus: [Chorus::default(), Chorus::default()],
            reverb: ZitaReverb::new(sr),
            filter3: [FilterSlot::default(), FilterSlot::default()],
        });
        fx.delay.set_sample_rate(sr);
        fx.phaser.set_sample_rate(sr);
        for f in &mut fx.flanger {
            f.set_sample_rate(sr);
        }
        for c in &mut fx.chorus {
            c.set_sample_rate(sr);
        }
        // Odin offsets the right-channel LFOs (setLFOResetPos) for stereo width.
        fx.chorus[1].lfo_reset_pos = 0.25;
        fx.chorus[1].reset_lfo();
        fx.flanger[1].lfo_reset_pos = 0.5;
        fx.flanger[1].reset_lfo();
        for f in &mut fx.filter3 {
            f.set_sample_rate(sr);
        }
        let mut global_env = Adsr::default();
        global_env.set_sample_rate(sr);
        let mut global_lfo = Lfo::default();
        global_lfo.set_sample_rate(sr);
        let mut arp = Arpeggiator::default();
        arp.set_sample_rate(sr);
        let mut s = Freyja {
            sr,
            bank,
            draw: DrawTables::new(sr),
            lfo_bank: LfoBank::default(),
            rng,
            voices,
            vdest: Box::new([VoiceDest::default(); VOICES]),
            gdest: GlobalDest::default(),
            gsrc: GlobalSources::default(),
            manager: VoiceManager::default(),
            matrix: ModMatrix::default(),
            arp,
            global_env,
            global_lfo,
            fx,
            osc_type: [OSC_ANALOG, 1, 1],
            fil_type: [FIL_LP24, FIL_NONE, FIL_NONE],
            osc_vol: [1.0; 3],
            osc_vol_smooth: [1.0; 3],
            fil_gain: [1.0; 3],
            fil_gain_smooth: [1.0; 3],
            fil_freq: [20_000.0, 2000.0, 2000.0],
            fil_freq_smooth: [20_000.0, 2000.0, 2000.0],
            fil_osc: [[true; 3], [false; 3]],
            fil2_fil1: true,
            fil_to_amp: [false, true],
            wt_source_lfo: [false; 3],
            vowels: [[0, 2]; 3],
            master: db_to_gain(-7.0),
            master_smooth: db_to_gain(-7.0),
            pitchbend: 0.0,
            pitchbend_smooth: 0.0,
            pitchbend_amount: 12.0,
            modwheel: 0.0,
            modwheel_smooth: 0.0,
            xy: [0.0; 2],
            xy_smooth: [0.0; 2],
            dist_on: false,
            delay_on: false,
            phaser_on: false,
            flanger_on: false,
            chorus_on: false,
            reverb_on: false,
            lfo_param_freq: [1.0; 4],
            lfo_sync: [false; 4],
            delay_time_param: 1.0,
            delay_sync: false,
            phaser_rate_param: 0.25,
            phaser_sync: false,
            flanger_rate_param: 0.15,
            flanger_sync: false,
            chorus_rate_param: 0.15,
            chorus_sync: false,
            lfo4_reset: false,
            phaser_reset: false,
            flanger_reset: false,
            chorus_reset: false,
            fx_position: [0, 1, 3, 2, 4],
            bpm: 120.0,
            arp_on: false,
            unison_voices: 1,
            play_mode: PlayMode::Poly,
            mono_notes: Vec::with_capacity(128),
            last_note: -1,
            tuning_hz: [0.0; 128],
            breath: 0.0,
            channel_pressure: 0.0,
            soft_pedal: 0.0,
            wavedraw: [default_wavedraw(); 3],
            chipdraw: [default_chipdraw(); 3],
            specdraw: [default_specdraw(); 3],
            draw_dirty: 0x1ff,
            patch_name: alloc::string::String::new(),
            scratch_offs: Vec::with_capacity(64),
            out_dc_x: [0.0; 2],
            out_dc_y: [0.0; 2],
            arp_step: -1,
        };
        s.load_odin(INIT_PATCH);
        s
    }

    pub fn sample_rate(&self) -> f32 {
        self.sr
    }
    /// Pitch-bend range in semitones (patch setting).
    pub fn pitchbend_amount(&self) -> f32 {
        self.pitchbend_amount
    }
    pub fn patch_name(&self) -> &str {
        &self.patch_name
    }

    // ------------------------------------------------------------------ patches

    /// Load an Odin `.odin` patch. Returns false if the file could not be parsed.
    pub fn load_odin(&mut self, bytes: &[u8]) -> bool {
        match patch::parse(bytes) {
            Some(p) => {
                self.load_patch(&p);
                true
            }
            None => false,
        }
    }

    /// Odin `readPatch` (+ `migratePatch`).
    pub fn load_patch(&mut self, p: &OdinPatch) {
        let migration = p.prop("misc", "patch_migration_version").and_then(|v| v.num()).unwrap_or(0.0);
        if migration < PATCH_MIGRATION_VERSION {
            if let Some(init) = patch::parse(INIT_PATCH) {
                self.apply_patch(&init);
            }
        }
        self.apply_patch(p);
        self.snap_smoothing();
    }

    fn apply_patch(&mut self, p: &OdinPatch) {
        // Draw values missing from a patch fall back to Odin's defaults.
        let has = |k: &str| p.prop("draw", k).is_some();
        for o in 0..3 {
            if !has(&alloc::format!("osc{}_wavedraw_values_0", o + 1)) {
                self.wavedraw[o] = default_wavedraw();
                self.draw_dirty |= 1 << o;
            }
            if !has(&alloc::format!("osc{}_chipdraw_values_0", o + 1)) {
                self.chipdraw[o] = default_chipdraw();
                self.draw_dirty |= 1 << (3 + o);
            }
            if !has(&alloc::format!("osc{}_specdraw_values_0", o + 1)) {
                self.specdraw[o] = default_specdraw();
                self.draw_dirty |= 1 << (6 + o);
            }
        }
        // migratePatch: these moved from parameters into the osc/misc trees.
        let migrated: Vec<(&str, f32)> = [
            "osc1_carrier_ratio",
            "osc2_carrier_ratio",
            "osc3_carrier_ratio",
            "osc1_modulator_ratio",
            "osc2_modulator_ratio",
            "osc3_modulator_ratio",
            "pitchbend_amount",
        ]
        .iter()
        .filter_map(|k| p.param(k).map(|v| (*k, v)))
        .collect();

        for node in ["draw", "osc", "fx", "lfo", "misc", "mod"] {
            if let Some(props) = p.node(node) {
                for (k, v) in props {
                    if let Some(n) = v.num() {
                        if !migrated.iter().any(|m| m.0 == k) {
                            self.set(k, n as f32);
                        }
                    }
                }
            }
            if node == "osc" || node == "misc" {
                for (k, v) in &migrated {
                    let in_node = if *k == "pitchbend_amount" { "misc" } else { "osc" };
                    if in_node == node {
                        self.set(k, *v);
                    }
                }
            }
        }
        if let Some(Var::Str(s)) = p.prop("misc", "patch_name") {
            self.patch_name = s.clone();
        }
        for (id, v) in &p.params {
            if id != "modwheel" && id != "pitchbend" && !migrated.iter().any(|m| m.0 == id) {
                self.set(id, *v);
            }
        }
        let legato = p.prop("misc", "legato").and_then(|v| v.num()).unwrap_or(1.0) as i32;
        self.set_play_mode(match legato + 1 {
            1 => PlayMode::Legato,
            3 => PlayMode::Retrig,
            _ => PlayMode::Poly,
        });
        self.rebuild_draw_tables();
    }

    /// Start smoothed controls at their targets (Odin would glide from the previous patch).
    pub fn snap_smoothing(&mut self) {
        self.osc_vol_smooth = self.osc_vol;
        self.fil_gain_smooth = self.fil_gain;
        self.fil_freq_smooth = self.fil_freq;
        self.master_smooth = self.master;
        self.xy_smooth = self.xy;
        for v in &mut self.voices {
            for o in &mut v.osc {
                o.analog.snap_smoothing();
                o.wavetable.snap_smoothing();
                o.multi.w2d.snap_smoothing();
                o.vector.snap_smoothing();
            }
        }
    }

    pub(crate) fn rebuild_draw_tables(&mut self) {
        let dirty = core::mem::take(&mut self.draw_dirty);
        for o in 0..3 {
            if dirty & (1 << o) != 0 {
                self.draw.set_wavedraw(o, &self.wavedraw[o], false);
            }
            if dirty & (1 << (3 + o)) != 0 {
                self.draw.set_chipdraw(o, &self.chipdraw[o]);
            }
            if dirty & (1 << (6 + o)) != 0 {
                self.draw.set_specdraw(o, &self.specdraw[o]);
            }
        }
    }

    fn set_play_mode(&mut self, m: PlayMode) {
        self.play_mode = m;
        let changed = self.manager.mode != m;
        self.manager.mode = m;
        for v in &mut self.voices {
            v.play_mode = m;
        }
        if changed {
            self.reset_engine();
            self.mono_notes.clear();
        }
    }

    /// Odin `resetAudioEngine`.
    pub fn reset_engine(&mut self) {
        for v in &mut self.voices {
            v.hard_reset();
        }
        let fx = &mut self.fx;
        for s in 0..2 {
            fx.filter3[s].reset();
            fx.flanger[s].reset();
            fx.chorus[s].reset();
        }
        fx.delay.reset();
        fx.phaser.reset();
        self.global_lfo.reset();
        self.global_env.reset();
        self.manager.reset();
    }

    // ------------------------------------------------------------------ parameters

    fn each_voice(&mut self, f: impl Fn(&mut Voice)) {
        for v in &mut self.voices {
            f(v);
        }
    }
    fn each_osc(&mut self, o: usize, f: impl Fn(&mut OscSlot)) {
        for v in &mut self.voices {
            f(&mut v.osc[o]);
        }
    }

    /// Set a parameter or patch property by its Odin id, in Odin's units.
    pub fn set(&mut self, id: &str, v: f32) {
        let b = v > 0.5;
        if let Some((o, key)) = indexed(id, "osc") {
            if o < 3 {
                self.set_osc(o, key, v);
                return;
            }
        }
        if let Some((f, key)) = indexed(id, "fil") {
            if f < 3 {
                self.set_fil(f, key, v);
                return;
            }
        }
        if let Some((e, key)) = indexed(id, "env") {
            self.set_env(e, key, v);
            return;
        }
        if let Some((l, key)) = indexed(id, "lfo") {
            if l < 4 {
                self.set_lfo(l, key, v);
                return;
            }
        }
        if let Some(rest) = id.strip_prefix("step_") {
            if let Some((n, key)) = split_num(rest) {
                if n < 16 {
                    match key {
                        "_on" => self.arp.steps_on[n] = b,
                        "_mod_1" => self.arp.mod_1[n] = v,
                        "_mod_2" => self.arp.mod_2[n] = v,
                        "_transpose" => self.arp.transpose[n] = v as i32,
                        _ => {}
                    }
                }
            }
            return;
        }
        if let Some(row) = id.rfind("_row_").and_then(|i| id[i + 5..].parse::<usize>().ok().map(|r| (r, &id[..i]))) {
            let (r, key) = row;
            if r < crate::modmatrix::ROWS {
                let rw = &mut self.matrix.rows[r];
                match key {
                    "source" => rw.source = v as i32,
                    "dest_1" => rw.set_dest_1(v as i32),
                    "dest_2" => rw.set_dest_2(v as i32),
                    "scale" => rw.scale = v as i32,
                    "amount_0" => rw.amount_1 = v,
                    "amount_1" => rw.amount_2 = v,
                    "amount_2" => rw.scale_amount = v,
                    _ => {}
                }
            }
            return;
        }
        let fx = &mut self.fx;
        match id {
            "amp_pan" => self.each_voice(|vc| vc.amp.pan = v),
            "amp_gain" => self.each_voice(|vc| vc.amp.set_gain_db(v)),
            "amp_velocity" => self.each_voice(|vc| vc.amp.vel_amount = v),
            "dist_drywet" => self.each_voice(|vc| vc.distortion.iter_mut().for_each(|d| d.drywet = v)),
            "dist_boost" => self.each_voice(|vc| vc.distortion.iter_mut().for_each(|d| d.set_threshold(v))),
            "dist_algo" => {
                let a = match v as i32 {
                    2 => DistAlgo::Fold,
                    3 => DistAlgo::Zero,
                    4 => DistAlgo::Sine,
                    5 => DistAlgo::Cube,
                    _ => DistAlgo::Clamp,
                };
                self.each_voice(|vc| vc.distortion.iter_mut().for_each(|d| d.algo = a));
            }
            "dist_on" => self.dist_on = b,
            // Play mode as stored in patches (misc "legato": 0 legato, 1 poly, 2 retrigger).
            "legato" => self.set_play_mode(match v as i32 + 1 {
                1 => PlayMode::Legato,
                3 => PlayMode::Retrig,
                _ => PlayMode::Poly,
            }),
            "glide" => {
                let g = libm::powf(v, 44_800.0 / self.sr);
                self.each_voice(|vc| vc.osc.iter_mut().for_each(|o| o.bases_mut().into_iter().for_each(|b| b.glide = g)));
            }
            "master" => self.master = db_to_gain(v),
            "unison_width" => self.each_voice(|vc| vc.amp.unison_pan_amount = v),
            "unison_detune" => self.each_voice(|vc| vc.set_unison_detune_amount(v)),
            "unison_voices" => self.unison_voices = v as usize,
            "pitchbend_amount" => self.pitchbend_amount = v,
            // Odin never applies the patch's stored BPM (its handler is unreachable); the host tempo
            // (default 120) always drives sync. Keep that behaviour so presets time identically.
            "BPM" => {}
            "xy_x" => self.xy[0] = v,
            "xy_y" => self.xy[1] = v,
            "modwheel" => self.modwheel = v,
            "pitchbend" => self.pitchbend = v,
            // delay
            "delay_time" => {
                self.delay_time_param = v;
                fx.delay.time_control = v;
            }
            "delay_feedback" => fx.delay.feedback = v,
            "delay_hp" => fx.delay.hp_freq = v,
            "delay_ducking" => fx.delay.ducking = v,
            "delay_dry" => fx.delay.dry = v,
            "delay_wet" => fx.delay.wet = v,
            "delay_on" => {
                fx.delay.reset();
                self.delay_on = b;
            }
            "delay_pingpong" => fx.delay.ping_pong = b,
            "delay_sync" => {
                self.delay_sync = b;
                if !b {
                    fx.delay.time_control = self.delay_time_param;
                }
            }
            "delay_synctime_numerator" => fx.delay.sync.num = v + 1.0,
            "delay_synctime_denominator" => fx.delay.sync.den = denominator(v as i32),
            "delay_position" => self.fx_position[0] = v as usize,
            "phaser_position" => self.fx_position[1] = v as usize,
            "flanger_position" => self.fx_position[2] = v as usize,
            "chorus_position" => self.fx_position[3] = v as usize,
            "reverb_position" => self.fx_position[4] = v as usize,
            // reverb
            "rev_delay" => fx.reverb.set_delay(v / 1000.0),
            "reverb_on" => {
                fx.reverb.reset();
                self.reverb_on = b;
            }
            "rev_mid_hall" => fx.reverb.set_rtmid(v),
            "rev_hf_damp" => fx.reverb.set_fdamp(v),
            "rev_eqgain" => fx.reverb.set_eq_gain(v),
            "rev_eqfreq" => fx.reverb.set_eq_freq(v),
            "rev_drywet" => fx.reverb.set_opmix(v),
            // chorus
            "chorus_amount" => fx.chorus.iter_mut().for_each(|c| c.set_amount(v)),
            "chorus_rate" => {
                self.chorus_rate_param = v;
                fx.chorus.iter_mut().for_each(|c| c.set_lfo_freq(v));
            }
            "chorus_feedback" => fx.chorus.iter_mut().for_each(|c| c.feedback = v),
            "chorus_drywet" => fx.chorus.iter_mut().for_each(|c| c.drywet = v),
            "chorus_on" => self.chorus_on = b,
            "chorus_reset" => self.chorus_reset = b,
            "chorus_sync" => {
                self.chorus_sync = b;
                if !b {
                    let r = self.chorus_rate_param;
                    fx.chorus.iter_mut().for_each(|c| c.set_lfo_freq(r));
                }
            }
            "chorus_synctime_numerator" => fx.chorus.iter_mut().for_each(|c| c.sync.num = v + 1.0),
            "chorus_synctime_denominator" => fx.chorus.iter_mut().for_each(|c| c.sync.den = denominator(v as i32)),
            // phaser
            "phaser_mod" => fx.phaser.amount = v,
            "phaser_feedback" => fx.phaser.set_feedback(v),
            "phaser_freq" => fx.phaser.base_freq = v,
            "phaser_rate" => {
                self.phaser_rate_param = v;
                fx.phaser.set_lfo_freq(v);
            }
            "phaser_drywet" => fx.phaser.set_drywet(v),
            "phaser_on" => self.phaser_on = b,
            "phaser_reset" => self.phaser_reset = b,
            "phaser_sync" => {
                self.phaser_sync = b;
                if !b {
                    fx.phaser.set_lfo_freq(self.phaser_rate_param);
                }
            }
            "phaser_synctime_numerator" => fx.phaser.sync.num = v + 1.0,
            "phaser_synctime_denominator" => fx.phaser.sync.den = denominator(v as i32),
            // flanger
            "flanger_amount" => fx.flanger.iter_mut().for_each(|f| f.lfo_amount = v),
            "flanger_rate" => {
                self.flanger_rate_param = v;
                fx.flanger.iter_mut().for_each(|f| f.set_lfo_freq(v));
            }
            "flanger_feedback" => fx.flanger.iter_mut().for_each(|f| f.set_feedback(v)),
            "flanger_drywet" => fx.flanger.iter_mut().for_each(|f| f.drywet = v),
            "flanger_on" => self.flanger_on = b,
            "flanger_reset" => self.flanger_reset = b,
            "flanger_sync" => {
                self.flanger_sync = b;
                if !b {
                    let r = self.flanger_rate_param;
                    fx.flanger.iter_mut().for_each(|f| f.set_lfo_freq(r));
                }
            }
            "flanger_synctime_numerator" => fx.flanger.iter_mut().for_each(|f| f.sync.num = v + 1.0),
            "flanger_synctime_denominator" => fx.flanger.iter_mut().for_each(|f| f.sync.den = denominator(v as i32)),
            // arpeggiator
            "arp_on" => {
                self.arp.reset();
                self.all_notes_off();
                self.arp_on = b;
                self.manager.set_sustain(false);
                self.arp.set_sustain(false, &mut self.rng);
                self.arp_step = -1;
            }
            "arp_one_shot" => self.arp.oneshot = b,
            "arp_synctime_numerator" => self.arp.set_sync_numerator(v + 1.0),
            "arp_synctime_denominator" => self.arp.set_sync_denominator(denominator(v as i32)),
            "arp_octaves" => self.arp.set_octaves(v as i32, &mut self.rng),
            "arp_direction" => self.arp.set_direction(v as i32, &mut self.rng),
            "arp_steps" => self.arp.set_steps(v as i32),
            "arp_gate" => self.arp.set_gate_percent(v as i32),
            _ => {
                // Draw tables: "oscN_wavedraw_values_K" etc. are handled in set_osc.
            }
        }
    }

    fn set_osc(&mut self, o: usize, key: &str, v: f32) {
        let b = v != 0.0;
        if let Some(i) = key.strip_prefix("_wavedraw_values_").and_then(|s| s.parse::<usize>().ok()) {
            if i < WAVEDRAW_STEPS {
                self.wavedraw[o][i] = v;
                self.draw_dirty |= 1 << o;
            }
            return;
        }
        if let Some(i) = key.strip_prefix("_chipdraw_values_").and_then(|s| s.parse::<usize>().ok()) {
            if i < CHIPDRAW_STEPS {
                self.chipdraw[o][i] = v;
                self.draw_dirty |= 1 << (3 + o);
            }
            return;
        }
        if let Some(i) = key.strip_prefix("_specdraw_values_").and_then(|s| s.parse::<usize>().ok()) {
            if i < SPECDRAW_STEPS {
                self.specdraw[o][i] = v;
                self.draw_dirty |= 1 << (6 + o);
            }
            return;
        }
        match key {
            "_oct" => self.each_osc(o, |s| s.bases_mut().into_iter().for_each(|b| b.set_octave(v as i32))),
            "_semi" => self.each_osc(o, |s| s.bases_mut().into_iter().for_each(|b| b.set_semitones(v as i32))),
            "_fine" => self.each_osc(o, |s| s.bases_mut().into_iter().for_each(|b| b.set_cents(v))),
            "_reset" => self.each_osc(o, |s| s.bases_mut().into_iter().for_each(|b| b.reset_active = b_true(v))),
            "_sync" => self.each_osc(o, |s| s.set_sync_enabled(b)),
            "_vol" => self.osc_vol[o] = level_gain(v),
            "_pulsewidth" => self.each_osc(o, |s| s.analog.set_pwm_duty(v)),
            "_drift" => self.each_osc(o, |s| s.analog.drift = v),
            "_position" => self.each_osc(o, |s| s.wavetable.position = v),
            "_detune" => self.each_osc(o, |s| s.multi.set_detune(v)),
            "_multi_position" => self.each_osc(o, |s| s.multi.w2d.position = v),
            "_spread" => self.each_osc(o, |s| s.multi.spread = v),
            "_pos_mod" => self.each_osc(o, |s| s.wavetable.pos_mod_amount = v),
            "_vec_x" => self.each_osc(o, |s| s.vector.x = v),
            "_vec_y" => self.each_osc(o, |s| s.vector.y = v),
            "_chipnoise" => self.each_osc(o, |s| s.chiptune.set_noise(b)),
            "_arp_on" => self.each_osc(o, |s| s.chiptune.arp.enabled = b),
            "_arp_speed" => self.each_osc(o, |s| s.chiptune.arp.freq = v),
            "_step_1" => self.each_osc(o, |s| s.chiptune.arp.semitones[0] = v as i32),
            "_step_2" => self.each_osc(o, |s| s.chiptune.arp.semitones[1] = v as i32),
            "_step_3" => self.each_osc(o, |s| s.chiptune.arp.semitones[2] = v as i32),
            "_step_3_on" => self.each_osc(o, |s| s.chiptune.arp.step_three = b),
            "_fm" => self.each_osc(o, |s| {
                s.fm.amount = v;
                s.pm.amount = v;
            }),
            "_exp_fm" => self.each_osc(o, |s| s.fm.exponential = b),
            "_hp" => self.each_osc(o, |s| s.noise.set_hp(v)),
            "_lp" => self.each_osc(o, |s| s.noise.set_lp(v)),
            "_analog_wave" => self.each_osc(o, |s| s.analog.shape = (v as i32).clamp(0, 3) as usize),
            "_type" => {
                self.each_osc(o, |s| s.bases_mut().into_iter().for_each(|b| b.kill_glide()));
                self.osc_type[o] = v as i32;
            }
            "_wavetable" => {
                let w = (v as i32 - 1).max(0) as usize;
                self.each_osc(o, |s| {
                    s.wavetable.set = w;
                    s.multi.w2d.set = w;
                });
            }
            "_vec_a" | "_vec_b" | "_vec_c" | "_vec_d" => {
                let corner = (key.as_bytes()[5] - b'a') as usize;
                let t = map_vector(v as i32);
                self.each_osc(o, |s| s.vector.tables[corner] = t);
            }
            "_chipwave" => {
                let t = map_chiptune(v as i32);
                self.each_osc(o, |s| s.chiptune.wt.wavetable = t);
            }
            "_carrier_wave" => {
                let t = map_fm(v as i32);
                self.each_osc(o, |s| {
                    s.fm.carrier.wavetable = t;
                    s.pm.carrier.wavetable = t;
                });
            }
            "_modulator_wave" => {
                let t = map_fm(v as i32);
                self.each_osc(o, |s| {
                    s.fm.modulator.wavetable = t;
                    s.pm.modulator.wavetable = t;
                });
            }
            "_mod_source" => self.wt_source_lfo[o] = v as i32 == 10,
            "_carrier_ratio" => self.each_osc(o, |s| {
                s.fm.carrier_ratio = v as i32;
                s.pm.carrier_ratio = v as i32;
            }),
            "_modulator_ratio" => self.each_osc(o, |s| {
                s.fm.modulator_ratio = v as i32;
                s.pm.modulator_ratio = v as i32;
            }),
            _ => {}
        }
    }

    fn set_fil(&mut self, f: usize, key: &str, v: f32) {
        let b = v > 0.5;
        // Odin applies fil3 settings to both stereo instances of the global filter.
        let apply = |s: &mut Self, g: &dyn Fn(&mut FilterSlot)| {
            if f < 2 {
                for vc in &mut s.voices {
                    g(&mut vc.filter[f]);
                }
            } else {
                for fs in &mut s.fx.filter3 {
                    g(fs);
                }
            }
        };
        match key {
            "_kbd" => apply(self, &|s| s.set_kbd(v)),
            "_vel" => apply(self, &|s| s.set_vel(v)),
            "_env" => apply(self, &|s| s.set_env_amount(v)),
            "_gain" => self.fil_gain[f] = level_gain(v),
            "_freq" => self.fil_freq[f] = v,
            "_res" => apply(self, &|s| s.set_res(v)),
            "_saturation" => apply(self, &|s| s.set_saturation(v * 2.0)),
            "_ring_mod_amount" => apply(self, &|s| s.ring.amount = v),
            "_sem_transition" => apply(self, &|s| s.sem.transition = v as f64),
            "_formant_transition" => apply(self, &|s| s.formant.transition = v),
            "_type" => {
                self.fil_type[f] = v as i32;
                apply(self, &|s| s.set_type(v as i32));
            }
            "_comb_polarity" => apply(self, &|s| s.comb.set_positive(v == 0.0)),
            "_vowel_left" | "_vowel_right" => {
                let side = if key == "_vowel_left" { 0 } else { 1 };
                self.vowels[f][side] = v.max(0.0) as usize;
                let [l, r] = self.vowels[f];
                apply(self, &|s| s.formant.set_vowels(l, r));
            }
            "_osc1" | "_osc2" | "_osc3" if f < 2 => {
                self.fil_osc[f][(key.as_bytes()[4] - b'1') as usize] = b;
            }
            "_fil1" if f == 1 => self.fil2_fil1 = b,
            "_to_amp" if f < 2 => self.fil_to_amp[f] = b,
            _ => {}
        }
    }

    fn set_env(&mut self, e: usize, key: &str, v: f32) {
        let apply = |s: &mut Self, g: &dyn Fn(&mut Adsr)| {
            if e < 3 {
                for vc in &mut s.voices {
                    g(&mut vc.env[e]);
                }
            } else if e == 3 {
                g(&mut s.global_env);
            }
        };
        match key {
            "_attack" => apply(self, &|a| a.attack = v as f64),
            "_decay" => apply(self, &|a| a.decay = v as f64),
            "_sustain" => apply(self, &|a| a.sustain = v as f64),
            "_release" => apply(self, &|a| a.release = v as f64),
            "_loop" => apply(self, &|a| a.looping = v > 0.5),
            _ => {}
        }
    }

    fn set_lfo(&mut self, l: usize, key: &str, v: f32) {
        let apply = |s: &mut Self, g: &dyn Fn(&mut Lfo)| {
            if l < 3 {
                for vc in &mut s.voices {
                    g(&mut vc.lfo[l]);
                }
            } else {
                g(&mut s.global_lfo);
            }
        };
        match key {
            "_freq" => {
                self.lfo_param_freq[l] = v;
                apply(self, &|o| o.freq_base = v as f64);
            }
            "_reset" => {
                if l == 3 {
                    self.lfo4_reset = v > 0.5;
                }
                apply(self, &|o| o.reset_active = v > 0.5);
            }
            "_synctime_numerator" => apply(self, &|o| o.set_sync_numerator(v + 1.0)),
            "_synctime_denominator" => apply(self, &|o| o.set_sync_denominator(denominator(v as i32))),
            "_wave" => {
                let w = v as i32;
                apply(self, &|o| {
                    if v < 6.5 {
                        o.shape = w.max(0) as usize;
                        o.sample_hold = false;
                    } else if v > 7.5 {
                        o.shape = (w - 1) as usize;
                        o.sample_hold = false;
                    } else {
                        o.sample_hold = true;
                    }
                });
            }
            "_sync" => {
                self.lfo_sync[l] = v > 0.5;
                if v == 0.0 {
                    let f = self.lfo_param_freq[l];
                    apply(self, &|o| o.freq_base = f as f64);
                }
            }
            _ => {}
        }
    }

    /// Set a drawn wave from the UI (values are Odin's -1..1 draw values).
    pub fn set_wavedraw(&mut self, osc: usize, values: &[f32; WAVEDRAW_STEPS]) {
        let osc = osc.min(2);
        self.wavedraw[osc] = *values;
        self.draw_dirty |= 1 << osc;
        self.rebuild_draw_tables();
    }

    // ------------------------------------------------------------------ MIDI

    pub fn handle_midi(&mut self, e: MidiEvent) {
        match e {
            MidiEvent::NoteOn { note, velocity } if velocity > 0 => {
                if self.arp_on {
                    self.arp.midi_note_on(note as i32, velocity as i32, &mut self.rng);
                } else {
                    self.note_on(note as i32, velocity as i32, 0.0, 0.0, true);
                }
            }
            MidiEvent::NoteOn { note, .. } | MidiEvent::NoteOff { note } => {
                if self.arp_on {
                    self.arp.midi_note_off(note as i32, &mut self.rng);
                } else {
                    self.note_off(note as i32);
                }
            }
            MidiEvent::AllNotesOff => self.all_notes_off(),
            MidiEvent::PitchWheel(v) => self.pitchbend = (v as f32 - 8192.0) / 8192.0,
            MidiEvent::ModWheel(v) => self.modwheel = v as f32 / 128.0,
            MidiEvent::Breath(v) => self.breath = v as f32 / 127.0,
            MidiEvent::Sustain(true) => {
                if self.arp_on {
                    self.arp.set_sustain(true, &mut self.rng);
                } else {
                    self.manager.set_sustain(true);
                }
            }
            MidiEvent::Sustain(false) => {
                self.manager.set_sustain(false);
                for v in 0..VOICES {
                    if self.manager.on_kill_list(v) {
                        let d = self.vdest[v];
                        self.voices[v].start_release(&d);
                    }
                }
                self.arp.set_sustain(false, &mut self.rng);
                self.manager.clear_kill_list();
                self.check_end_global_env();
            }
            MidiEvent::PolyAftertouch { note, value } => {
                for v in &mut self.voices {
                    if v.midi_key == note as i32 {
                        v.aftertouch_src = value as f32 / 127.0;
                    }
                }
            }
            MidiEvent::ChannelPressure(v) => self.channel_pressure = v as f32 / 127.0,
            MidiEvent::SoftPedal(on) => self.soft_pedal = if on { 1.0 } else { 0.0 },
        }
    }

    /// Odin `midiNoteOn`.
    fn note_on(&mut self, note: i32, vel: i32, arp_mod_1: f32, arp_mod_2: f32, add_to_mono: bool) {
        let tuned = self.tuning_hz.get(note as usize).copied().unwrap_or(0.0);
        if tuned < 0.0 {
            return;
        }
        if self.play_mode != PlayMode::Poly && add_to_mono {
            self.mono_notes.push((note, vel));
        }
        if self.play_mode != PlayMode::Retrig {
            self.global_env.restart_legato();
        } else {
            self.global_env.restart_retrig();
        }
        if self.lfo4_reset {
            self.global_lfo.voice_start(&mut self.rng);
        }
        if self.phaser_reset {
            self.fx.phaser.reset_lfo();
        }
        if self.flanger_reset {
            self.fx.flanger.iter_mut().for_each(|f| f.reset_lfo());
        }
        if self.chorus_reset {
            self.fx.chorus.iter_mut().for_each(|c| c.reset_lfo());
        }
        let unison = match self.unison_voices {
            1 | 2 | 3 | 4 | 6 | 12 => self.unison_voices,
            _ => 1,
        };
        let (pans, shuffle, gain) = unison_layout(unison);
        let (picked, count) = self.manager.get_voices(note, unison, &mut self.voices);
        if self.last_note == -1 {
            self.last_note = note;
        }
        let previous = self.tuning_hz.get(self.last_note as usize).copied().unwrap_or(0.0);
        // Subtle per-voice analog stereo spread & component pitch variance when unison == 1
        // so polyphonic chords bloom in 3D stereo instead of collapsing dead-center mono.
        const POLY_PAN_SPREAD: [f32; 8] = [-0.38, 0.38, -0.26, 0.26, -0.46, 0.46, -0.18, 0.18];
        const POLY_SLOP_DETUNE: [f32; 8] = [-0.03, 0.025, -0.018, 0.032, -0.024, 0.016, -0.028, 0.022];
        for (k, &v) in picked[..count].iter().enumerate() {
            let (pan, detune) = if unison == 1 {
                (POLY_PAN_SPREAD[v & 7], POLY_SLOP_DETUNE[v & 7])
            } else {
                (pans[k], pans[shuffle[k]])
            };
            self.voices[v].start(note, vel, self.last_note, pan, detune, gain, unison > 1, arp_mod_1, arp_mod_2, &mut self.rng);
            if tuned > 0.0 || previous > 0.0 {
                self.voices[v].set_glide_frequencies(
                    if previous > 0.0 { previous } else { midi_to_freq(self.last_note) },
                    if tuned > 0.0 { tuned } else { midi_to_freq(note) },
                );
            }
            self.voices[v].amp.set_midi_velocity(vel);
            self.matrix.most_recent_voice = v;
        }
        self.last_note = note;
        // Odin passes the raw note (not note - 21) to the stereo filter.
        for f in &mut self.fx.filter3 {
            f.set_midi(note, vel);
        }
    }

    /// Odin `midiNoteOff`.
    fn note_off(&mut self, note: i32) {
        if self.play_mode != PlayMode::Poly {
            if let Some(i) = self.mono_notes.iter().position(|n| n.0 == note) {
                let most_recent = self.mono_notes.last().map(|n| n.0) == Some(note);
                self.mono_notes.remove(i);
                if most_recent {
                    if let Some(&(n, v)) = self.mono_notes.last() {
                        self.note_on(n, v, 0.0, 0.0, false);
                    }
                }
            }
        }
        if !self.manager.sustain() {
            for v in 0..VOICES {
                let d = self.vdest[v];
                self.voices[v].key_up(note, &d);
            }
        } else {
            for v in 0..VOICES {
                if self.voices[v].midi_key == note {
                    self.manager.add_to_kill_list(v, note);
                }
            }
        }
        self.check_end_global_env();
    }

    fn check_end_global_env(&mut self) {
        if self.voices.iter().any(|v| v.active && v.env[0].is_before_release()) {
            return;
        }
        let m = self.gdest.global_env;
        self.global_env.start_release(&m);
    }

    pub fn all_notes_off(&mut self) {
        for v in 0..VOICES {
            let d = self.vdest[v];
            self.voices[v].start_release(&d);
        }
        self.arp.end_playing_notes();
    }

    // ------------------------------------------------------------------ audio

    fn set_bpm_all(&mut self) {
        let bpm = self.bpm;
        for v in &mut self.voices {
            for l in 0..3 {
                if self.lfo_sync[l] {
                    v.lfo[l].set_freq_bpm(bpm);
                }
            }
        }
        let fx = &mut self.fx;
        if self.delay_sync {
            fx.delay.set_freq_bpm(bpm);
        }
        if self.phaser_sync {
            fx.phaser.set_freq_bpm(bpm);
        }
        if self.flanger_sync {
            fx.flanger.iter_mut().for_each(|f| f.set_freq_bpm(bpm));
        }
        if self.chorus_sync {
            fx.chorus.iter_mut().for_each(|c| c.set_freq_bpm(bpm));
        }
        if self.lfo_sync[3] {
            self.global_lfo.set_freq_bpm(bpm);
        }
        self.arp.set_bpm(bpm);
    }

    /// Set the host tempo (Odin follows the host BPM).
    pub fn set_bpm(&mut self, bpm: f32) {
        if bpm > 0.0 {
            self.bpm = bpm;
        }
    }

    /// Render a block with no MIDI.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.process(left, right, &[]);
    }

    /// Odin `processBlock`. `events` are (sample offset, event), sorted by offset.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], events: &[(usize, MidiEvent)]) {
        self.rebuild_draw_tables();
        self.set_bpm_all();
        let n = left.len().min(right.len());
        let mut ev = 0;
        for i in 0..n {
            if self.arp_on {
                let speed = self.gdest.arp_speed;
                let (note, step) = self.arp.note_on(speed, &mut self.rng);
                self.arp_step = step;
                if let Some((k, v, m1, m2)) = note {
                    self.note_on(k, v, m1, m2, true);
                }
                let mut offs = core::mem::take(&mut self.scratch_offs);
                offs.clear();
                self.arp.note_offs(self.gdest.arp_gate, &mut offs);
                for &k in &offs {
                    self.note_off(k);
                }
                self.scratch_offs = offs;
            }

            for k in 0..3 {
                self.osc_vol_smooth[k] = self.osc_vol_smooth[k] * GAIN_SMOOTHING + (1.0 - GAIN_SMOOTHING) * self.osc_vol[k];
                self.fil_gain_smooth[k] = self.fil_gain_smooth[k] * GAIN_SMOOTHING + (1.0 - GAIN_SMOOTHING) * self.fil_gain[k];
                self.fil_freq_smooth[k] =
                    self.fil_freq_smooth[k] * FILTER_FREQ_SMOOTHING + (1.0 - FILTER_FREQ_SMOOTHING) * self.fil_freq[k];
            }
            self.pitchbend_smooth = self.pitchbend_smooth * PITCHBEND_SMOOTHING + (1.0 - PITCHBEND_SMOOTHING) * self.pitchbend;
            let pitchbend_applied = self.pitchbend_smooth * self.pitchbend_amount;
            self.modwheel_smooth = self.modwheel_smooth * PITCHBEND_SMOOTHING + (1.0 - PITCHBEND_SMOOTHING) * self.modwheel;
            let mut xy_modded = [0.0; 2];
            for a in 0..2 {
                self.xy_smooth[a] = self.xy_smooth[a] * PAD_SMOOTHING + (1.0 - PAD_SMOOTHING) * self.xy[a];
                let m = if a == 0 { self.gdest.xy_x } else { self.gdest.xy_y };
                xy_modded[a] = if m != 0.0 { (self.xy_smooth[a] + m).clamp(0.0, 1.0) } else { self.xy_smooth[a] };
            }
            self.master_smooth = self.master_smooth * GAIN_SMOOTHING + (1.0 - GAIN_SMOOTHING) * self.master;

            while ev < events.len() && events[ev].0 <= i {
                self.handle_midi(events[ev].1);
                ev += 1;
            }

            self.gsrc.x = xy_modded[0];
            self.gsrc.y = xy_modded[1];
            self.gsrc.modwheel = self.modwheel_smooth;
            self.gsrc.pitchwheel = self.pitchbend_smooth;
            self.gsrc.breath = self.breath;
            self.gsrc.channel_pressure = self.channel_pressure;
            self.gsrc.sustain = self.manager.sustain_float;
            self.gsrc.soft_pedal = self.soft_pedal;
            self.matrix.apply(&self.voices, &self.gsrc, &mut self.vdest, &mut self.gdest);

            let (ge, _) = self.global_env.tick(&self.gdest.global_env);
            self.gsrc.global_adsr = ge;
            self.global_lfo.update(self.gdest.global_lfo_freq);
            let tables = Tables { bank: &self.bank, draw: &self.draw };
            self.gsrc.global_lfo = self.global_lfo.tick(&tables, &self.lfo_bank, &mut self.rng);

            let ctx = VoiceCtx {
                osc_type: self.osc_type,
                fil_type: [self.fil_type[0], self.fil_type[1]],
                osc_vol: self.osc_vol_smooth,
                fil_gain: [self.fil_gain_smooth[0], self.fil_gain_smooth[1]],
                fil_freq: [self.fil_freq_smooth[0], self.fil_freq_smooth[1]],
                fil_osc: self.fil_osc,
                fil2_fil1: self.fil2_fil1,
                fil_to_amp: self.fil_to_amp,
                wt_source_lfo: self.wt_source_lfo,
                pitchbend: pitchbend_applied,
                glide_mod: self.gdest.glide,
                dist_on: self.dist_on,
            };
            let mut st = [0.0f32; 2];
            for v in 0..VOICES {
                let voice = &mut self.voices[v];
                if !voice.active {
                    voice.osc_out = [0.0; 3];
                    voice.fil_out = [0.0; 2];
                    continue;
                }
                let (out, ended) = voice.render(&tables, &self.lfo_bank, &mut self.rng, &ctx, &self.vdest[v]);
                if ended {
                    voice.active = false;
                    self.manager.free(v);
                }
                st[0] += out[0];
                st[1] += out[1];
            }

            // Filter 3 (stereo, after the voices).
            let env_value = self.voices[self.manager.newest()].adsr_out[1];
            let ft = self.fil_type[2];
            for (ch, s) in st.iter_mut().enumerate() {
                let f3 = &mut self.fx.filter3[ch];
                f3.set_env_value(env_value);
                if ft != FIL_NONE {
                    let y = f3.process(&tables, ft, self.fil_freq_smooth[2], *s, &self.gdest.filter3);
                    *s = y * vol_mod(self.fil_gain_smooth[2], self.gdest.filter3.gain);
                }
            }

            let g = &self.gdest;
            for slot in 0..5 {
                let fx = &mut self.fx;
                if self.fx_position[0] == slot {
                    if self.delay_on {
                        let m = DelayMods { time: g.delay_time, feedback: g.delay_feedback, dry: g.delay_dry, wet: g.delay_wet, hp_freq: g.delay_hp };
                        let (l, r) = fx.delay.tick(st[0], st[1], &m);
                        st = [l, r];
                    }
                } else if self.fx_position[1] == slot {
                    if self.phaser_on {
                        let m = ModFxMods { freq: g.phaser_rate, amount: g.phaser_amount, drywet: g.phaser_drywet, feedback: g.phaser_feedback, base_freq: g.phaser_freq };
                        st[0] = fx.phaser.tick(0, st[0], &m);
                        st[1] = fx.phaser.tick(1, st[1], &m);
                    }
                } else if self.fx_position[2] == slot {
                    if self.flanger_on {
                        let m = ModFxMods { freq: g.flanger_freq, amount: g.flanger_amount, drywet: g.flanger_drywet, feedback: g.flanger_feedback, base_freq: 0.0 };
                        st[0] = fx.flanger[0].tick(st[0], &m);
                        st[1] = fx.flanger[1].tick(st[1], &m);
                    }
                } else if self.fx_position[3] == slot {
                    if self.chorus_on {
                        let m = ModFxMods { freq: g.chorus_freq, amount: g.chorus_amount, drywet: g.chorus_drywet, feedback: g.chorus_feedback, base_freq: 0.0 };
                        st[0] = fx.chorus[0].tick(st[0], &m);
                        st[1] = fx.chorus[1].tick(st[1], &m);
                    }
                } else if self.fx_position[4] == slot && self.reverb_on {
                    fx.reverb.process(&mut st);
                }
            }

            // Calibrated out-of-the-box punch trim (+4.5 dB), subtle M/S stereo width (+18% side),
            // DC blocker, and transparent analog soft-clip ceiling (strictly <= 0.99).
            const MASTER_PUNCH_TRIM: f32 = 1.68;
            const MASTER_SIDE_WIDTH: f32 = 1.18;
            let mid = 0.5 * (st[0] + st[1]);
            let side = 0.5 * (st[0] - st[1]) * MASTER_SIDE_WIDTH;
            st[0] = mid + side;
            st[1] = mid - side;
            let dc_r = 1.0 - (62.831_852 / self.sr.max(8000.0)).min(0.05);
            let master = vol_mod(self.master_smooth, g.master) * MASTER_PUNCH_TRIM;
            for ch in 0..2 {
                let raw = st[ch] * master;
                let y_dc = raw - self.out_dc_x[ch] + dc_r * self.out_dc_y[ch];
                self.out_dc_x[ch] = raw;
                self.out_dc_y[ch] = if y_dc.abs() < 1e-24 { 0.0 } else { y_dc };
                let a = y_dc.abs();
                let out = if a <= 0.78 {
                    y_dc
                } else {
                    let knee = 0.21;
                    y_dc.signum() * (0.78 + knee * libm::tanhf((a - 0.78) / knee))
                };
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
        }
        while ev < events.len() {
            self.handle_midi(events[ev].1);
            ev += 1;
        }
    }

    /// Number of voices currently sounding.
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    #[cfg(feature = "symp")]
    pub(crate) fn draw_point(&self, oscillator: usize, index: usize) -> f32 {
        if index < WAVEDRAW_STEPS {
            self.wavedraw[oscillator][index]
        } else if index < WAVEDRAW_STEPS + CHIPDRAW_STEPS {
            self.chipdraw[oscillator][index - WAVEDRAW_STEPS]
        } else {
            self.specdraw[oscillator][index - WAVEDRAW_STEPS - CHIPDRAW_STEPS]
        }
    }

    #[cfg(feature = "symp")]
    pub(crate) fn set_draw_point(&mut self, oscillator: usize, index: usize, value: f32) {
        let (point, table) = if index < WAVEDRAW_STEPS {
            (&mut self.wavedraw[oscillator][index], oscillator)
        } else if index < WAVEDRAW_STEPS + CHIPDRAW_STEPS {
            (&mut self.chipdraw[oscillator][index - WAVEDRAW_STEPS], 3 + oscillator)
        } else {
            (&mut self.specdraw[oscillator][index - WAVEDRAW_STEPS - CHIPDRAW_STEPS], 6 + oscillator)
        };
        if *point != value {
            *point = value;
            self.draw_dirty |= 1 << table;
        }
    }
}

fn b_true(v: f32) -> bool {
    v != 0.0
}

/// "osc2_semi" with prefix "osc" -> (1, "_semi").
fn indexed<'a>(id: &'a str, prefix: &str) -> Option<(usize, &'a str)> {
    let rest = id.strip_prefix(prefix)?;
    let (n, key) = split_num(rest)?;
    Some((n.checked_sub(1)?, key))
}

fn split_num(s: &str) -> Option<(usize, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit())?;
    if end == 0 {
        return None;
    }
    Some((s[..end].parse().ok()?, &s[end..]))
}

fn default_wavedraw() -> [f32; WAVEDRAW_STEPS] {
    let mut v = [0.0; WAVEDRAW_STEPS];
    for (i, x) in v.iter_mut().enumerate() {
        *x = (libm::sin(2.0 * core::f64::consts::PI * i as f64 / WAVEDRAW_STEPS as f64) * 0.9) as f32;
    }
    v
}
fn default_chipdraw() -> [f32; CHIPDRAW_STEPS] {
    let mut v = [0.0; CHIPDRAW_STEPS];
    for (i, x) in v.iter_mut().enumerate() {
        *x = if i < CHIPDRAW_STEPS / 2 { 0.875 } else { -0.875 };
    }
    v
}
fn default_specdraw() -> [f32; SPECDRAW_STEPS] {
    let mut v = [0.0; SPECDRAW_STEPS];
    v[0] = 1.0;
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::FACTORY;
    use alloc::vec;

    #[test]
    fn keyboard_tuning_reaches_oscillators_and_disables_unmapped_keys() {
        let mut synth = Freyja::new(48_000.0);
        synth.tuning_hz[60] = 257.0;
        synth.tuning_hz[61] = -1.0;
        synth.handle_midi(MidiEvent::NoteOn { note: 61, velocity: 100 });
        assert_eq!(synth.active_voices(), 0);
        synth.handle_midi(MidiEvent::NoteOn { note: 60, velocity: 100 });
        let voice = synth.voices.iter().find(|voice| voice.active).unwrap();
        assert_eq!(voice.osc[0].analog.wt.base.freq_glide_target, 257.0);
    }

    #[test]
    fn factory_presets_punch_loudness_stereo_and_bounds() {
        let sr = 48_000.0_f32;
        let bank = Arc::new(WtBank::new(sr));
        let stride = (FACTORY.len() / 16).max(1);
        let n_hold = 24_000usize; // 500 ms chord hold
        let n_rel = 12_000usize;  // 250 ms release
        let total = n_hold + n_rel;

        let mut rms_list = Vec::new();
        let mut crest_list = Vec::new();
        let mut width_list = Vec::new();
        let mut max_peak_all = 0.0_f32;

        for idx in (0..FACTORY.len()).step_by(stride).take(16) {
            let (cat, name, bytes) = FACTORY[idx];
            let mut synth = Freyja::with_bank(Arc::clone(&bank), sr);
            assert!(synth.load_odin(bytes), "failed to load preset {cat}/{name}");

            let mut l = vec![0.0_f32; total];
            let mut r = vec![0.0_f32; total];
            let events = [
                (0, MidiEvent::NoteOn { note: 48, velocity: 112 }),
                (0, MidiEvent::NoteOn { note: 55, velocity: 108 }),
                (0, MidiEvent::NoteOn { note: 60, velocity: 110 }),
                (n_hold, MidiEvent::NoteOff { note: 48 }),
                (n_hold, MidiEvent::NoteOff { note: 55 }),
                (n_hold, MidiEvent::NoteOff { note: 60 }),
            ];
            synth.process(&mut l, &mut r, &events);

            assert!(l.iter().all(|x| x.is_finite()), "{name}: non-finite L");
            assert!(r.iter().all(|x| x.is_finite()), "{name}: non-finite R");

            let mut sum_sq = 0.0_f64;
            let mut mid_sq = 0.0_f64;
            let mut side_sq = 0.0_f64;
            let mut peak = 0.0_f32;
            for i in 0..total {
                let sl = l[i];
                let sr_v = r[i];
                peak = peak.max(sl.abs()).max(sr_v.abs());
                sum_sq += 0.5 * ((sl as f64) * (sl as f64) + (sr_v as f64) * (sr_v as f64));
                let m = 0.5 * (sl as f64 + sr_v as f64);
                let s = 0.5 * (sl as f64 - sr_v as f64);
                mid_sq += m * m;
                side_sq += s * s;
            }
            max_peak_all = max_peak_all.max(peak);
            let rms = libm::sqrt(sum_sq / total as f64) as f32;
            let rms_db = 20.0 * libm::log10f(rms.max(1e-9));
            let peak_db = 20.0 * libm::log10f(peak.max(1e-9));
            let crest_db = peak_db - rms_db;
            let width = (libm::sqrt(side_sq) / libm::sqrt(mid_sq).max(1e-9)) as f32;
            rms_list.push(rms_db);
            crest_list.push(crest_db);
            width_list.push(width);
        }

        rms_list.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median_rms = rms_list[rms_list.len() / 2];
        let mean_crest: f32 = crest_list.iter().sum::<f32>() / crest_list.len() as f32;
        let mean_width: f32 = width_list.iter().sum::<f32>() / width_list.len() as f32;
        #[cfg(feature = "std")]
        std::eprintln!(
            "[symp-freyja 16-preset audit] median_rms={median_rms:+.2} dBFS, mean_crest={mean_crest:.2} dB, mean_stereo_width={mean_width:.3}, max_peak={max_peak_all:.4}"
        );
        assert!(
            max_peak_all <= 1.0,
            "output exceeded 1.0 ceiling: max_peak={max_peak_all:.4}"
        );
        assert!(
            (-18.0..=-11.5).contains(&median_rms),
            "expected punchy median RMS in -18..-11.5 dBFS, got {median_rms:+.2} dBFS"
        );
        assert!(
            mean_width > 0.42,
            "expected improved stereo width > 0.42, got {mean_width:.3}"
        );
    }
}
