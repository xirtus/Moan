// SPDX-License-Identifier: GPL-3.0-or-later
//! **Prism** family: polyphonic split/merge utilities with optional sorting and a "link" cable
//! that carries one module's sort order to another. Ports of Aria Salvatrice's Splort,
//! Smerge, Spleet, Swerge and Splirge (Copyright (C) 2019-2020 Aria Salvatrice,
//! GPL-3.0-or-later, https://github.com/AriaSalvatrice/AriaModules).

use crate::dsp::ClockDivider;
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const ARIA: Origin = Origin { plugin: "AriaSalvatrice", model: "", license: "GPL-3.0-or-later", copyright: "Copyright (C) 2019-2020 Aria Salvatrice" };
const SORT: ParamSpec = ParamSpec::switch("Sort voltages", 0.0, 1.0, 0.0, &["Off", "On"]);

/// libstdc++ `std::sort` on at most 16 elements, which is a plain insertion sort. Kept
/// literally because the link comparator is not a strict weak order.
fn insertion_sort<T: Copy>(v: &mut [T], less: impl Fn(&T, &T) -> bool) {
    for i in 1..v.len() {
        let val = v[i];
        if less(&val, &v[0]) {
            v.copy_within(0..i, 1);
            v[0] = val;
        } else {
            let mut j = i;
            while less(&val, &v[j - 1]) {
                v[j] = v[j - 1];
                j -= 1;
            }
            v[j] = val;
        }
    }
}

fn sort_f32(v: &mut [f32]) {
    insertion_sort(v, |a, b| a < b);
}

/// `std::array<float, 2>` ordering (lexicographic).
fn pair_less(a: &[f32; 2], b: &[f32; 2]) -> bool {
    if a[0] < b[0] {
        true
    } else if b[0] < a[0] {
        false
    } else {
        a[1] < b[1]
    }
}

/// The link comparator: entries whose link value is 0 never move ahead.
fn link_less(a: &[f32; 2], b: &[f32; 2]) -> bool {
    if a[1] == 0.0 {
        return false;
    }
    a[1] < b[1]
}

// ---------------------------------------------------------------- Splort

pub static SPLIT_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.prism.split",
    name: "Prism Split",
    family: "Prism",
    description: "Polyphonic to 16 mono, optionally sorted by voltage or by a linked module's order",
    tags: &["polyphonic", "utility"],
    hp: 6,
    params: &[SORT],
    inputs: &["Poly", "Link"],
    outputs: &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "Link"],
    lights: 18,
    origin: Origin { model: "Splort", ..ARIA },
};

pub struct Splort {
    led: ClockDivider,
}

impl Default for Splort {
    fn default() -> Self {
        Splort { led: ClockDivider::new(256) }
    }
}

impl RackModule for Splort {
    fn spec(&self) -> &'static ModuleSpec {
        &SPLIT_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        const LINK_OUT: usize = 16;
        let sort = io.params[0] != 0.0;
        let link_conn = io.inputs[1].is_connected();
        if sort {
            let connected = io.inputs[0].channels();
            if !link_conn {
                io.outputs[LINK_OUT].set_channels(connected);
            }
            let mut v = [[0.0f32; 2]; 16];
            for i in 0..16 {
                if i < connected {
                    v[i][0] = io.inputs[0].voltages[i];
                    v[i][1] = if link_conn { io.inputs[1].voltages[i] } else { (i as f32 + 1.0) * 0.1 };
                } else {
                    v[i][0] = 0.0;
                    v[i][1] = if link_conn { io.inputs[1].voltages[i] } else { 0.0 };
                }
            }
            if link_conn {
                insertion_sort(&mut v[..connected], link_less);
            } else {
                insertion_sort(&mut v[..connected], pair_less);
            }
            for i in 0..16 {
                io.outputs[i].voltages[0] = v[i][0];
                if !link_conn {
                    io.outputs[LINK_OUT].voltages[i] = v[i][1];
                }
            }
        } else {
            for i in 0..16 {
                io.outputs[i].voltages[0] = io.inputs[0].voltages[i];
            }
        }
        if link_conn {
            let n = io.inputs[1].channels();
            io.outputs[LINK_OUT].set_channels(n);
            for i in 0..16 {
                io.outputs[LINK_OUT].voltages[i] = io.inputs[1].voltages[i];
            }
        } else if !sort {
            io.outputs[LINK_OUT].set_channels(0);
        }
        if self.led.process() {
            let on = if sort || link_conn { 1.0 } else { 0.0 };
            io.lights[16] = on;
            io.lights[17] = on;
            let n = io.inputs[0].channels();
            for i in 0..16 {
                io.lights[i] = if n > i { 1.0 } else { 0.0 };
            }
        }
    }
}

// ---------------------------------------------------------------- Smerge

pub static MERGE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.prism.merge",
    name: "Prism Merge",
    family: "Prism",
    description: "16 mono to polyphonic, optionally sorted by voltage or by a linked module's order",
    tags: &["polyphonic", "utility"],
    hp: 6,
    params: &[SORT],
    inputs: &["Link", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"],
    outputs: &["Poly", "Link"],
    lights: 2,
    origin: Origin { model: "Smerge", ..ARIA },
};

pub struct Smerge {
    led: ClockDivider,
}

impl Default for Smerge {
    fn default() -> Self {
        Smerge { led: ClockDivider::new(256) }
    }
}

impl RackModule for Smerge {
    fn spec(&self) -> &'static ModuleSpec {
        &MERGE_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        const LINK: usize = 0;
        const MERGE: usize = 1;
        let sort = io.params[0] != 0.0;
        let link_conn = io.inputs[LINK].is_connected();
        if sort {
            let mut v = [[0.0f32; 2]; 16];
            let mut connected = 0usize;
            if link_conn {
                let mut last_found = false;
                for i in (0..16).rev() {
                    let x = io.inputs[MERGE + i].voltages[0];
                    v[i][0] = x;
                    v[i][1] = io.inputs[LINK].voltages[i];
                    if x != 0.0 {
                        last_found = true;
                    }
                    if x == 0.0 && !last_found {
                        connected = i;
                    }
                }
                insertion_sort(&mut v[..connected], link_less);
            } else {
                for i in 0..16 {
                    if io.inputs[MERGE + i].is_connected() {
                        v[i][0] = io.inputs[MERGE + i].voltages[0];
                        v[i][1] = (i as f32 + 1.0) * 0.1;
                        connected = i + 1;
                    }
                }
                insertion_sort(&mut v[..connected], pair_less);
            }
            for i in 0..connected {
                io.outputs[0].voltages[i] = v[i][0];
            }
            io.outputs[0].set_channels(connected);
            if !link_conn {
                io.outputs[1].set_channels(connected);
                for i in 0..16 {
                    io.outputs[1].voltages[i] = v[i][1];
                }
            }
        } else if io.outputs[0].is_connected() {
            let mut last = 0;
            for i in 0..16 {
                if io.inputs[MERGE + i].is_connected() {
                    io.outputs[0].voltages[i] = io.inputs[MERGE + i].voltages[0];
                    last = i + 1;
                } else {
                    io.outputs[0].voltages[i] = 0.0;
                }
            }
            io.outputs[0].set_channels(last);
        }
        if link_conn {
            let n = io.inputs[LINK].channels();
            io.outputs[1].set_channels(n);
            for i in 0..16 {
                io.outputs[1].voltages[i] = io.inputs[LINK].voltages[i];
            }
        } else if !sort {
            io.outputs[1].set_channels(0);
        }
        if self.led.process() {
            let on = if sort || link_conn { 1.0 } else { 0.0 };
            io.lights[0] = on;
            io.lights[1] = on;
        }
    }
}

// ---------------------------------------------------------------- Spleet

pub static SPLIT_PAIR_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.prism.split_pair",
    name: "Prism Split Pair",
    family: "Prism",
    description: "Two 4-voice poly-to-mono splitters, or one 8-voice when the second input is empty; optional sort",
    tags: &["polyphonic", "utility"],
    hp: 3,
    params: &[SORT],
    inputs: &["Poly A", "Poly B"],
    outputs: &["A1", "A2", "A3", "A4", "B1", "B2", "B3", "B4"],
    lights: 10,
    origin: Origin { model: "Spleet", ..ARIA },
};

pub struct Spleet {
    led: ClockDivider,
}

impl Default for Spleet {
    fn default() -> Self {
        Spleet { led: ClockDivider::new(4096) }
    }
}

impl RackModule for Spleet {
    fn spec(&self) -> &'static ModuleSpec {
        &SPLIT_PAIR_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        let chain = !io.inputs[1].is_connected();
        if io.params[0] != 0.0 {
            let mut connected = io.inputs[0].channels();
            if !chain && connected > 4 {
                connected = 4;
            }
            let connected2 = io.inputs[1].channels();
            let mut a = [0.0f32; 8];
            let mut b = [0.0f32; 4];
            for i in 0..8 {
                a[i] = if i < connected { io.inputs[0].voltages[i] } else { 0.0 };
            }
            for i in 0..4 {
                b[i] = if i < connected2 { io.inputs[1].voltages[i] } else { 0.0 };
            }
            sort_f32(&mut a[..connected.min(8)]);
            // upstream sorts `connectedSecond` entries of a 4-entry array (more is out of bounds)
            sort_f32(&mut b[..connected2.min(4)]);
            for i in 0..4 {
                io.outputs[i].voltages[0] = a[i];
                io.outputs[i + 4].voltages[0] = if chain { a[i + 4] } else { b[i] };
            }
        } else {
            for i in 0..4 {
                io.outputs[i].voltages[0] = io.inputs[0].voltages[i];
            }
            for i in 4..8 {
                io.outputs[i].voltages[0] = if chain { io.inputs[0].voltages[i] } else { io.inputs[1].voltages[i - 4] };
            }
        }
        if self.led.process() {
            io.lights[9] = if chain { 1.0 } else { 0.0 };
            let n0 = io.inputs[0].channels();
            let n1 = io.inputs[1].channels();
            for i in 0..4 {
                io.lights[1 + i] = if n0 > i { 1.0 } else { 0.0 };
            }
            for i in 4..8 {
                io.lights[1 + i] = if chain { (n0 > i) as u8 as f32 } else { (n1 > i - 4) as u8 as f32 };
            }
        }
    }
}

// ---------------------------------------------------------------- Swerge

pub static MERGE_PAIR_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.prism.merge_pair",
    name: "Prism Merge Pair",
    family: "Prism",
    description: "Two 4-input mono-to-poly mergers, or one 8-input when the first output is free; optional sort",
    tags: &["polyphonic", "utility"],
    hp: 3,
    params: &[SORT],
    inputs: &["A1", "A2", "A3", "A4", "B1", "B2", "B3", "B4"],
    outputs: &["Poly A", "Poly B"],
    lights: 3,
    origin: Origin { model: "Swerge", ..ARIA },
};

pub struct Swerge {
    led: ClockDivider,
    chain: bool,
}

impl Default for Swerge {
    fn default() -> Self {
        Swerge { led: ClockDivider::new(4096), chain: false }
    }
}

impl Swerge {
    fn bank(io: &mut ModuleIo, out: usize, first: usize, count: usize, sort: bool) {
        if sort {
            let mut v = [0.0f32; 8];
            let mut connected = 0;
            for i in 0..count {
                if io.inputs[first + i].is_connected() {
                    v[i] = io.inputs[first + i].voltages[0];
                    connected = i + 1;
                }
            }
            sort_f32(&mut v[..connected]);
            for i in 0..connected {
                io.outputs[out].voltages[i] = v[i];
            }
            io.outputs[out].set_channels(connected);
        } else {
            let mut last = 0;
            for i in 0..count {
                if io.inputs[first + i].is_connected() {
                    io.outputs[out].voltages[i] = io.inputs[first + i].voltages[0];
                    last = i + 1;
                } else {
                    io.outputs[out].voltages[i] = 0.0;
                }
            }
            io.outputs[out].set_channels(last);
        }
    }
}

impl RackModule for Swerge {
    fn spec(&self) -> &'static ModuleSpec {
        &MERGE_PAIR_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        self.chain = !io.outputs[0].is_connected();
        let sort = io.params[0] != 0.0;
        if io.outputs[0].is_connected() || io.outputs[1].is_connected() {
            Self::bank(io, 0, 0, 4, sort);
            if self.chain {
                Self::bank(io, 1, 0, 8, sort);
            } else {
                Self::bank(io, 1, 4, 4, sort);
            }
        }
        if self.led.process() {
            io.lights[2] = if self.chain { 1.0 } else { 0.0 };
            io.lights[0] = 0.0;
            io.lights[1] = 0.0;
            for i in 0..4 {
                if io.inputs[i].is_connected() {
                    io.lights[0] = 1.0;
                    if self.chain {
                        io.lights[1] = 1.0;
                    }
                }
            }
            for i in 4..8 {
                if io.inputs[i].is_connected() {
                    io.lights[1] = 1.0;
                }
            }
        }
    }
}

// ---------------------------------------------------------------- Splirge

pub static SPLIT_MERGE_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.prism.split_merge",
    name: "Prism Split-Merge",
    family: "Prism",
    description: "4-voice merger and splitter in one; the splitter mirrors the merger when its input is free; optional sort",
    tags: &["polyphonic", "utility"],
    hp: 3,
    params: &[SORT],
    inputs: &["Poly", "1", "2", "3", "4"],
    outputs: &["Poly", "1", "2", "3", "4"],
    lights: 6,
    origin: Origin { model: "Splirge", ..ARIA },
};

pub struct Splirge {
    led: ClockDivider,
    /// Upstream's merge and split sorts use stack arrays at the same address, and the split
    /// outputs past the sorted count read what the merge sort left there. One shared array
    /// reproduces that.
    scratch: [f32; 4],
}

impl Default for Splirge {
    fn default() -> Self {
        Splirge { led: ClockDivider::new(4096), scratch: [0.0; 4] }
    }
}

impl RackModule for Splirge {
    fn spec(&self) -> &'static ModuleSpec {
        &SPLIT_MERGE_SPEC
    }
    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        const POLY: usize = 0;
        const MERGE: usize = 1;
        const SPLIT: usize = 1;
        let sort = io.params[0] != 0.0;
        if sort {
            if io.outputs[POLY].is_connected() {
                let v = &mut self.scratch;
                let mut connected = 0;
                for i in 0..4 {
                    if io.inputs[MERGE + i].is_connected() {
                        v[i] = io.inputs[MERGE + i].voltages[0];
                        connected = i + 1;
                    } else {
                        v[i] = 0.0;
                    }
                }
                sort_f32(&mut v[..connected]);
                for i in 0..connected {
                    io.outputs[POLY].voltages[i] = v[i];
                }
                io.outputs[POLY].set_channels(connected);
            }
            let poly_conn = io.inputs[POLY].is_connected();
            let mut connected = 0usize;
            if poly_conn {
                connected = io.inputs[POLY].channels();
            } else {
                for i in 0..4 {
                    if io.inputs[MERGE + i].is_connected() {
                        connected = i + 1;
                    }
                }
            }
            let s = &mut self.scratch;
            for i in 0..4 {
                if i < connected {
                    s[i] = if poly_conn { io.inputs[POLY].voltages[i] } else { io.inputs[MERGE + i].voltages[0] };
                }
            }
            sort_f32(&mut s[..connected.min(4)]);
            for i in 0..4 {
                io.outputs[SPLIT + i].voltages[0] = s[i];
            }
        } else {
            if io.outputs[POLY].is_connected() {
                let mut last = 0;
                for i in 0..4 {
                    if io.inputs[MERGE + i].is_connected() {
                        io.outputs[POLY].voltages[i] = io.inputs[MERGE + i].voltages[0];
                        last = i + 1;
                    } else {
                        io.outputs[POLY].voltages[i] = 0.0;
                    }
                }
                io.outputs[POLY].set_channels(last);
            }
            if (0..4).any(|i| io.outputs[SPLIT + i].is_connected()) {
                let poly_conn = io.inputs[POLY].is_connected();
                for i in 0..4 {
                    io.outputs[SPLIT + i].voltages[0] = if poly_conn { io.inputs[POLY].voltages[i] } else { io.inputs[MERGE + i].voltages[0] };
                }
            }
        }
        if self.led.process() {
            let poly_conn = io.inputs[POLY].is_connected();
            io.lights[5] = if poly_conn { 0.0 } else { 1.0 };
            let mut count = 0;
            let mut last = 0;
            for i in 0..4 {
                if io.inputs[MERGE + i].is_connected() {
                    count += 1;
                    last = i;
                }
            }
            io.lights[0] = if count > 0 { 1.0 } else { 0.0 };
            let n = io.inputs[POLY].channels();
            for i in 0..4 {
                io.lights[1 + i] = if poly_conn {
                    (n > i) as u8 as f32
                } else if sort {
                    (i <= last) as u8 as f32
                } else {
                    io.inputs[MERGE + i].is_connected() as u8 as f32
                };
            }
        }
    }
}
