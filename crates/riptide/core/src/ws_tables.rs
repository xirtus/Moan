// SPDX-License-Identifier: GPL-3.0-or-later
//! Waveshaper lookup tables: port of sst-waveshapers `WaveshaperTables.h`
//! (`globalWaveshaperTables`), 1024 entries per waveshaper type. Copyright 2018-2025 the Surge
//! Synth Team, GPL-3.0-or-later.
//!
//! Upstream only fills the Soft, Hard, Asymmetric, Sine and Digital tables; every other type's
//! table is all zeros (static storage). The five filled tables are computed once, lazily, in
//! double precision exactly as upstream; the rest share one static zero table.
#[allow(unused_imports)]
use crate::util::*;
use symp_dsp::no_std_math::OnceCell;

pub const WS_TABLE_SIZE: usize = 1024;

const WST_SOFT: i32 = 1;
const WST_HARD: i32 = 2;
const WST_ASYM: i32 = 3;
const WST_SINE: i32 = 4;
const WST_DIGITAL: i32 = 5;

struct Tables {
    soft: [f32; WS_TABLE_SIZE],
    hard: [f32; WS_TABLE_SIZE],
    asym: [f32; WS_TABLE_SIZE],
    sine: [f32; WS_TABLE_SIZE],
}

static ZERO: [f32; WS_TABLE_SIZE] = [0.0; WS_TABLE_SIZE];
static TABLES: OnceCell<alloc::boxed::Box<Tables>> = OnceCell::new();

fn shafted_tanh(x: f64) -> f64 {
    (x.exp() - (-x * 1.2).exp()) / (x.exp() + (-x).exp())
}

fn build() -> alloc::boxed::Box<Tables> {
    let mut t = alloc::boxed::Box::new(Tables {
        soft: [0.0; WS_TABLE_SIZE],
        hard: [0.0; WS_TABLE_SIZE],
        asym: [0.0; WS_TABLE_SIZE],
        sine: [0.0; WS_TABLE_SIZE],
    });
    let mult = 1.0f64 / 32.0;
    for i in 0..WS_TABLE_SIZE {
        let x = (i as f64 - 512.0) * mult;
        t.soft[i] = x.tanh() as f32;
        let h = (x.abs().powf(5.0)).tanh().powf(0.2) as f32;
        t.hard[i] = if x < 0.0 { -h } else { h };
        // (float)shafted_tanh(x + 0.5) - shafted_tanh(0.5): float minus double, stored as float
        t.asym[i] = ((shafted_tanh(x + 0.5) as f32) as f64 - shafted_tanh(0.5)) as f32;
        t.sine[i] = ((i as f64 - 512.0) * core::f64::consts::PI / 512.0).sin() as f32;
    }
    t
}

/// Table for waveshaper type `entry` (sst `WaveshaperType` index). Digital shares the Soft
/// table's values (both are tanh upstream).
pub fn table(entry: i32) -> &'static [f32; WS_TABLE_SIZE] {
    match entry {
        WST_SOFT | WST_HARD | WST_ASYM | WST_SINE | WST_DIGITAL => {
            let t = TABLES.get_or_init(build);
            match entry {
                WST_SOFT | WST_DIGITAL => &t.soft,
                WST_HARD => &t.hard,
                WST_ASYM => &t.asym,
                _ => &t.sine,
            }
        }
        _ => &ZERO,
    }
}
