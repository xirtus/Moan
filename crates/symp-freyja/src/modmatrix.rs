// SPDX-License-Identifier: GPL-3.0-or-later
//! The 9-row modulation matrix, ported from Odin 2 (`gui/ModMatrix.cpp`).
//!
//! Odin stores source and destination *codes* in patches (e.g. source 300 = LFO 1, destination
//! 301 = filter 1 frequency). Rows read sources as they were left by the previous sample and add
//! `source * amount * |amount|` (optionally scaled by a second source) into destinations.

use crate::voice::{Voice, VoiceDest, VOICES};

pub const ROWS: usize = 9;

/// Values of the instrument-wide modulation sources.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlobalSources {
    pub global_adsr: f32,
    pub global_lfo: f32,
    pub x: f32,
    pub y: f32,
    pub modwheel: f32,
    pub pitchwheel: f32,
    pub breath: f32,
    pub channel_pressure: f32,
    pub sustain: f32,
    pub soft_pedal: f32,
}

/// Modulation of the stereo filter 3, the FX and other mono targets.
#[derive(Clone, Copy, Debug, Default)]
pub struct GlobalDest {
    pub filter3: crate::voice::FilterDest,
    pub global_env: crate::modsrc::EnvMods,
    pub global_lfo_freq: f32,
    pub delay_time: f32,
    pub delay_feedback: f32,
    pub delay_hp: f32,
    pub delay_dry: f32,
    pub delay_wet: f32,
    pub phaser_rate: f32,
    pub phaser_amount: f32,
    pub phaser_freq: f32,
    pub phaser_feedback: f32,
    pub phaser_drywet: f32,
    pub flanger_freq: f32,
    pub flanger_amount: f32,
    pub flanger_feedback: f32,
    pub flanger_drywet: f32,
    pub chorus_freq: f32,
    pub chorus_amount: f32,
    pub chorus_feedback: f32,
    pub chorus_drywet: f32,
    pub arp_speed: f32,
    pub arp_gate: f32,
    pub xy_x: f32,
    pub xy_y: f32,
    pub glide: f32,
    pub master: f32,
}

/// Read a source code for one voice. Unknown codes read 0 (Odin leaves them unconnected).
pub fn source_value(code: i32, v: &Voice, g: &GlobalSources) -> f32 {
    match code {
        100..=102 => v.osc_out[(code - 100) as usize],
        110 | 111 => v.fil_out[(code - 110) as usize],
        200..=202 => v.adsr_out[(code - 200) as usize],
        203 => g.global_adsr,
        300..=302 => v.lfo_out[(code - 300) as usize],
        303 => g.global_lfo,
        400 => g.x,
        401 => g.y,
        402 => g.modwheel,
        403 => g.pitchwheel,
        404 => v.key_src,
        405 => v.vel_src,
        406 => v.aftertouch_src,
        407 => g.breath,
        409 => g.channel_pressure,
        420 => v.unison_pan_position,
        430 => v.arp_mod_1,
        435 => v.arp_mod_2,
        440 => g.sustain,
        450 => g.soft_pedal,
        999 => v.random_src,
        1000 => 1.0,
        _ => 0.0,
    }
}

/// A destination: either a field of each voice's [`VoiceDest`] or of the [`GlobalDest`].
#[derive(Clone, Copy, Debug)]
pub enum Dest {
    None,
    Poly(fn(&mut VoiceDest) -> &mut f32),
    Mono(fn(&mut GlobalDest) -> &mut f32),
}

macro_rules! p {
    ($($f:tt)+) => {
        Dest::Poly(|d: &mut VoiceDest| &mut d.$($f)+)
    };
}
macro_rules! m {
    ($($f:tt)+) => {
        Dest::Mono(|d: &mut GlobalDest| &mut d.$($f)+)
    };
}

/// Odin destination code to target.
pub fn dest_for(code: i32) -> Dest {
    match code {
        2 => p!(osc[0].pitch_exp),
        102 => p!(osc[1].pitch_exp),
        202 => p!(osc[2].pitch_exp),
        3 => p!(osc[0].pitch_lin),
        103 => p!(osc[1].pitch_lin),
        203 => p!(osc[2].pitch_lin),
        4 => p!(osc[0].vol),
        104 => p!(osc[1].vol),
        204 => p!(osc[2].vol),
        10 => p!(osc[0].pulse_width),
        110 => p!(osc[1].pulse_width),
        210 => p!(osc[2].pulse_width),
        20 => p!(osc[0].position),
        120 => p!(osc[1].position),
        220 => p!(osc[2].position),
        21 => p!(osc[0].detune),
        121 => p!(osc[1].detune),
        221 => p!(osc[2].detune),
        22 => p!(osc[0].spread),
        122 => p!(osc[1].spread),
        222 => p!(osc[2].spread),
        30 => p!(osc[0].x),
        130 => p!(osc[1].x),
        230 => p!(osc[2].x),
        31 => p!(osc[0].y),
        131 => p!(osc[1].y),
        231 => p!(osc[2].y),
        40 => p!(osc[0].arp_speed),
        140 => p!(osc[1].arp_speed),
        240 => p!(osc[2].arp_speed),
        50 => p!(osc[0].fm_amount),
        150 => p!(osc[1].fm_amount),
        250 => p!(osc[2].fm_amount),
        51 => p!(osc[0].carrier_ratio),
        151 => p!(osc[1].carrier_ratio),
        251 => p!(osc[2].carrier_ratio),
        52 => p!(osc[0].modulator_ratio),
        152 => p!(osc[1].modulator_ratio),
        252 => p!(osc[2].modulator_ratio),
        60 => p!(osc[0].lp_freq),
        160 => p!(osc[1].lp_freq),
        260 => p!(osc[2].lp_freq),
        61 => p!(osc[0].hp_freq),
        161 => p!(osc[1].hp_freq),
        261 => p!(osc[2].hp_freq),
        301 => p!(filter[0].freq),
        401 => p!(filter[1].freq),
        501 => m!(filter3.freq),
        302 => p!(filter[0].res),
        402 => p!(filter[1].res),
        502 => m!(filter3.res),
        303 => p!(filter[0].gain),
        403 => p!(filter[1].gain),
        503 => m!(filter3.gain),
        304 => p!(filter[0].env),
        404 => p!(filter[1].env),
        504 => m!(filter3.env),
        305 => p!(filter[0].vel),
        405 => p!(filter[1].vel),
        505 => m!(filter3.vel),
        306 => p!(filter[0].kbd),
        406 => p!(filter[1].kbd),
        506 => m!(filter3.kbd),
        307 => p!(filter[0].saturation),
        407 => p!(filter[1].saturation),
        507 => m!(filter3.saturation),
        310 => p!(filter[0].sem_transition),
        410 => p!(filter[1].sem_transition),
        510 => m!(filter3.sem_transition),
        320 => p!(filter[0].formant_transition),
        420 => p!(filter[1].formant_transition),
        520 => m!(filter3.formant_transition),
        330 => p!(filter[0].ringmod_amount),
        430 => p!(filter[1].ringmod_amount),
        530 => m!(filter3.ringmod_amount),
        601 => p!(env[0].attack),
        611 => p!(env[1].attack),
        621 => p!(env[2].attack),
        631 => m!(global_env.attack),
        602 => p!(env[0].decay),
        612 => p!(env[1].decay),
        622 => p!(env[2].decay),
        632 => m!(global_env.decay),
        603 => p!(env[0].sustain),
        613 => p!(env[1].sustain),
        623 => p!(env[2].sustain),
        633 => m!(global_env.sustain),
        604 => p!(env[0].release),
        614 => p!(env[1].release),
        624 => p!(env[2].release),
        634 => m!(global_env.release),
        651 => p!(lfo_freq[0]),
        661 => p!(lfo_freq[1]),
        671 => p!(lfo_freq[2]),
        681 => m!(global_lfo_freq),
        701 => m!(delay_time),
        702 => m!(delay_feedback),
        703 => m!(delay_hp),
        704 => m!(delay_dry),
        705 => m!(delay_wet),
        751 => m!(phaser_rate),
        752 => m!(phaser_amount),
        753 => m!(phaser_freq),
        754 => m!(phaser_feedback),
        755 => m!(phaser_drywet),
        801 => m!(flanger_freq),
        802 => m!(flanger_amount),
        803 => m!(flanger_feedback),
        804 => m!(flanger_drywet),
        851 => m!(chorus_freq),
        852 => m!(chorus_amount),
        853 => m!(chorus_feedback),
        854 => m!(chorus_drywet),
        900 => p!(amp_gain),
        901 => p!(amp_pan),
        902 => p!(amp_vel),
        950 => p!(dist_boost),
        951 => p!(dist_drywet),
        970 => m!(arp_speed),
        973 => m!(arp_gate),
        980 => m!(xy_x),
        982 => m!(xy_y),
        999 => m!(glide),
        1000 => m!(master),
        _ => Dest::None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub source: i32,
    pub dest_1: i32,
    pub dest_2: i32,
    pub scale: i32,
    pub amount_1: f32,
    pub amount_2: f32,
    pub scale_amount: f32,
    d1: Dest,
    d2: Dest,
}

impl Default for Row {
    fn default() -> Self {
        Row { source: 0, dest_1: 0, dest_2: 0, scale: 0, amount_1: 0.0, amount_2: 0.0, scale_amount: 0.0, d1: Dest::None, d2: Dest::None }
    }
}

impl Row {
    pub fn set_dest_1(&mut self, code: i32) {
        self.dest_1 = code;
        self.d1 = dest_for(code);
    }
    pub fn set_dest_2(&mut self, code: i32) {
        self.dest_2 = code;
        self.d2 = dest_for(code);
    }
    fn active(&self) -> (bool, bool) {
        (self.source != 0 && self.dest_1 != 0, self.source != 0 && self.dest_2 != 0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ModMatrix {
    pub rows: [Row; ROWS],
    pub most_recent_voice: usize,
}

#[inline]
fn contribution(src: f32, amount: f32, scale: Option<(f32, f32)>) -> f32 {
    let base = src * amount * amount.abs();
    match scale {
        None => base,
        Some((sv, sa)) if sa >= 0.0 => base * (1.0 + (sv - 1.0) * sa),
        Some((sv, sa)) => base * (1.0 + sv.abs() * sa),
    }
}

impl ModMatrix {
    /// Odin `zeroAllDestinations` + `applyModulation`.
    pub fn apply(&self, voices: &[Voice], g: &GlobalSources, vd: &mut [VoiceDest; VOICES], gd: &mut GlobalDest) {
        for d in vd.iter_mut() {
            *d = VoiceDest::default();
        }
        *gd = GlobalDest::default();
        for row in &self.rows {
            let (a1, a2) = row.active();
            if !(a1 || a2) {
                continue;
            }
            for (dest, amount, on) in [(row.d1, row.amount_1, a1), (row.d2, row.amount_2, a2)] {
                if !on {
                    continue;
                }
                match dest {
                    Dest::None => {}
                    Dest::Poly(f) => {
                        for (v, d) in voices.iter().zip(vd.iter_mut()) {
                            let s = source_value(row.source, v, g);
                            let sc = (row.scale != 0).then(|| (source_value(row.scale, v, g), row.scale_amount));
                            *f(d) += contribution(s, amount, sc);
                        }
                    }
                    Dest::Mono(f) => {
                        let v = &voices[self.most_recent_voice];
                        let s = source_value(row.source, v, g);
                        let sc = (row.scale != 0).then(|| (source_value(row.scale, v, g), row.scale_amount));
                        *f(gd) += contribution(s, amount, sc);
                    }
                }
            }
        }
    }
}
