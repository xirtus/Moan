//! Console Macro Panel (MindMeld PatchMaster port) drives mapped params like upstream.
#![cfg(feature = "std")]

use europa_ports::console::patchmaster::*;
use europa_ports::engine::{Engine, Timing};
use europa_ports::host::HostBlock;
use europa_ports::rack::{param_from_scaled, ModuleIo, RackModule};
use europa_ports::registry;

fn setup(timing: Timing, j: serde_json::Value) -> (Engine, usize, usize) {
    let mut e = Engine::new(48000.0, timing);
    let m = (registry::by_id("europa.core.vco").unwrap().make)();
    let v = e.add_module(m, None, Some(42));
    let mut pm = PatchMaster::default();
    let mut io = ModuleIo::new(pm.spec());
    pm.data_from_json(&mut io, &j);
    let p = e.add_module(Box::new(pm), Some(io), Some(7));
    (e, v, p)
}

fn maps(list: &[(usize, i64, usize, f32, f32)]) -> serde_json::Value {
    let mut a = vec![serde_json::json!({"moduleId": -1, "paramId": 0, "rangeMax": 1.0, "rangeMin": 0.0}); 32];
    for &(id, mid, pid, lo, hi) in list {
        a[id] = serde_json::json!({"moduleId": mid, "paramId": pid, "rangeMax": hi, "rangeMin": lo});
    }
    serde_json::Value::Array(a)
}

#[test]
fn knob_drives_mapped_param_with_range() {
    for timing in [Timing::Cardinal, Timing::Rack] {
        let (mut e, v, p) = setup(timing, serde_json::json!({ "miscSettings": 0x00010101, "maps": maps(&[(0, 42, 2, 0.25, 0.75)]) }));
        let spec = e.slots[v].module.spec().params[2];
        let mut host = HostBlock::new(2, 64, 48000.0);
        e.slots[p].io.params[0] = 0.5;
        for _ in 0..20 {
            e.process_block(&mut host);
        }
        let want = param_from_scaled(&spec, 0.25 + 0.5 * 0.5);
        assert_eq!(e.slots[v].io.params[2], want);
        // On changes only: a manual edit of the target sticks until the controller moves.
        e.slots[v].io.params[2] = spec.min;
        e.process_block(&mut host);
        assert_eq!(e.slots[v].io.params[2], spec.min);
        e.slots[p].io.params[0] = 1.0;
        e.process_block(&mut host);
        assert_eq!(e.slots[v].io.params[2], param_from_scaled(&spec, 0.75));
    }
}

#[test]
fn radio_latch_group_is_one_hot() {
    // Tiles 0..2 are latched radio buttons in display order; none lit in the patch, so the first
    // becomes lit on load. Each maps to a different VCO param.
    let infos = [TT_BUTN_RL | TS_MEDIUM | TI_VIS_MASK; 3];
    let mut ti: Vec<u8> = infos.to_vec();
    ti.extend([TT_KNOB_L | TS_MEDIUM; 5]);
    ti.extend([TT_SEP | TS_XSMALL | TI_VIS_MASK; 8]);
    let j = serde_json::json!({
        "miscSettings": 0x00010101,
        "tileInfos": ti,
        "tileOrders": [0, 1, 2, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1],
        "radioLits": [0, 0, 0, 0, 0, 0, 0, 0],
        "maps": maps(&[(0, 42, 1, 0.0, 1.0), (4, 42, 2, 0.0, 1.0), (8, 42, 3, 0.0, 1.0)]),
    });
    let (mut e, v, p) = setup(Timing::Cardinal, j);
    let specs = e.slots[v].module.spec().params;
    let mut host = HostBlock::new(2, 256, 48000.0);
    e.process_block(&mut host);
    let hot = |e: &Engine| (1..4).map(|k| e.slots[v].io.params[k] == param_from_scaled(&specs[k], 1.0)).collect::<Vec<_>>();
    assert_eq!(hot(&e), vec![true, false, false]);
    // Press tile 2 (momentary param high then low); detected at light rate.
    e.slots[p].io.params[2] = 1.0;
    e.process_block(&mut host);
    e.slots[p].io.params[2] = 0.0;
    e.process_block(&mut host);
    e.process_block(&mut host);
    assert_eq!(hot(&e), vec![false, false, true]);
    assert_eq!(e.slots[p].io.lights[l::TILE + 2], 1.0);
    assert_eq!(e.slots[p].io.lights[l::TILE], 0.0);
}

#[test]
fn eco_mode_updates_one_tile_per_slot() {
    // Eco /4: tile cc updates only when (counter & 3) == (cc & 3).
    let (mut e, v, p) = setup(Timing::Cardinal, serde_json::json!({ "miscSettings": 0x00010101, "miscSettings2": 0, "maps": maps(&[(4, 42, 2, 0.0, 1.0)]) }));
    let spec = e.slots[v].module.spec().params[2];
    e.slots[p].io.params[1] = 0.3;
    let mut host = HostBlock::new(2, 1, 48000.0);
    e.process_block(&mut host); // counter 0: tile 1 skipped
    assert_ne!(e.slots[v].io.params[2], param_from_scaled(&spec, 0.3));
    e.process_block(&mut host); // counter 1: tile 1 updates
    assert_eq!(e.slots[v].io.params[2], param_from_scaled(&spec, 0.3));
}

#[test]
fn json_round_trip() {
    let (e, _v, p) = setup(Timing::Cardinal, serde_json::json!({ "maps": maps(&[(5, 42, 3, 0.1, 0.9)]) }));
    let j = e.slots[p].module.data_to_json().unwrap();
    assert_eq!(j["maps"][5]["moduleId"], 42);
    assert_eq!(j["miscSettings"], 0x00010101);
    assert_eq!(j["tileNames"][8], "PatchMaster");
    let mut pm2 = PatchMaster::default();
    let mut io = ModuleIo::new(pm2.spec());
    pm2.data_from_json(&mut io, &j);
    assert_eq!(pm2.data_to_json().unwrap(), j);
}
