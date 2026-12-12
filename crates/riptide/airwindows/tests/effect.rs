// SPDX-License-Identifier: GPL-3.0-or-later
//! The Airwindows effect wrapper: ctrltypes, defaults, algorithm switching, processing through
//! the `Effect` interface.
use symp_riptide_airwindows as aw;
use symp_riptide_airwindows::effect::{registry_ordering, AirWindowsEffect, PARAM_NAMES};
use symp_riptide_airwindows::meta::META;
use symp_riptide_airwindows::registry::REGISTRY;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{Effect, FxCtx};
use symp_riptide_core::params::{FxParams, PData, Parameter};
use symp_riptide_core::storage::Storage;

fn slot() -> [Parameter; N_FX_PARAMS] {
    core::array::from_fn(|i| {
        Parameter::new("p", format!("fx1_p{i}"), i as i32, -1, -1, Ct::none, true)
    })
}

fn values(p: &[Parameter; N_FX_PARAMS]) -> [PData; N_FX_PARAMS] {
    core::array::from_fn(|i| p[i].val)
}

#[test]
fn spawn_and_statics_only_for_airwindows() {
    let st = Storage::new(48000.0);
    assert!(aw::spawn(FxType::Airwindows, &st).is_some());
    assert!(aw::spawn(FxType::Delay, &st).is_none());
    let mut p = slot();
    assert!(!aw::init_ctrltypes(FxType::Reverb, &mut p));
    assert!(!aw::init_default_values(FxType::Reverb, &mut p));
    assert!(!aw::handle_streaming_mismatches(
        FxType::Reverb,
        &mut p,
        10,
        31
    ));
    assert!(aw::init_ctrltypes(FxType::Airwindows, &mut p));
    assert_eq!(p[0].ctrltype, Ct::airwindows_fx);
    assert_eq!(p[0].label, "FX");
    assert_eq!(p[0].val_max.i, 76);
    for i in 1..N_FX_PARAMS {
        assert_eq!(p[i].ctrltype, Ct::percent);
        assert_eq!(p[i].label, PARAM_NAMES[i - 1]);
    }
    assert!(aw::init_default_values(FxType::Airwindows, &mut p));
    assert_eq!(p[0].val.i, 0);
    assert!(aw::handle_streaming_mismatches(
        FxType::Airwindows,
        &mut p,
        10,
        31
    ));
}

#[test]
fn select_algorithm_sets_types_names_defaults() {
    for id in 0..REGISTRY.len() {
        let mut p = slot();
        aw::init_ctrltypes(FxType::Airwindows, &mut p);
        aw::init_default_values(FxType::Airwindows, &mut p);
        p[0].val.i = id as i32;
        assert!(aw::select_algorithm(FxType::Airwindows, &mut p));
        let m = META[id];
        for i in 0..N_FX_PARAMS - 1 {
            let q = &p[i + 1];
            if i < m.len() {
                assert_eq!(q.label, m[i].name);
                let ct = if m[i].integral {
                    Ct::airwindows_param_integral
                } else if m[i].bipolar {
                    Ct::airwindows_param_bipolar
                } else {
                    Ct::airwindows_param
                };
                assert_eq!(q.ctrltype, ct);
                assert_eq!(q.val.f, m[i].default);
                assert_eq!(q.val_default.f, m[i].default);
                if m[i].integral {
                    assert_eq!(q.val_max.i, m[i].integral_upper_bound);
                    assert_eq!(q.val.i, 0);
                }
            } else {
                assert_eq!(q.ctrltype, Ct::none);
                assert_eq!(q.label, PARAM_NAMES[i]);
            }
        }
    }
    // out of range selections are bounded (Surge #6619)
    let mut p = slot();
    p[0].val.i = 1000;
    aw::select_algorithm(FxType::Airwindows, &mut p);
    assert_eq!(p[0].val.i, 76);
}

#[test]
fn reload_keeps_streamed_values() {
    let mut p = slot();
    aw::init_ctrltypes(FxType::Airwindows, &mut p);
    aw::init_default_values(FxType::Airwindows, &mut p);
    // AD Clip: Boost, Soften, Enhance, Mode (integral 0..2)
    p[0].val.i = 0;
    p[1].val.f = 0.3;
    p[2].val.f = 0.9;
    p[4].val.i = 2;
    assert!(aw::update_after_reload(FxType::Airwindows, &mut p));
    assert!(p[0].deactivated);
    assert_eq!(p[1].val.f, 0.3);
    assert_eq!(p[2].val.f, 0.9);
    assert_eq!(p[1].val_default.f, 0.3);
    assert_eq!(p[4].ctrltype, Ct::airwindows_param_integral);
    assert_eq!(p[4].val.i, 2);
}

#[test]
fn registry_order_and_names() {
    assert_eq!(REGISTRY.len(), 77);
    assert_eq!(REGISTRY[0].name, "AD Clip");
    assert_eq!(REGISTRY[39].name, "NoOp (Was: DeEss)");
    assert_eq!(REGISTRY[57].name, "NoOp (Was: Tube)");
    assert_eq!(REGISTRY[76].name, "ZNotch");
    let ord = registry_ordering();
    // every live algorithm appears exactly once
    for r in REGISTRY.iter() {
        let c = ord.iter().filter(|&&x| x == r.id).count();
        assert_eq!(c, if r.display_order >= 0 { 1 } else { 0 }, "{}", r.name);
    }
    // groups sorted by name: Ambience first, starting with Bright Ambience (220)
    assert_eq!(REGISTRY[ord[0] as usize].name, "Bright Ambience");
}

fn render(
    fx: &mut AirWindowsEffect,
    st: &Storage,
    p: &[Parameter; N_FX_PARAMS],
    blocks: usize,
) -> f32 {
    let v = values(p);
    let ctx = FxCtx {
        storage: st,
        fx: FxParams {
            params: p,
            values: &v,
        },
    };
    let mut peak = 0.0f32;
    let mut ph = 0.0f32;
    for _ in 0..blocks {
        let mut l = [0.0f32; BLOCK_SIZE];
        let mut r = [0.0f32; BLOCK_SIZE];
        for k in 0..BLOCK_SIZE {
            ph += 220.0 / st.samplerate;
            l[k] = 0.5 * (2.0 * std::f32::consts::PI * ph).sin();
            r[k] = 0.5 * (2.0 * std::f32::consts::PI * ph * 1.5).sin();
        }
        fx.process(&ctx, &mut l, &mut r);
        for x in l.iter().chain(r.iter()) {
            assert!(x.is_finite());
            peak = peak.max(x.abs());
        }
    }
    peak
}

#[test]
fn every_algorithm_through_the_effect_at_all_rates() {
    for sr in [44100.0f32, 48000.0, 96000.0] {
        let st = Storage::new(sr);
        for id in 0..REGISTRY.len() {
            let mut p = slot();
            aw::init_ctrltypes(FxType::Airwindows, &mut p);
            aw::init_default_values(FxType::Airwindows, &mut p);
            p[0].val.i = id as i32;
            aw::select_algorithm(FxType::Airwindows, &mut p);
            let mut fx = AirWindowsEffect::new(&st);
            let ctx_v = values(&p);
            fx.init(&FxCtx {
                storage: &st,
                fx: FxParams {
                    params: &p,
                    values: &ctx_v,
                },
            });
            let peak = render(&mut fx, &st, &p, 200);
            assert!(peak < 32.0, "{} at {sr}: {peak}", REGISTRY[id].name);
            assert_eq!(fx.last_selected, id as i32);
            assert_eq!(fx.airwin.as_ref().unwrap().sample_rate(), sr as f64);
        }
    }
}

#[test]
fn switching_algorithm_at_runtime() {
    let st = Storage::new(48000.0);
    let mut fx = AirWindowsEffect::new(&st);
    let mut p = slot();
    aw::init_ctrltypes(FxType::Airwindows, &mut p);
    aw::init_default_values(FxType::Airwindows, &mut p);
    for id in [0, 24, 51, 76, 39, 3] {
        p[0].val.i = id;
        aw::select_algorithm(FxType::Airwindows, &mut p);
        render(&mut fx, &st, &p, 20);
        assert_eq!(fx.last_selected, id);
        assert_eq!(
            fx.airwin.as_ref().unwrap().param_count() as usize,
            META[id as usize].len()
        );
    }
    // the retired entries output silence
    p[0].val.i = 39;
    aw::select_algorithm(FxType::Airwindows, &mut p);
    assert_eq!(render(&mut fx, &st, &p, 4), 0.0);
}

#[test]
fn formatting_and_parsing() {
    // AD Clip Boost: 0.5 -> 9 dB
    assert_eq!(aw::effect::format_value(0, 0, 0.5, 2), "9.00 dB");
    assert_eq!(aw::effect::format_value(0, 3, 0.5, 2), "Gain Matched");
    assert_eq!(aw::effect::parse_value(0, 0, "9"), Some(0.5));
    assert_eq!(aw::effect::parse_value(0, 0, "36"), None);
    let st = Storage::new(48000.0);
    let mut fx = AirWindowsEffect::new(&st);
    fx.setup_sub_fx(0, 48000.0);
    assert_eq!(fx.format_value(1, 0.25, 6), "25.000000 %");
}
