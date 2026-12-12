//! Host macro / MIDI CC mapping drives other modules' params.
#![cfg(feature = "std")]

use europa_ports::engine::{Engine, Timing};
use europa_ports::host::{HostBlock, MidiEvent};
use europa_ports::host_map::{HostMidiMap, HostParamsMap};
use europa_ports::registry;

fn vco(e: &mut Engine) -> usize {
    let m = (registry::by_id("europa.core.vco").unwrap().make)();
    e.add_module(m, None, Some(42))
}

#[test]
fn host_macro_moves_mapped_knob() {
    let mut e = Engine::new(48000.0, Timing::Cardinal);
    let v = vco(&mut e);
    let spec = e.slots[v].module.spec().params[2];
    let mut map = HostParamsMap::default();
    map.learn(0, 3, 42, 2);
    e.add_module(Box::new(map), None, None);
    let mut host = HostBlock::new(2, 128, 48000.0);
    // First block initialises the filter from the knob; later blocks follow the macro.
    for b in 0..200 {
        host.parameters[3] = if b == 0 { 0.0 } else { 7.5 };
        e.process_block(&mut host);
    }
    let want = spec.min + 0.75 * (spec.max - spec.min);
    let got = e.slots[v].io.params[2];
    assert!((got - want).abs() < 1e-3, "got {got}, want {want}");
}

#[test]
fn midi_cc_moves_mapped_knob() {
    let mut e = Engine::new(48000.0, Timing::Cardinal);
    let v = vco(&mut e);
    let spec = e.slots[v].module.spec().params[2];
    let mut map = HostMidiMap::default();
    map.enable_learn(0);
    map.learn_param(0, 42, 2);
    e.add_module(Box::new(map), None, None);
    let mut host = HostBlock::new(2, 128, 48000.0);
    for b in 0..200 {
        host.midi_in.clear();
        if b == 1 || b == 5 {
            host.midi_in.push(MidiEvent { frame: 0, data: [0xB0, 21, 127], len: 3 });
        }
        e.process_block(&mut host);
    }
    let got = e.slots[v].io.params[2];
    assert!((got - spec.max).abs() < 1e-3, "got {got}, want {}", spec.max);
}
