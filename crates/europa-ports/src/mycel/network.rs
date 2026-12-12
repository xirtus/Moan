// SPDX-License-Identifier: GPL-3.0-or-later
//! Mycel Network: 16 trigger-driven nodes wired into a graph by patch cables. Each trigger
//! moves a node to its next connected output (or "play", which sends the node's knob value
//! to the polyphonic CV/gate/retrigger outputs). Port of Mog Network (CC0).

use crate::dsp::{rescale, BooleanTrigger, PulseGenerator, SchmittTrigger, Timer};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

const NODES: usize = 16;
const NODE_INS: usize = 2;
const NODE_OUTS: usize = 4;

const BYPASS: usize = 16;
const ATTENUVERSION: usize = 18;
const BIPOLAR: usize = 19;
const RESET: usize = 20;

const ATTENUVERSION_IN: usize = 32;
const RESET_IN: usize = 33;

const CV_OUT: usize = 64;
const GATE_OUT: usize = 65;
const RETRIG_OUT: usize = 66;

pub const ROTATE_MODE: i64 = 0;
pub const RESET_MODE: i64 = 1;
pub const FIXED_MODE: i64 = 2;

const fn params() -> [ParamSpec; 21] {
    let mut a = [ParamSpec::knob("Node", 0.0, 1.0, 0.5); 21];
    a[BYPASS] = ParamSpec::switch("Bypass", 0.0, 1.0, 0.0, &["Off", "On"]);
    a[BYPASS + 1] = ParamSpec::switch("Bypass", 0.0, 1.0, 0.0, &["Off", "On"]);
    a[ATTENUVERSION] = ParamSpec::knob("CV attenuversion", -1.0, 1.0, 0.4).unit("%", 0.0, 100.0, 0.0);
    a[BIPOLAR] = ParamSpec::switch("CV bipolar", 0.0, 1.0, 1.0, &["Unipolar", "Bipolar"]);
    a[RESET] = ParamSpec::button("Reset");
    a
}

const fn inputs() -> [&'static str; 39] {
    let mut a = ["Node trigger"; 39];
    a[ATTENUVERSION_IN] = "Attenuversion CV";
    let mut k = 0;
    while k < 6 {
        a[RESET_IN + k] = "Reset";
        k += 1;
    }
    a
}

const fn outputs() -> [&'static str; 67] {
    let mut a = ["Node gate"; 67];
    a[CV_OUT] = "CV";
    a[GATE_OUT] = "Gate";
    a[RETRIG_OUT] = "Retrigger";
    a
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.mycel.network",
    name: "Mycel Network",
    family: "Mycel",
    description: "Patchable graph sequencer: 16 trigger nodes route to each other and play polyphonic CV",
    tags: &["sequencer", "polyphonic", "generative"],
    hp: 30,
    params: &params(),
    inputs: &inputs(),
    outputs: &outputs(),
    lights: 18,
    origin: super::origin("Network"),
};

#[derive(Clone, Copy)]
struct Node {
    /// -2 idle, -1 playing, 0..3 = gate out on that output.
    state: i32,
    triggers: [[SchmittTrigger; 16]; NODE_INS],
    suppress: Timer,
    light_brightness: f32,
    do_reset: bool,
}

impl Default for Node {
    fn default() -> Self {
        Node {
            state: -2,
            triggers: [[SchmittTrigger::default(); 16]; NODE_INS],
            suppress: Timer::default(),
            light_brightness: 0.0,
            do_reset: false,
        }
    }
}

impl Node {
    fn all_trigs_low(&self) -> bool {
        self.triggers.iter().all(|t| t.iter().all(|s| !s.is_high()))
    }
}

pub struct Network {
    nodes: [Node; NODES],
    /// Node playing on each poly channel.
    channels: [Option<usize>; 16],
    pub num_channels: usize,
    pub poly_mode: i64,
    rotate_index: i32,
    retrig: [PulseGenerator; 16],
    reset_triggers: [SchmittTrigger; 6],
    reset_button: BooleanTrigger,
}

impl Default for Network {
    fn default() -> Self {
        Network {
            nodes: [Node::default(); NODES],
            channels: [None; 16],
            num_channels: 16,
            poly_mode: RESET_MODE,
            rotate_index: -1,
            retrig: [PulseGenerator::default(); 16],
            reset_triggers: [SchmittTrigger::default(); 6],
            reset_button: BooleanTrigger::default(),
        }
    }
}

fn bypass_param(node: usize) -> Option<usize> {
    match node {
        0 => Some(BYPASS),
        8 => Some(BYPASS + 1),
        _ => None,
    }
}

impl Network {
    fn is_bypass(io: &ModuleIo, node: usize) -> bool {
        bypass_param(node).is_some_and(|p| io.params[p] != 0.0)
    }

    fn close_channel(&mut self, io: &mut ModuleIo, ch: usize) {
        io.outputs[GATE_OUT].set_voltage(0.0, ch);
        if let Some(n) = self.channels[ch] {
            self.nodes[n].light_brightness = 0.0;
        }
        self.channels[ch] = None;
    }

    fn set_channels(&mut self, io: &mut ModuleIo, n: usize) {
        self.num_channels = n;
        for ch in n..16 {
            self.close_channel(io, ch);
        }
        if self.poly_mode == ROTATE_MODE && self.rotate_index > self.num_channels as i32 - 1 {
            self.rotate_index = -1;
        }
    }

    fn get_channel(&mut self, node: usize) -> usize {
        if self.num_channels == 1 {
            return 0;
        }
        let n = self.num_channels as i32;
        match self.poly_mode {
            ROTATE_MODE => {
                for _ in 0..n {
                    self.rotate_index += 1;
                    if self.rotate_index >= n {
                        self.rotate_index = 0;
                    }
                    if self.channels[self.rotate_index as usize].is_none() {
                        return self.rotate_index as usize;
                    }
                }
                self.rotate_index += 1;
                if self.rotate_index >= n {
                    self.rotate_index = 0;
                }
                self.rotate_index as usize
            }
            RESET_MODE => (0..self.num_channels).find(|&c| self.channels[c].is_none()).unwrap_or(self.num_channels - 1),
            FIXED_MODE => node,
            _ => 0,
        }
    }

    fn play(&mut self, io: &mut ModuleIo, node: usize) {
        let c = self.get_channel(node);
        self.close_channel(io, c);
        self.channels[c] = Some(node);
        io.outputs[GATE_OUT].set_voltage(10.0, c);
        self.retrig[c].trigger(1e-3);
    }

    fn stop(&mut self, io: &mut ModuleIo, node: usize) {
        for ch in 0..16 {
            if self.channels[ch] == Some(node) {
                self.close_channel(io, ch);
            }
        }
    }

    fn trigger(&mut self, io: &mut ModuleIo, n: usize) {
        self.nodes[n].suppress.reset();
        let state = self.nodes[n].state;
        if state >= 0 {
            io.outputs[n * NODE_OUTS + state as usize].set_voltage(0.0, 0);
        } else if state == -1 {
            self.stop(io, n);
        }
        if self.nodes[n].do_reset {
            self.nodes[n].state = -2;
            self.nodes[n].do_reset = false;
        }
        for _ in 0..NODE_OUTS + 1 {
            let node = &mut self.nodes[n];
            node.state += 1;
            if node.state >= NODE_OUTS as i32 {
                node.state = -1;
            }
            let state = node.state;
            if state == -1 {
                if !Self::is_bypass(io, n) {
                    self.play(io, n);
                    return;
                }
            } else if io.outputs[n * NODE_OUTS + state as usize].is_connected() {
                return;
            }
        }
        // No action available.
        self.nodes[n].do_reset = true;
    }

    fn process_node(&mut self, io: &mut ModuleIo, n: usize, dt: f32) {
        io.set_smooth_light(n, self.nodes[n].light_brightness, dt);
        let mut do_trigger = false;
        for input in 0..NODE_INS {
            let port = io.inputs[n * NODE_INS + input];
            for ch in 0..16 {
                let v = rescale(port.voltage(ch), 0.1, 2.0, 0.0, 1.0);
                if self.nodes[n].triggers[input][ch].process(v) {
                    do_trigger = true;
                }
            }
        }
        if self.nodes[n].suppress.process(dt) > 1e-3 && do_trigger {
            self.trigger(io, n);
        }
        let state = self.nodes[n].state;
        if state >= 0 {
            let v = if self.nodes[n].all_trigs_low() { 0.0 } else { 10.0 };
            io.outputs[n * NODE_OUTS + state as usize].set_voltage(v, 0);
        } else if state == -1 && self.nodes[n].all_trigs_low() {
            self.stop(io, n);
        }
    }
}

impl RackModule for Network {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let dt = args.sample_time;
        if self.reset_button.process(io.params[RESET] != 0.0) {
            for node in self.nodes.iter_mut() {
                node.do_reset = true;
            }
        }
        for k in 0..6 {
            let v = rescale(io.inputs[RESET_IN + k].voltage(0), 0.1, 2.0, 0.0, 1.0);
            if self.reset_triggers[k].process(v) {
                for node in self.nodes.iter_mut() {
                    node.do_reset = true;
                }
            }
        }

        // Output router.
        let n = self.num_channels;
        for o in [CV_OUT, GATE_OUT, RETRIG_OUT] {
            io.outputs[o].set_channels(n);
        }
        let att = if io.inputs[ATTENUVERSION_IN].is_connected() {
            io.inputs[ATTENUVERSION_IN].voltage(0) / 10.0
        } else {
            io.params[ATTENUVERSION]
        };
        let (cv_min, cv_max) = if io.params[BIPOLAR] > 0.0 { (-5.0 * att, 5.0 * att) } else { (0.0, 10.0 * att) };
        for ch in 0..n {
            if let Some(node) = self.channels[ch] {
                let out = rescale(io.params[node], 0.0, 1.0, cv_min, cv_max);
                io.outputs[CV_OUT].set_voltage(out, ch);
                self.nodes[node].light_brightness = 1.0;
            }
            let pulse = self.retrig[ch].process(dt);
            io.outputs[RETRIG_OUT].set_voltage(if pulse { 10.0 } else { 0.0 }, ch);
        }

        for node in 0..NODES {
            self.process_node(io, node, dt);
        }
        let b0 = if Self::is_bypass(io, 0) { 1.0 } else { 0.0 };
        let b1 = if Self::is_bypass(io, 8) { 1.0 } else { 0.0 };
        io.set_smooth_light(16, b0, dt);
        io.set_smooth_light(17, b1, dt);
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let states: alloc::vec::Vec<i64> = self.nodes.iter().map(|n| n.state as i64).collect();
        Some(serde_json::json!({
            "channels": self.num_channels,
            "polyMode": self.poly_mode,
            "nodeStates": states,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("channels") {
            // Upstream trusts the stored count; kept to 1..16 here.
            let n = v.as_i64().unwrap_or(0).clamp(1, 16) as usize;
            self.set_channels(io, n);
        }
        if let Some(v) = j.get("polyMode") {
            self.poly_mode = v.as_i64().unwrap_or(0);
            self.rotate_index = -1;
        }
        if let Some(states) = j.get("nodeStates") {
            for k in 0..NODES {
                if let Some(v) = states.get(k) {
                    // Out-of-range states would index past the node's outputs upstream.
                    self.nodes[k].state = v.as_i64().unwrap_or(0).clamp(-2, NODE_OUTS as i64 - 1) as i32;
                }
            }
        }
    }
}
