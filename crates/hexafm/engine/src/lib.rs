// SPDX-License-Identifier: GPL-3.0-or-later
//! # SYMP HexaFM
//!
//! A pure-Rust port of the Dexed six-operator FM synthesizer engine.
//!
//! Dexed is Copyright 2013-2026 Pascal Gauthier and contributors (GPL-3,
//! <https://github.com/asb2m10/dexed>). Its synthesis core is the Music Synthesizer for Android
//! (MSFA), Copyright 2012-2016 Google Inc. (Apache-2.0); portamento by Jean Pierre Cimalando
//! (Apache-2.0); output filter from OB-Xd by Filatov Vadim (GPL-3). This port keeps their
//! fixed-point arithmetic so DX7 cartridges render the way they do in Dexed, and is released
//! under GPL-3.0-or-later as part of Project SYMP.
//!
//! The engine is `no_std` + `alloc`, allocation-free in [`SympInstrument::process`], and renders in
//! 64-sample blocks exactly like Dexed (events are applied on block boundaries).

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod cart;
pub mod core;
pub mod env;
pub mod fx;
pub mod lfo;
pub mod note;
pub mod params;
pub mod pitchenv;
pub mod presets;
pub mod tables;

use alloc::boxed::Box;

pub use crate::cart::{Voice, INIT_VOICE};
pub use crate::core::EngineKind;
use crate::fx::OutputFx;
use crate::lfo::Lfo;
pub use crate::note::{Controllers, VoiceStatus};
use crate::note::Dx7Note;
use crate::tables::{SrCtx, Tables, N};
use symp_model::{ParamSpec, PresetMeta, SympEvent, SympEventKind, SympInstrument};

pub const MAX_VOICES: usize = 16;
pub const PRESET_COUNT: usize = presets::BANK_COUNT * 32;

/// Parameter ids outside the raw voice bytes (`0..=144`).
pub mod pid {
    pub const OP_ON: u32 = 200; // 200..=205 = OP1..OP6
    pub const OUTPUT: u32 = 300;
    pub const CUTOFF: u32 = 301;
    pub const RESO: u32 = 302;
    pub const ENGINE: u32 = 303;
    pub const MONO: u32 = 304;
    pub const PB_UP: u32 = 305;
    pub const PB_DOWN: u32 = 306;
    pub const PB_STEP: u32 = 307;
    pub const WHEEL: u32 = 308; // range, pitch, amp, eg
    pub const AT: u32 = 312;
    pub const BREATH: u32 = 316;
    pub const FOOT: u32 = 320;
    pub const PORTA: u32 = 324;
    pub const PORTA_TIME: u32 = 325;
    pub const GLISS: u32 = 326;
    pub const MASTER_TUNE: u32 = 327;
    pub const VEL_NORM: u32 = 328;
}

#[derive(Clone, Copy, Default)]
struct VoiceSlot {
    note: Dx7Note,
    midi_note: i32,
    velocity: i32,
    keydown: bool,
    sustained: bool,
    live: bool,
    keydown_seq: i32,
}

pub struct HexaFm {
    volume: symp_model::channel_volume::ChannelVolume,
    t: Box<Tables>,
    ctx: Box<SrCtx>,
    voices: Box<[VoiceSlot; MAX_VOICES]>,
    patch: Voice,
    lfo: Lfo,
    ctl: Controllers,
    fx: OutputFx,
    kind: EngineKind,
    mono: bool,
    pb_up: i32,
    pb_down: i32,
    pb_step: i32,
    pitch_cc: i32,
    master_tune: f32,
    vel_norm: bool,
    current_note: usize,
    last_active: usize,
    next_seq: i32,
    sustain: bool,
    bufs: Box<core::Buses>,
    block: [f32; N],
    block_pos: usize,
    preset: usize,
    peak: f32,
}

impl HexaFm {
    pub fn new(sample_rate: f32) -> Self {
        let ctx = Box::new(SrCtx::new(sample_rate as f64));
        let mut s = HexaFm {
            volume: symp_model::channel_volume::ChannelVolume::new(sample_rate),
            t: Box::new(Tables::new()),
            fx: OutputFx::new(ctx.sample_rate as f32),
            ctx,
            voices: Box::new([VoiceSlot { midi_note: -1, keydown_seq: -1, ..Default::default() }; MAX_VOICES]),
            patch: INIT_VOICE,
            lfo: Lfo::default(),
            ctl: Controllers::default(),
            kind: EngineKind::Modern,
            mono: false,
            pb_up: 2,
            pb_down: 2,
            pb_step: 0,
            pitch_cc: 0x2000,
            master_tune: 0.0,
            vel_norm: false,
            current_note: 0,
            last_active: 0,
            next_seq: 0,
            sustain: false,
            bufs: Box::new([[0; N]; 3]),
            block: [0.0; N],
            block_pos: N,
            preset: 0,
            peak: 0.0,
        };
        s.lfo.reset(&s.patch[137..143], &s.ctx);
        s.load_preset(0);
        s
    }

    // ---------------------------------------------------------------- voice data

    pub fn voice(&self) -> &Voice {
        &self.patch
    }

    pub fn voice_name(&self) -> &str {
        cart::name_of(&self.patch)
    }

    /// Replace the edit buffer (e.g. a voice from a user cartridge). RT-safe.
    pub fn set_voice(&mut self, v: &Voice) {
        self.patch = *v;
        if self.patch[155] & 0x3F == 0 {
            self.patch[155] = 0x3F;
        }
        self.lfo.reset(&self.patch[137..143], &self.ctx);
        self.refresh_voices();
    }

    pub fn current_preset(&self) -> usize {
        self.preset
    }

    pub fn factory_voice(index: usize) -> Voice {
        let i = index.min(PRESET_COUNT - 1);
        let bank = presets::BANKS[i / 32];
        let off = 6 + (i % 32) * 128;
        cart::unpack(&bank[off..off + 128])
    }

    pub fn engine_kind(&self) -> EngineKind {
        self.kind
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.live && v.note.is_playing()).count()
    }

    /// Envelope stage / amplitude snapshot of the most recently triggered voice.
    pub fn voice_status(&self) -> VoiceStatus {
        self.voices[self.last_active].note.status(&self.t)
    }

    /// Peak of the last rendered blocks (decays), for meters.
    pub fn peak(&self) -> f32 {
        self.peak
    }

    // ---------------------------------------------------------------- notes

    pub fn note_on(&mut self, pitch: u8, velo: u8) {
        if velo == 0 {
            self.note_off(pitch);
            return;
        }
        let pitch = (pitch as i32 + self.patch[144] as i32 - 24).clamp(0, 127);
        let velo = if self.vel_norm { (velo as f32 * 0.787_401_5) as i32 } else { velo as i32 };

        let mut trigger_lfo = true;
        let mut best = self.current_note;
        let mut best_score = -1;
        let mut n = self.current_note;
        for _ in 0..MAX_VOICES {
            let v = &self.voices[n];
            if v.keydown {
                trigger_lfo = false;
            }
            let mut score = 0;
            if !v.note.is_playing() {
                score += 4;
            }
            if !v.keydown {
                score += 2;
            }
            if v.midi_note == pitch {
                score += 1;
            }
            if score > best_score || (score == best_score && v.keydown_seq < self.voices[best].keydown_seq) {
                best = n;
                best_score = score;
            }
            n = (n + 1) % MAX_VOICES;
        }
        if trigger_lfo {
            self.lfo.keydown();
        }
        let note = best;
        self.current_note = (note + 1) % MAX_VOICES;
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        let sustain = self.sustain;
        let osc_sync = self.patch[136] != 0;
        let porta = self.ctl.portamento_enable && self.ctl.portamento_cc > 0 && self.voices[self.last_active].midi_note != -1;
        let src = self.voices[self.last_active].note;
        {
            let v = &mut self.voices[note];
            v.midi_note = pitch;
            v.velocity = velo;
            v.sustained = sustain;
            v.keydown = true;
            v.keydown_seq = seq;
            let steal = v.note.is_playing();
            v.note.init(&self.patch, pitch, velo, &self.ctx);
            if osc_sync && !steal {
                v.note.osc_sync();
            }
            if porta {
                v.note.init_portamento(&src);
            }
        }
        if self.mono {
            for i in 0..MAX_VOICES {
                if self.voices[i].live {
                    if !self.voices[i].keydown {
                        self.voices[i].live = false;
                        let s = self.voices[i].note;
                        self.voices[note].note.transfer_signal(&s);
                        break;
                    }
                    if self.voices[i].midi_note > pitch {
                        self.voices[i].live = false;
                        let s = self.voices[i].note;
                        self.voices[note].note.transfer_state(&s);
                        break;
                    }
                    return;
                }
            }
        } else if !osc_sync {
            for i in 0..MAX_VOICES {
                if i != note && self.voices[i].note.is_playing() && self.voices[i].midi_note == pitch {
                    let s = self.voices[i].note;
                    self.voices[note].note.transfer_phase(&s);
                    break;
                }
            }
        }
        self.voices[note].live = true;
        self.last_active = note;
    }

    pub fn note_off(&mut self, pitch: u8) {
        let pitch = (pitch as i32 + self.patch[144] as i32 - 24).clamp(0, 127);
        let Some(note) = (0..MAX_VOICES).find(|&n| self.voices[n].midi_note == pitch && self.voices[n].keydown) else {
            return;
        };
        self.voices[note].keydown = false;
        if self.mono {
            let mut high = -1;
            let mut target = 0;
            for i in 0..MAX_VOICES {
                if self.voices[i].keydown && self.voices[i].midi_note > high {
                    target = i;
                    high = self.voices[i].midi_note;
                }
            }
            if high != -1 && self.voices[note].live {
                self.voices[note].live = false;
                self.voices[target].live = true;
                let s = self.voices[note].note;
                self.voices[target].note.transfer_state(&s);
            }
        }
        if self.sustain {
            self.voices[note].sustained = true;
        } else {
            self.voices[note].note.keyup();
        }
    }

    pub fn set_sustain(&mut self, on: bool) {
        if self.sustain == on {
            return;
        }
        self.sustain = on;
        if !on {
            for v in self.voices.iter_mut() {
                if v.sustained && !v.keydown {
                    v.note.keyup();
                    v.sustained = false;
                }
            }
        }
    }

    pub fn panic(&mut self) {
        for v in self.voices.iter_mut() {
            v.midi_note = -1;
            v.keydown = false;
            v.live = false;
            v.note.osc_sync();
        }
    }

    /// Normalised pitch wheel, -1..=1.
    pub fn set_pitch_wheel(&mut self, norm: f32) {
        self.pitch_cc = (0x2000 as f32 + norm.clamp(-1.0, 1.0) * 8191.0) as i32;
        self.update_bend();
    }

    fn update_bend(&mut self) {
        let mut pb = self.pitch_cc - 0x2000;
        if pb != 0 {
            if self.pb_step == 0 {
                let range = if pb >= 0 { self.pb_up } else { self.pb_down };
                pb = (((pb << 11) as f32 * range as f32) as f64 / 12.0) as i32;
            } else {
                let stp = 12 / self.pb_step;
                pb = pb * stp / 8191;
                pb = (pb * (8191 / stp)) << 11;
            }
        }
        self.ctl.bend = pb;
    }

    pub fn control_change(&mut self, cc: u8, value: u8) {
        let v = value.min(127) as i32;
        match cc {
            1 => {
                self.ctl.modwheel_cc = v;
                self.ctl.refresh();
            }
            2 => {
                self.ctl.breath_cc = v;
                self.ctl.refresh();
            }
            4 => {
                self.ctl.foot_cc = v;
                self.ctl.refresh();
            }
            5 => self.ctl.portamento_cc = v,
            7 => self.volume.set(v as f32 / 127.0),
            64 => self.set_sustain(v > 63),
            65 => self.ctl.portamento_enable = v > 63,
            120 | 123 => {
                if cc == 120 {
                    self.panic();
                } else {
                    for i in 0..MAX_VOICES {
                        if self.voices[i].keydown {
                            self.voices[i].keydown = false;
                            self.voices[i].note.keyup();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub fn aftertouch(&mut self, v: u8) {
        self.ctl.aftertouch_cc = v.min(127) as i32;
        self.ctl.refresh();
    }

    // ---------------------------------------------------------------- render

    /// Dexed `refreshVoice`: push an edited voice into the sounding notes.
    fn refresh_voices(&mut self) {
        for v in self.voices.iter_mut() {
            if v.live && v.note.is_playing() {
                v.note.update(&self.patch, v.midi_note, v.velocity);
            }
        }
    }

    fn render_block(&mut self) {
        let mut sum = [0f32; N];
        let lfo_val = self.lfo.getsample(&self.t);
        let lfo_delay = self.lfo.getdelay();
        for v in self.voices.iter_mut() {
            if !v.live || !v.note.is_playing() {
                continue;
            }
            self.bufs[0] = [0; N];
            v.note.compute(self.kind, &self.t, &self.ctx, &mut self.bufs, lfo_val, lfo_delay, &self.ctl);
            for (j, s) in sum.iter_mut().enumerate() {
                let val = self.bufs[0][j] >> 4;
                // Dexed clips to 16 bit here; its negative branch has a sign slip (0x8000), fixed.
                let clip = if val < -(1 << 24) { -0x8000 } else if val >= (1 << 24) { 0x7fff } else { val >> 9 };
                *s += clip as f32 / 32768.0;
            }
        }
        self.fx.process(&mut sum);
        let mut pk = self.peak * 0.97;
        for &x in sum.iter() {
            pk = pk.max(x.abs());
        }
        self.peak = pk;
        self.block = sum;
        self.block_pos = 0;
    }

    fn handle(&mut self, e: &SympEventKind) {
        match *e {
            SympEventKind::NoteOn { note, velocity } => {
                let v = (velocity.clamp(0.0, 1.0) * 127.0 + 0.5) as u8;
                self.note_on(note, v.max(1));
            }
            SympEventKind::NoteOff { note } => self.note_off(note),
            // Moan sends +-2 semitones at full deflection; HexaFM applies its own bend range.
            SympEventKind::PitchBend { semitones } => self.set_pitch_wheel(semitones / 2.0),
            SympEventKind::ControlChange { cc: 7, .. } => {} // output-stage event
            SympEventKind::ControlChange { cc, value } => self.control_change(cc, (value.clamp(0.0, 1.0) * 127.0 + 0.5) as u8),
            SympEventKind::ChannelPressure { pressure } => self.aftertouch((pressure.clamp(0.0, 1.0) * 127.0 + 0.5) as u8),
            SympEventKind::ParamSet { .. } => {}
            _ => {}
        }
    }

    /// Render mono into `out` (no events).
    pub fn render_mono(&mut self, out: &mut [f32]) {
        for o in out.iter_mut() {
            if self.block_pos >= N {
                self.render_block();
            }
            *o = self.block[self.block_pos] * self.volume.tick();
            self.block_pos += 1;
        }
    }
}

fn spec(id: u32) -> Option<&'static ParamSpec> {
    params::PARAMS.iter().find(|p| p.id == id)
}

impl SympInstrument for HexaFm {
    fn instrument_id(&self) -> &'static str {
        "org.symp.hexafm"
    }
    fn display_name(&self) -> &'static str {
        "SYMP HexaFM"
    }
    fn category(&self) -> &'static str {
        "Synth"
    }
    fn param_specs(&self) -> &'static [ParamSpec] {
        &params::PARAMS
    }

    fn get_param(&self, id: u32) -> f32 {
        match id {
            0..=144 => self.patch[id as usize] as f32,
            200..=205 => ((self.patch[155] >> (5 - (id - 200))) & 1) as f32,
            pid::OUTPUT => self.fx.ui_gain,
            pid::CUTOFF => self.fx.ui_cutoff,
            pid::RESO => self.fx.ui_reso,
            pid::ENGINE => self.kind as u32 as f32,
            pid::MONO => self.mono as u32 as f32,
            pid::PB_UP => self.pb_up as f32,
            pid::PB_DOWN => self.pb_down as f32,
            pid::PB_STEP => self.pb_step as f32,
            308..=323 => {
                let k = (id - 308) % 4;
                let m = match (id - 308) / 4 {
                    0 => self.ctl.wheel,
                    1 => self.ctl.at,
                    2 => self.ctl.breath,
                    _ => self.ctl.foot,
                };
                match k {
                    0 => m.range as f32,
                    1 => m.pitch as u32 as f32,
                    2 => m.amp as u32 as f32,
                    _ => m.eg as u32 as f32,
                }
            }
            pid::PORTA => self.ctl.portamento_enable as u32 as f32,
            pid::PORTA_TIME => self.ctl.portamento_cc as f32,
            pid::GLISS => self.ctl.portamento_gliss as u32 as f32,
            pid::MASTER_TUNE => self.master_tune,
            pid::VEL_NORM => self.vel_norm as u32 as f32,
            _ => 0.0,
        }
    }

    fn set_param(&mut self, id: u32, value: f32) {
        let Some(sp) = spec(id) else { return };
        let v = sp.clamp(value);
        match id {
            0..=144 => {
                self.patch[id as usize] = v as u8;
                if (137..=142).contains(&id) {
                    self.lfo.reset(&self.patch[137..143], &self.ctx);
                }
                self.refresh_voices();
            }
            200..=205 => {
                // OP1 is the highest bit (op block 5 = OP1).
                let bit = 1u8 << (5 - (id - 200));
                if v >= 0.5 {
                    self.patch[155] |= bit;
                } else {
                    self.patch[155] &= !bit;
                }
                self.refresh_voices();
            }
            pid::OUTPUT => self.fx.ui_gain = v,
            pid::CUTOFF => self.fx.ui_cutoff = v,
            pid::RESO => self.fx.ui_reso = v,
            pid::ENGINE => self.kind = EngineKind::from_index(v as u32),
            pid::MONO => self.mono = v >= 0.5,
            pid::PB_UP => {
                self.pb_up = v as i32;
                self.update_bend();
            }
            pid::PB_DOWN => {
                self.pb_down = v as i32;
                self.update_bend();
            }
            pid::PB_STEP => {
                self.pb_step = v as i32;
                self.update_bend();
            }
            308..=323 => {
                let k = (id - 308) % 4;
                let m = match (id - 308) / 4 {
                    0 => &mut self.ctl.wheel,
                    1 => &mut self.ctl.at,
                    2 => &mut self.ctl.breath,
                    _ => &mut self.ctl.foot,
                };
                match k {
                    0 => m.range = v as i32,
                    1 => m.pitch = v >= 0.5,
                    2 => m.amp = v >= 0.5,
                    _ => m.eg = v >= 0.5,
                }
                self.ctl.refresh();
            }
            pid::PORTA => self.ctl.portamento_enable = v >= 0.5,
            pid::PORTA_TIME => self.ctl.portamento_cc = v as i32,
            pid::GLISS => self.ctl.portamento_gliss = v >= 0.5,
            pid::MASTER_TUNE => {
                self.master_tune = v;
                self.ctl.master_tune = (v * (1 << 24) as f32 / 12.0) as i32;
            }
            pid::VEL_NORM => self.vel_norm = v >= 0.5,
            _ => {}
        }
    }

    fn preset_count(&self) -> usize {
        PRESET_COUNT
    }

    fn preset_meta(&self, index: usize) -> PresetMeta {
        let i = index.min(PRESET_COUNT - 1);
        PresetMeta {
            index: i,
            name: presets::VOICE_NAMES[i],
            category: presets::BANK_NAMES[i / 32],
            author: if i < 32 { "Dexed project" } else { "Jean-Marc Desprez (SynprezFM)" },
        }
    }

    fn load_preset(&mut self, index: usize) {
        let i = index.min(PRESET_COUNT - 1);
        self.preset = i;
        let v = Self::factory_voice(i);
        self.set_voice(&v);
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.volume = symp_model::channel_volume::ChannelVolume::new(sr);
        *self.ctx = SrCtx::new(sr as f64);
        let (g, c, r) = (self.fx.ui_gain, self.fx.ui_cutoff, self.fx.ui_reso);
        self.fx = OutputFx::new(self.ctx.sample_rate as f32);
        self.fx.ui_gain = g;
        self.fx.ui_cutoff = c;
        self.fx.ui_reso = r;
        self.lfo.reset(&self.patch[137..143], &self.ctx);
        self.reset();
    }

    fn reset(&mut self) {
        self.volume.reset();
        for v in self.voices.iter_mut() {
            *v = VoiceSlot { midi_note: -1, keydown_seq: -1, ..Default::default() };
        }
        self.current_note = 0;
        self.last_active = 0;
        self.sustain = false;
        self.block_pos = N;
        self.peak = 0.0;
        let sr = self.ctx.sample_rate as f32;
        let (g, c, r) = (self.fx.ui_gain, self.fx.ui_cutoff, self.fx.ui_reso);
        self.fx.init(sr);
        self.fx.ui_gain = g;
        self.fx.ui_cutoff = c;
        self.fx.ui_reso = r;
    }

    fn process(&mut self, events: &[SympEvent], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = out_l.len().min(out_r.len());
        let mut ev = 0;
        for i in 0..n {
            if self.block_pos >= N {
                while ev < events.len() && (events[ev].sample_offset as usize) <= i {
                    self.handle(&events[ev].kind);
                    ev += 1;
                }
                self.render_block();
            }
            let s = self.block[self.block_pos];
            self.block_pos += 1;
            out_l[i] = s;
            out_r[i] = s;
        }
        while ev < events.len() {
            self.handle(&events[ev].kind);
            ev += 1;
        }
        self.volume.process(events, out_l, out_r);
    }
}
