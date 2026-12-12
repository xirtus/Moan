// SPDX-License-Identifier: GPL-3.0-or-later
//! Augur Oracle 4/8/16: self-modifying, quantised sequencer whose steps are moved by
//! triggers (queue, teleport, random walk, back, forward) and whose notes are rewritten by
//! scale-degree and octave transpose gates. Port of Aria Salvatrice's Solomon4/8/16
//! (GPL-3.0-or-later). The clipboard sequence import/export and LCD are UI matters.

use core::sync::atomic::{AtomicU64, Ordering};

use super::prng::Prng;
use super::quantizer::{quantize, quantize_sd, valid_notes_in_scale_key, KEY_NAMES, SCALE_NAMES};
use crate::dsp::crand::GlibcRand;
use crate::dsp::{crossfade, powf_std, rescale, ClockDivider, PulseGenerator, Random, SchmittTrigger};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const READ_WINDOW: f32 = 0.001;
const WINDOW_TIMEOUT: f32 = 0.002;
const OUTPUT_DIVIDER: u32 = 32;
const FUDGE: f32 = 0.001;

const STEP_QUEUE: i32 = 0;
const STEP_TELEPORT: i32 = 1;
const STEP_WALK: i32 = 2;
const STEP_BACK: i32 = 3;
const STEP_FORWARD: i32 = 4;

pub mod p {
    pub const KEY: usize = 0;
    pub const SCALE: usize = 1;
    pub const MIN: usize = 2;
    pub const MAX: usize = 3;
    pub const SLIDE: usize = 4;
    pub const TOTAL_NODES: usize = 5;
    pub const QUEUE_CLEAR_MODE: usize = 6;
    pub const REPEAT_MODE: usize = 7;
    pub const SAVE: usize = 8;
    pub const LOAD: usize = 9;
    /// Then per node: -1 sd buttons, +1 sd buttons, queue buttons (N each).
    pub const NODE: usize = 10;
}

pub mod i {
    pub const EXT_SCALE: usize = 0;
    pub const STEP_QUEUE: usize = 1;
    pub const STEP_TELEPORT: usize = 2;
    pub const STEP_WALK: usize = 3;
    pub const STEP_BACK: usize = 4;
    pub const STEP_FORWARD: usize = 5;
    pub const RESET: usize = 6;
    /// Then per node, N each: -1 sd, -2 sd, -3 sd, -1 oct, +1 sd, +2 sd, +3 sd, +1 oct, queue.
    pub const NODE: usize = 7;
}

const fn origin(model: &'static str) -> Origin {
    Origin { plugin: "AriaSalvatrice", model, license: "GPL-3.0-or-later", copyright: "Copyright (C) 2019-2020 Aria Salvatrice" }
}

const NODE_PARAM_NAMES: [&str; 3] = ["Node -1 scale degree", "Node +1 scale degree", "Node queue"];
const NODE_INPUT_NAMES: [&str; 9] =
    ["-1 sd", "-2 sd", "-3 sd", "-1 octave", "+1 sd", "+2 sd", "+3 sd", "+1 octave", "Queue"];
const NODE_OUTPUT_NAMES: [&str; 5] = ["Gate", "Random gate", "Latch", "Delay", "CV"];

const fn params<const P: usize>(n: usize) -> [ParamSpec; P] {
    let mut a = [ParamSpec::button(""); P];
    a[p::KEY] = ParamSpec::switch("Key", 0.0, 11.0, 0.0, &KEY_NAMES);
    a[p::SCALE] = ParamSpec::switch("Scale", 0.0, 16.0, 2.0, &SCALE_NAMES);
    a[p::MIN] = ParamSpec::knob("Minimum note", 1.0, 9.0, 3.0);
    a[p::MAX] = ParamSpec::knob("Maximum note", 1.0, 9.0, 5.0);
    a[p::SLIDE] = ParamSpec::knob("Slide", 0.0, 10.0, 0.0);
    a[p::TOTAL_NODES] = ParamSpec::knob("Total nodes", 1.0, n as f32, n as f32).snapped();
    a[p::QUEUE_CLEAR_MODE] = ParamSpec::switch("Clear queue after picking from it", 0.0, 1.0, 0.0, &["Off", "On"]);
    a[p::REPEAT_MODE] = ParamSpec::switch("Chance to walk or teleport to the current step", 0.0, 1.0, 0.0, &["Off", "On"]);
    a[p::SAVE] = ParamSpec::button("Save");
    a[p::LOAD] = ParamSpec::button("Load");
    let mut k = 0;
    while k < 3 {
        let mut j = 0;
        while j < n {
            a[p::NODE + k * n + j] = ParamSpec::button(NODE_PARAM_NAMES[k]);
            j += 1;
        }
        k += 1;
    }
    a
}

const fn inputs<const I: usize>(n: usize) -> [&'static str; I] {
    let mut a = [""; I];
    a[0] = "External scale";
    a[1] = "Step: queue";
    a[2] = "Step: teleport";
    a[3] = "Step: random walk";
    a[4] = "Step: back";
    a[5] = "Step: forward";
    a[6] = "Reset";
    let mut k = 0;
    while k < 9 {
        let mut j = 0;
        while j < n {
            a[i::NODE + k * n + j] = NODE_INPUT_NAMES[k];
            j += 1;
        }
        k += 1;
    }
    a
}

const fn outputs<const O: usize>(n: usize) -> [&'static str; O] {
    let mut a = [""; O];
    a[0] = "Trigger";
    a[1] = "CV";
    let mut k = 0;
    while k < 5 {
        let mut j = 0;
        while j < n {
            a[2 + k * n + j] = NODE_OUTPUT_NAMES[k];
            j += 1;
        }
        k += 1;
    }
    a
}

macro_rules! oracle_spec {
    ($name:ident, $n:expr, $id:expr, $title:expr, $model:expr, $hp:expr) => {
        pub static $name: ModuleSpec = ModuleSpec {
            id: $id,
            name: $title,
            family: "Augur",
            description: "Self-modifying quantised sequencer: triggers move between nodes, gates rewrite their notes",
            tags: &["sequencer", "quantizer", "random"],
            hp: $hp,
            params: &params::<{ 10 + 3 * $n }>($n),
            inputs: &inputs::<{ 7 + 9 * $n }>($n),
            outputs: &outputs::<{ 2 + 5 * $n }>($n),
            lights: 0,
            origin: origin($model),
        };
    };
}

oracle_spec!(ORACLE4_SPEC, 4, "europa.augur.oracle4", "Augur Oracle 4", "Solomon4", 20);
oracle_spec!(ORACLE8_SPEC, 8, "europa.augur.oracle8", "Augur Oracle 8", "Solomon8", 32);
oracle_spec!(ORACLE16_SPEC, 16, "europa.augur.oracle16", "Augur Oracle 16", "Solomon16", 56);

static INSTANCE: AtomicU64 = AtomicU64::new(0);

pub struct Solomon<const N: usize> {
    random_gate: bool,
    reset_step_config: bool,
    reset_load_config: bool,
    reset_quantize_config: bool,
    step_type: i32,
    current_node: usize,
    selected_queue_node: usize,
    read_window: f32,
    reset_delay: f32,
    window_timeout: f32,
    slide_duration: f32,
    slide_counter: f32,
    last_output: f32,
    scale: [bool; 12],
    step_triggers: [SchmittTrigger; 5],
    save_trigger: SchmittTrigger,
    load_trigger: SchmittTrigger,
    reset_trigger: SchmittTrigger,
    global_trigger: PulseGenerator,
    output_divider: ClockDivider,
    prng: Prng,
    /// The C library `rand()` stream behind upstream's `std::random_shuffle`.
    crand: GlibcRand,
    pub cv: [f32; N],
    pub saved_cv: [f32; N],
    pub queue: [bool; N],
    window_queue: [bool; N],
    pub delay: [bool; N],
    /// -1, -2, -3 sd, -1 oct, +1, +2, +3 sd, +1 oct.
    transposes: [[bool; N]; 8],
    latch: [bool; N],
    sub1_triggers: [SchmittTrigger; N],
    add1_triggers: [SchmittTrigger; N],
    queue_triggers: [SchmittTrigger; N],
}

pub type Oracle4 = Solomon<4>;
pub type Oracle8 = Solomon<8>;
pub type Oracle16 = Solomon<16>;

impl<const N: usize> Default for Solomon<N> {
    fn default() -> Self {
        // Instance 0 reproduces upstream's draws exactly (Rack's default seed, rand() seed 1);
        // later instances get their own streams so identical modules don't move in lockstep.
        let n = INSTANCE.fetch_add(1, Ordering::Relaxed);
        let mut rng = if n == 0 {
            Random::default()
        } else {
            Random::new(0x501_0000 ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15), 0x0AC1_E000 ^ n)
        };
        let mut prng = Prng::default();
        // GCC evaluates `prng.init(random::uniform(), random::uniform())` right to left.
        let seed2 = rng.uniform();
        let seed1 = rng.uniform();
        prng.init(seed1, seed2);
        Solomon {
            random_gate: false,
            reset_step_config: true,
            reset_load_config: true,
            reset_quantize_config: false,
            step_type: -1,
            current_node: 0,
            selected_queue_node: 0,
            read_window: -1.0,
            reset_delay: -1.0,
            window_timeout: 0.0,
            slide_duration: 0.0,
            slide_counter: 0.0,
            last_output: 0.0,
            scale: valid_notes_in_scale_key(2, 0),
            step_triggers: [SchmittTrigger::default(); 5],
            save_trigger: SchmittTrigger::default(),
            load_trigger: SchmittTrigger::default(),
            reset_trigger: SchmittTrigger::default(),
            global_trigger: PulseGenerator::default(),
            output_divider: ClockDivider::new(OUTPUT_DIVIDER),
            prng,
            crand: GlibcRand::new(1 + (n as i32 & 0x3fff_ffff)),
            cv: [0.0; N],
            saved_cv: [0.0; N],
            queue: [false; N],
            window_queue: [false; N],
            delay: [false; N],
            transposes: [[false; N]; 8],
            latch: [false; N],
            sub1_triggers: [SchmittTrigger::default(); N],
            add1_triggers: [SchmittTrigger::default(); N],
            queue_triggers: [SchmittTrigger::default(); N],
        }
    }
}

impl<const N: usize> Solomon<N> {
    fn total_nodes(io: &ModuleIo) -> usize {
        // Upstream trusts the knob range; clamped here so a bad patch value can't index out of bounds.
        (io.params[p::TOTAL_NODES] as usize).clamp(1, N)
    }

    fn queue_count(&self, io: &ModuleIo) -> usize {
        self.queue[..Self::total_nodes(io)].iter().filter(|&&q| q).count()
    }

    fn min_cv(io: &ModuleIo) -> f32 {
        let (mn, mx) = (io.params[p::MIN], io.params[p::MAX]);
        (if mn <= mx { mn } else { mx } - 4.0).clamp(-4.0, 5.85)
    }

    fn max_cv(io: &ModuleIo) -> f32 {
        let (mn, mx) = (io.params[p::MIN], io.params[p::MAX]);
        (if mn <= mx { mx } else { mn } - 4.0).clamp(-4.0, 5.85)
    }

    fn sub_sd(&mut self, io: &ModuleIo, node: usize, sd: usize) {
        if self.cv[node] > Self::max_cv(io) {
            self.cv[node] = Self::max_cv(io);
        }
        for _ in 0..sd {
            self.cv[node] = quantize_sd(self.cv[node], &self.scale, -1);
            if self.cv[node] < Self::min_cv(io) {
                self.cv[node] = quantize(Self::max_cv(io), &self.scale);
            }
        }
    }

    fn add_sd(&mut self, io: &ModuleIo, node: usize, sd: usize) {
        if self.cv[node] < Self::min_cv(io) {
            self.cv[node] = Self::min_cv(io);
        }
        for _ in 0..sd {
            self.cv[node] = quantize_sd(self.cv[node], &self.scale, 1);
            if self.cv[node] > Self::max_cv(io) {
                self.cv[node] = quantize(Self::min_cv(io), &self.scale);
            }
        }
    }

    fn sub_oct(&mut self, io: &ModuleIo, node: usize) {
        let (mn, mx) = (Self::min_cv(io), Self::max_cv(io));
        if self.cv[node] - 1.0 >= mn - FUDGE {
            self.cv[node] = quantize(self.cv[node] - 1.0, &self.scale);
        } else {
            let first = self.cv[node] - libm::floorf(self.cv[node]);
            let mut candidate = libm::floorf(mx) + first;
            if candidate <= mx + FUDGE && candidate >= mn - FUDGE {
                self.cv[node] = quantize(candidate, &self.scale);
            } else {
                candidate -= 1.0;
                if candidate <= mx + FUDGE && candidate >= mn - FUDGE {
                    self.cv[node] = quantize(candidate, &self.scale);
                }
            }
        }
    }

    fn add_oct(&mut self, io: &ModuleIo, node: usize) {
        let (mn, mx) = (Self::min_cv(io), Self::max_cv(io));
        if self.cv[node] + 1.0 <= mx + FUDGE {
            self.cv[node] = quantize(self.cv[node] + 1.0, &self.scale);
        } else {
            let first = self.cv[node] - libm::floorf(self.cv[node]);
            let mut candidate = libm::floorf(mn) + first;
            if candidate >= mn - FUDGE && candidate <= mx + FUDGE {
                self.cv[node] = quantize(candidate, &self.scale);
            } else {
                candidate += 1.0;
                if candidate >= mn - FUDGE && candidate <= mx + FUDGE {
                    self.cv[node] = quantize(candidate, &self.scale);
                }
            }
        }
    }

    fn quantize_pitches(&mut self) {
        for k in 0..N {
            self.cv[k] = quantize(self.cv[k], &self.scale);
        }
    }

    fn step_input(&mut self, io: &ModuleIo) -> i32 {
        if self.window_timeout > WINDOW_TIMEOUT {
            // Upstream evaluates in order and stops at the first hit (later triggers keep their state).
            if self.step_triggers[0].process(io.inputs[i::STEP_QUEUE].voltage_sum()) && self.queue_count(io) > 0 {
                return STEP_QUEUE;
            }
            for (k, port) in [i::STEP_TELEPORT, i::STEP_WALK, i::STEP_BACK, i::STEP_FORWARD].into_iter().enumerate() {
                if self.step_triggers[k + 1].process(io.inputs[port].voltage_sum()) {
                    return k as i32 + 1;
                }
            }
        }
        -1
    }

    fn apply_queue(&mut self, io: &ModuleIo) {
        if self.step_type == STEP_QUEUE {
            let mut valid = [0usize; N];
            let mut n = 0;
            for k in 0..Self::total_nodes(io) {
                if self.queue[k] {
                    valid[n] = k;
                    n += 1;
                }
            }
            self.crand.random_shuffle(&mut valid[..n]);
            // step_input only reports a queue step when something is queued.
            self.selected_queue_node = valid[0];
            self.queue[self.selected_queue_node] = false;
        }
        if io.params[p::QUEUE_CLEAR_MODE] == 1.0 {
            self.queue = [false; N];
        }
        for k in 0..N {
            if !self.queue[k] {
                self.queue[k] = self.window_queue[k];
            }
        }
        self.window_queue = [false; N];
    }

    fn apply_transposes(&mut self, io: &ModuleIo) {
        for k in 0..N {
            let t: [bool; 8] = core::array::from_fn(|x| self.transposes[x][k]);
            if t[0] {
                self.sub_sd(io, k, 1);
            }
            if t[1] {
                self.sub_sd(io, k, 2);
            }
            if t[2] {
                self.sub_sd(io, k, 3);
            }
            if t[3] {
                self.sub_oct(io, k);
            }
            if t[4] {
                self.add_sd(io, k, 1);
            }
            if t[5] {
                self.add_sd(io, k, 2);
            }
            if t[6] {
                self.add_sd(io, k, 3);
            }
            if t[7] {
                self.add_oct(io, k);
            }
        }
        self.transposes = [[false; N]; 8];
    }

    fn apply_step(&mut self, io: &ModuleIo) {
        let total = Self::total_nodes(io);
        let repeat = io.params[p::REPEAT_MODE];
        match self.step_type {
            STEP_QUEUE => self.current_node = self.selected_queue_node,
            STEP_TELEPORT => {
                if total > 1 {
                    let mut valid = [0usize; N];
                    let mut n = 0;
                    for k in 0..total {
                        if repeat != 0.0 || k != self.current_node {
                            valid[n] = k;
                            n += 1;
                        }
                    }
                    self.crand.random_shuffle(&mut valid[..n]);
                    self.current_node = valid[0];
                } else {
                    self.current_node = 0;
                }
            }
            STEP_WALK => {
                if repeat == 1.0 && self.prng.uniform() < 1.0 / 3.0 {
                    // Repeat the current node.
                } else if self.prng.uniform() >= 0.5 {
                    self.current_node = if self.current_node >= total - 1 { 0 } else { self.current_node + 1 };
                } else {
                    self.current_node = if self.current_node == 0 { total - 1 } else { self.current_node - 1 };
                }
            }
            STEP_BACK => self.current_node = if self.current_node == 0 { total - 1 } else { self.current_node - 1 },
            STEP_FORWARD => self.current_node = if self.current_node >= total - 1 { 0 } else { self.current_node + 1 },
            _ => {}
        }
    }

    fn process_step(&mut self, io: &ModuleIo) {
        self.last_output = self.cv[self.current_node];
        self.apply_transposes(io);
        self.apply_queue(io);
        self.delay = [false; N];
        self.delay[self.current_node] = true;
        self.apply_step(io);
        self.latch[self.current_node] = !self.latch[self.current_node];
        self.random_gate = self.prng.uniform() >= 0.5;
        self.global_trigger.trigger(1e-3);
        self.step_type = -1;
        self.slide_counter = 0.0;
    }

    fn send_outputs(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let trig = self.global_trigger.process(args.sample_time);
        io.outputs[0].set_voltage(if trig { 10.0 } else { 0.0 }, 0);
        let mut output = self.cv[self.current_node];
        if self.slide_duration > 0.0 && self.slide_duration > self.slide_counter {
            output = crossfade(self.last_output, output, self.slide_counter / self.slide_duration);
            self.slide_counter += args.sample_time * OUTPUT_DIVIDER as f32;
        }
        io.outputs[1].set_voltage(output, 0);
        for k in 0..N {
            let cur = k == self.current_node;
            io.outputs[2 + 3 * N + k].set_voltage(if self.delay[k] { 10.0 } else { 0.0 }, 0);
            io.outputs[2 + 4 * N + k].set_voltage(self.cv[k], 0);
            io.outputs[2 + k].set_voltage(if cur { 10.0 } else { 0.0 }, 0);
            io.outputs[2 + N + k].set_voltage(if cur && self.random_gate { 10.0 } else { 0.0 }, 0);
            io.outputs[2 + 2 * N + k].set_voltage(if cur && self.latch[k] { 10.0 } else { 0.0 }, 0);
        }
    }
}

impl<const N: usize> RackModule for Solomon<N> {
    fn spec(&self) -> &'static ModuleSpec {
        match N {
            4 => &ORACLE4_SPEC,
            8 => &ORACLE8_SPEC,
            _ => &ORACLE16_SPEC,
        }
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.reset_trigger.process(io.inputs[i::RESET].voltage_sum()) {
            self.reset_delay = 0.0;
            if self.reset_load_config {
                self.cv = self.saved_cv;
            }
            if self.reset_step_config {
                self.current_node = 0;
            }
            if self.reset_quantize_config {
                self.quantize_pitches();
            }
        }
        if self.reset_delay >= 0.0 {
            self.reset_delay += args.sample_time;
            if self.reset_delay >= 0.001 {
                self.reset_delay = -1.0;
            } else {
                return;
            }
        }

        if self.read_window < 0.0 {
            self.step_type = self.step_input(io);
            if self.step_type >= 0 {
                self.read_window = 0.0;
            }
            if self.window_timeout < WINDOW_TIMEOUT {
                self.window_timeout += args.sample_time;
            }
        }
        if self.read_window >= 0.0 && self.read_window < READ_WINDOW {
            for k in 0..N {
                if io.inputs[i::NODE + 8 * N + k].voltage_sum() > 0.0 {
                    self.window_queue[k] = true;
                }
                for t in 0..8 {
                    if io.inputs[i::NODE + t * N + k].voltage_sum() > 0.0 {
                        self.transposes[t][k] = true;
                    }
                }
            }
            self.read_window += args.sample_time;
        }
        if self.read_window >= READ_WINDOW {
            self.process_step(io);
            self.read_window = -1.0;
        }

        if self.output_divider.process() {
            self.send_outputs(io, args);
            // updateScale
            if io.inputs[i::EXT_SCALE].is_connected() {
                for k in 0..12 {
                    self.scale[k] = io.inputs[i::EXT_SCALE].voltage(k) > 0.1;
                }
            } else {
                self.scale = valid_notes_in_scale_key(io.params[p::SCALE] as i32, io.params[p::KEY] as i32);
            }
            // updateSlide
            let s = io.params[p::SLIDE];
            self.slide_duration =
                if s > 0.00001 { powf_std(10.0, rescale(s, 0.0, 10.0, -3.0, 1.0)) } else { 0.0 };
            for k in 0..N {
                if self.sub1_triggers[k].process(io.params[p::NODE + k]) {
                    self.sub_sd(io, k, 1);
                }
                if self.add1_triggers[k].process(io.params[p::NODE + N + k]) {
                    self.add_sd(io, k, 1);
                }
            }
            for k in 0..N {
                if self.queue_triggers[k].process(io.params[p::NODE + 2 * N + k]) {
                    self.queue[k] = !self.queue[k];
                }
            }
            if self.load_trigger.process(io.params[p::LOAD]) {
                self.cv = self.saved_cv;
            }
            if self.save_trigger.process(io.params[p::SAVE]) {
                self.saved_cv = self.cv;
            }
        }
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.cv = [0.0; N];
        self.saved_cv = [0.0; N];
        self.queue = [false; N];
        self.window_queue = [false; N];
        self.delay = [false; N];
        self.transposes = [[false; N]; 8];
        self.latch = [false; N];
        self.reset_delay = 0.0;
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "currentNode": self.current_node,
            "resetStepConfig": self.reset_step_config,
            "resetLoadConfig": self.reset_load_config,
            "resetQuantizeConfig": self.reset_quantize_config,
            "scale": self.scale.to_vec(),
            "cv": self.cv.to_vec(),
            "savedCv": self.saved_cv.to_vec(),
            "queue": self.queue.to_vec(),
            "delay": self.delay.to_vec(),
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let real = |v: &serde_json::Value| if v.is_f64() { v.as_f64().unwrap_or(0.0) as f32 } else { 0.0 };
        let boolean = |v: &serde_json::Value| v.as_bool() == Some(true);
        if let Some(v) = j.get("currentNode") {
            // Upstream accepts any value (out-of-range reads are undefined); kept in range here.
            self.current_node = (v.as_i64().unwrap_or(0).max(0) as usize).min(N - 1);
        }
        if let Some(v) = j.get("resetStepConfig") {
            self.reset_step_config = boolean(v);
        }
        if let Some(v) = j.get("resetLoadConfig") {
            self.reset_load_config = boolean(v);
        }
        if let Some(v) = j.get("resetQuantizeConfig") {
            self.reset_quantize_config = boolean(v);
        }
        if let Some(a) = j.get("scale") {
            for k in 0..12 {
                if let Some(v) = a.get(k) {
                    self.scale[k] = boolean(v);
                }
            }
        }
        for k in 0..N {
            if let Some(v) = j.get("cv").and_then(|a| a.get(k)) {
                self.cv[k] = real(v);
            }
            if let Some(v) = j.get("savedCv").and_then(|a| a.get(k)) {
                self.saved_cv[k] = real(v);
            }
            if let Some(v) = j.get("queue").and_then(|a| a.get(k)) {
                self.queue[k] = boolean(v);
            }
            if let Some(v) = j.get("delay").and_then(|a| a.get(k)) {
                self.delay[k] = boolean(v);
            }
        }
    }
}
