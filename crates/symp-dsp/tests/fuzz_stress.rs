// SPDX-License-Identifier: GPL-3.0-only
//! Mega-Wave 20 — Deterministic Audio Fuzz & Param-Slam Stress Test across all 8
//! flagship SYMP synthesis engines:
//! `SympApexEngine`, `SympWaveEngine`, `SympFreyjaEngine`, `SympObxEngine`,
//! `SympMonoDEngine`, `SympPoly5ProEngine`, `SympFm6ProEngine`, `SympMonolithEngine`.
//!
//! Hammers every engine with deterministic PRNG random parameter slams (`0.0..=1.0`
//! and full native `[min..=max]`), rapid MIDI note storms (including edge notes 0 & 127),
//! MPE (`PolyPressure`, `NotePitchOffset`, `NoteTimbre`), preset switches, and sample-rate
//! switches (`44100`, `48000`, `96000`), asserting:
//! - 0 panics
//! - 0 NaNs / Infs
//! - strict `|sample| <= 1.0` peak ceiling
//! - 0 heap allocations in `process()` (verified in both debug via `assert_no_alloc`
//!   and release via `CountingAlloc`)

use symp_dsp::analog::{MonoDPreset, SympMonoDEngine};
use symp_dsp::apex::SympApexEngine;
use symp_dsp::fm6_pro::SympFm6ProEngine;
use symp_dsp::freyja::SympFreyjaEngine;
use symp_dsp::obx::SympObxEngine;
use symp_dsp::poly5_pro::SympPoly5ProEngine;
use symp_dsp::semimod::SympMonolithEngine;
use symp_dsp::wavetable::{SympWaveEngine, WavePreset};
use symp_model::{SympEvent, SympEventKind, SympInstrument};

#[cfg(debug_assertions)]
#[global_allocator]
static DEBUG_ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[cfg(not(debug_assertions))]
mod release_alloc {
    use core::cell::Cell;
    use std::alloc::{GlobalAlloc, Layout, System};

    pub struct CountingAlloc;

    std::thread_local! {
        pub static TRACKING: Cell<bool> = const { Cell::new(false) };
        pub static ALLOC_COUNT: Cell<usize> = const { Cell::new(0) };
    }

    unsafe impl GlobalAlloc for CountingAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            TRACKING.with(|t| {
                if t.get() {
                    ALLOC_COUNT.with(|c| c.set(c.get() + 1));
                }
            });
            System.alloc(layout)
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            TRACKING.with(|t| {
                if t.get() {
                    ALLOC_COUNT.with(|c| c.set(c.get() + 1));
                }
            });
            System.dealloc(ptr, layout)
        }
    }

    #[global_allocator]
    pub static RELEASE_ALLOC: CountingAlloc = CountingAlloc;
}

#[inline]
fn run_no_alloc(label: &str, f: impl FnOnce()) {
    #[cfg(debug_assertions)]
    {
        let _ = label;
        assert_no_alloc::assert_no_alloc(f);
    }
    #[cfg(not(debug_assertions))]
    {
        release_alloc::ALLOC_COUNT.with(|c| c.set(0));
        release_alloc::TRACKING.with(|t| t.set(true));
        f();
        release_alloc::TRACKING.with(|t| t.set(false));
        let count = release_alloc::ALLOC_COUNT.with(|c| c.get());
        assert_eq!(count, 0, "{label} performed {count} heap allocations in RT path!");
    }
}

/// Deterministic Xorshift64* PRNG for reproducible audio fuzzing.
struct FuzzRng(u64);

impl FuzzRng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[inline]
    fn next_usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }

    #[inline]
    fn next_f32(&mut self) -> f32 {
        // Uniform in [0.0, 1.0]
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32 - 1.0)
    }

    #[inline]
    fn next_range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next_f32() * (hi - lo)
    }
}

fn fuzz_engine(eng: &mut dyn SympInstrument, seed: u64) {
    let name = eng.display_name();
    let specs = eng.param_specs();
    let preset_count = eng.preset_count().max(1);
    let mut rng = FuzzRng::new(seed);

    const SAMPLE_RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];
    const BLOCK_SIZES: [usize; 5] = [1, 17, 64, 128, 256];
    const BLOCKS_PER_SR: usize = 160;
    const EDGE_NOTES: [u8; 6] = [0, 1, 12, 60, 126, 127];

    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];
    let mut events = [SympEvent {
        sample_offset: 0,
        kind: SympEventKind::NoteOff { note: 0 },
    }; 16];

    let mut max_peak = 0.0_f32;
    let mut total_samples = 0usize;

    for (sr_idx, &sr) in SAMPLE_RATES.iter().enumerate() {
        run_no_alloc(name, || {
            eng.set_sample_rate(sr);
        });

        for block_idx in 0..BLOCKS_PER_SR {
            let blk = BLOCK_SIZES[(sr_idx * 3 + block_idx) % BLOCK_SIZES.len()];

            // 1. Periodic zero-alloc preset switching
            if block_idx % 23 == 0 {
                let preset_idx = rng.next_usize(preset_count);
                run_no_alloc(name, || {
                    eng.load_preset(preset_idx);
                });
            }

            // 2. Random parameter slams (normalized 0.0..=1.0 AND full native [min..=max])
            if !specs.is_empty() {
                let slam_count = 4 + rng.next_usize(5);
                for _ in 0..slam_count {
                    let spec = &specs[rng.next_usize(specs.len())];
                    let val = match rng.next_usize(5) {
                        0 => 0.0_f32,
                        1 => 1.0_f32,
                        2 => rng.next_f32(),
                        3 => spec.min,
                        _ => rng.next_range(spec.min, spec.max),
                    };
                    run_no_alloc(name, || {
                        eng.set_param(spec.id, val);
                    });
                }
            }

            // 3. Rapid MIDI note storm + edge notes (0 & 127) + MPE expression
            let ev_count = 4 + rng.next_usize(12);
            for slot in &mut events[..ev_count] {
                let sample_offset = rng.next_usize(blk) as u32;
                let note = if rng.next_usize(3) == 0 {
                    EDGE_NOTES[rng.next_usize(EDGE_NOTES.len())]
                } else {
                    rng.next_usize(128) as u8
                };
                let kind = match rng.next_usize(8) {
                    0 | 1 => SympEventKind::NoteOn {
                        note,
                        velocity: rng.next_range(0.05, 1.0),
                    },
                    2 => SympEventKind::NoteOff { note },
                    3 => SympEventKind::PolyPressure {
                        note,
                        pressure: rng.next_f32(),
                    },
                    4 => SympEventKind::NotePitchOffset {
                        note,
                        semitones: rng.next_range(-48.0, 48.0),
                    },
                    5 => SympEventKind::NoteTimbre {
                        note,
                        value: rng.next_f32(),
                    },
                    6 => SympEventKind::PitchBend {
                        semitones: rng.next_range(-24.0, 24.0),
                    },
                    _ => {
                        let cc = match rng.next_usize(3) {
                            0 => 1,
                            1 => 64,
                            _ => 74,
                        };
                        SympEventKind::ControlChange {
                            cc,
                            value: rng.next_f32(),
                        }
                    }
                };
                *slot = SympEvent {
                    sample_offset,
                    kind,
                };
            }
            // Sort by sample_offset so event timestamps are monotonically non-decreasing
            events[..ev_count].sort_unstable_by_key(|e| e.sample_offset);

            // 4. Mid-stream sample-rate hot-switch without reset
            if block_idx == BLOCKS_PER_SR / 2 {
                let hot_sr = SAMPLE_RATES[(sr_idx + 1) % SAMPLE_RATES.len()];
                run_no_alloc(name, || {
                    eng.set_sample_rate(hot_sr);
                });
            }

            // 5. Render audio strictly zero-alloc
            out_l[..blk].fill(0.0);
            out_r[..blk].fill(0.0);
            run_no_alloc(name, || {
                eng.process(&events[..ev_count], &mut out_l[..blk], &mut out_r[..blk]);
            });

            // 6. Verify 0 NaNs/Infs and strict |sample| <= 1.0 peak ceiling
            for i in 0..blk {
                let sl = out_l[i];
                let sr_s = out_r[i];
                assert!(
                    sl.is_finite() && sr_s.is_finite(),
                    "{name}: non-finite sample at sr={sr} block={block_idx} idx={i}: L={sl} R={sr_s}"
                );
                assert!(
                    sl.abs() <= 1.0 && sr_s.abs() <= 1.0,
                    "{name}: peak ceiling |sample| <= 1.0 exceeded at sr={sr} block={block_idx} idx={i}: L={sl} R={sr_s}"
                );
                max_peak = max_peak.max(sl.abs()).max(sr_s.abs());
            }
            total_samples += blk;
        }

        // Clean zero-alloc reset between sample-rate sweeps
        run_no_alloc(name, || {
            eng.reset();
        });
    }

    assert!(total_samples > 30_000, "{name}: insufficient samples fuzzed");
    assert!(
        max_peak <= 1.0 && max_peak.is_finite(),
        "{name}: invalid max_peak={max_peak}"
    );
}

#[test]
fn fuzz_stress_symp_apex() {
    let mut eng = Box::new(SympApexEngine::new(48_000.0));
    fuzz_engine(&mut *eng, 0xA9E5_0001);
}

#[test]
fn fuzz_stress_symp_wave() {
    let mut eng = Box::new(SympWaveEngine::new(48_000.0, WavePreset::cyber_lead()));
    fuzz_engine(&mut *eng, 0x0A7E_0002);
}

#[test]
fn fuzz_stress_symp_freyja() {
    let mut eng = Box::new(SympFreyjaEngine::new(48_000.0));
    fuzz_engine(&mut *eng, 0xF8E1_0003);
}

#[test]
fn fuzz_stress_symp_obx() {
    let mut eng = Box::new(SympObxEngine::new(48_000.0));
    fuzz_engine(&mut *eng, 0x0B08_0004);
}

#[test]
fn fuzz_stress_symp_mono_d() {
    let mut eng = Box::new(SympMonoDEngine::new(48_000.0, MonoDPreset::sub_bass_1971()));
    fuzz_engine(&mut *eng, 0x1010_0005);
}

#[test]
fn fuzz_stress_symp_poly5_pro() {
    let mut eng = Box::new(SympPoly5ProEngine::new(48_000.0));
    fuzz_engine(&mut *eng, 0x5015_0006);
}

#[test]
fn fuzz_stress_symp_fm6_pro() {
    let mut eng = Box::new(SympFm6ProEngine::new(48_000.0));
    fuzz_engine(&mut *eng, 0xF106_0007);
}

#[test]
fn fuzz_stress_symp_monolith() {
    let mut eng = Box::new(SympMonolithEngine::new(48_000.0));
    fuzz_engine(&mut *eng, 0x1101_0008);
}
