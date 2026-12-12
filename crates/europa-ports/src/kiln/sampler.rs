// SPDX-License-Identifier: GPL-3.0-or-later
//! Kiln sample voices: ports of WSTD-Drums / DrumKit `BassDrum9`, `SnareDrumN`, `ClosedHiHat`,
//! `OpenHiHat`, `DMX`, `CR78` and `Tomi` (CC0-1.0). Two voices per module, each with a sample
//! selector, playback speed and gate; the open hat adds a choke gate with a release time.
//! Kept from upstream: selector positions 0 and 1 both play the first sample and the last
//! sample of each bank is never reached; the port layout leaves unused upstream slots blank.

use super::samples::{BD9, CLOSEDHH, CR78, DMX, OPENHH, SNARE, TOMI};
use super::{cvtt, param_value, Cv, DrumSample, Envelope, SampleCtx, WSTD};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const MAX: usize = 16;
const DRUM: usize = 0;
const TUNE: usize = MAX;
const CHOKE: usize = 2 * MAX;
const IN_DRUM: usize = 0;
const IN_GATE: usize = MAX;
const IN_TUNE: usize = 2 * MAX;
const IN_CHOKE_CV: usize = 3 * MAX;
const IN_CHOKE_GATE: usize = 4 * MAX;

struct Kind {
    bank: &'static [DrumSample],
    /// `sampleId`'s upper bound (not always the knob's).
    id_high: f32,
    open_hat: bool,
}

static KINDS: [Kind; 7] = [
    Kind { bank: &BD9, id_high: 15.0, open_hat: false },
    Kind { bank: &SNARE, id_high: 15.0, open_hat: false },
    Kind { bank: &CLOSEDHH, id_high: 14.0, open_hat: false },
    Kind { bank: &OPENHH, id_high: 14.0, open_hat: true },
    Kind { bank: &DMX, id_high: 15.0, open_hat: false },
    Kind { bank: &CR78, id_high: 15.0, open_hat: false },
    Kind { bank: &TOMI, id_high: 15.0, open_hat: false },
];

const fn params<const N: usize>(max: f32, def: f32) -> [ParamSpec; N] {
    let mut a = [ParamSpec::knob("", 0.0, 1.0, 0.0); N];
    a[DRUM] = ParamSpec::knob("Sample 1", 0.0, max, def).snapped();
    a[DRUM + 1] = ParamSpec::knob("Sample 2", 0.0, max, def).snapped();
    a[TUNE] = ParamSpec::knob("Playback speed 1", 0.2, 1.8, 1.0).unit("x", 0.0, 1.0, 0.0);
    a[TUNE + 1] = ParamSpec::knob("Playback speed 2", 0.2, 1.8, 1.0).unit("x", 0.0, 1.0, 0.0);
    if N > CHOKE {
        a[CHOKE] = ParamSpec::knob("Choke time 1", 0.05, 0.5, 0.255).unit(" s", 0.0, 1.0, 0.0);
        a[CHOKE + 1] = ParamSpec::knob("Choke time 2", 0.05, 0.5, 0.255).unit(" s", 0.0, 1.0, 0.0);
    }
    a
}

const fn inputs<const N: usize>() -> [&'static str; N] {
    let mut a = [""; N];
    a[IN_DRUM] = "Sample CV 1";
    a[IN_DRUM + 1] = "Sample CV 2";
    a[IN_GATE] = "Gate 1";
    a[IN_GATE + 1] = "Gate 2";
    a[IN_TUNE] = "Speed CV 1";
    a[IN_TUNE + 1] = "Speed CV 2";
    if N > IN_CHOKE_CV {
        a[IN_CHOKE_CV] = "Choke time CV 1";
        a[IN_CHOKE_CV + 1] = "Choke time CV 2";
        a[IN_CHOKE_GATE] = "Choke 1";
        a[IN_CHOKE_GATE + 1] = "Choke 2";
    }
    a
}

const OUTPUTS: [&str; MAX] = {
    let mut a = [""; MAX];
    a[0] = "Out 1";
    a[1] = "Out 2";
    a
};

static P_BD9: [ParamSpec; 32] = params(15.0, 7.0);
static P_CHH: [ParamSpec; 32] = params(14.0, 7.0);
static P_OHH: [ParamSpec; 50] = params(13.0, 7.0);
static P_TOMI: [ParamSpec; 32] = params(13.0, 7.0);
static P_CR78: [ParamSpec; 32] = params(6.0, 3.0);
static P_DMX: [ParamSpec; 32] = params(11.0, 5.0);
static I_STD: [&str; 48] = inputs();
static I_OHH: [&str; 84] = inputs();

macro_rules! spec {
    ($name:ident, $id:literal, $title:literal, $desc:literal, $model:literal, $p:ident, $i:ident) => {
        pub static $name: ModuleSpec = ModuleSpec {
            id: $id,
            name: $title,
            family: "Kiln",
            description: $desc,
            tags: &["drum", "sampler"],
            hp: 4,
            params: &$p,
            inputs: &$i,
            outputs: &OUTPUTS,
            lights: 0,
            origin: Origin { model: $model, ..WSTD },
        };
    };
}

spec!(KICK9_SPEC, "europa.kiln.kick9", "Kiln Kick Nine", "Two sampled analog bass drums (16 hits) with speed and gate", "BassDrum9", P_BD9, I_STD);
spec!(SNARE_SPEC, "europa.kiln.snare", "Kiln Snare", "Two sampled snares (16 hits) with speed and gate", "SnareDrumN", P_BD9, I_STD);
spec!(CLOSED_HAT_SPEC, "europa.kiln.closed_hat", "Kiln Closed Hat", "Two sampled closed hi-hats (15 hits) with speed and gate", "ClosedHiHat", P_CHH, I_STD);
spec!(OPEN_HAT_SPEC, "europa.kiln.open_hat", "Kiln Open Hat", "Two sampled open hi-hats (14 hits) with speed, gate and choke", "OpenHiHat", P_OHH, I_OHH);
spec!(EIGHTIES_SPEC, "europa.kiln.eighties", "Kiln Eighties Kit", "Two voices over 12 early-80s digital drum machine hits", "DMX", P_DMX, I_STD);
spec!(RHYTHM_BOX_SPEC, "europa.kiln.rhythm_box", "Kiln Rhythm Box", "Two voices over 7 late-70s preset rhythm box hits", "CR78", P_CR78, I_STD);
spec!(TOMS_SPEC, "europa.kiln.toms", "Kiln Toms", "Two sampled toms (14 hits) with speed and gate", "Tomi", P_TOMI, I_STD);

static SPECS: [&ModuleSpec; 7] = [&KICK9_SPEC, &SNARE_SPEC, &CLOSED_HAT_SPEC, &OPEN_HAT_SPEC, &EIGHTIES_SPEC, &RHYTHM_BOX_SPEC, &TOMS_SPEC];

pub type Kick9 = Sampler<0>;
pub type Snare = Sampler<1>;
pub type ClosedHat = Sampler<2>;
pub type OpenHat = Sampler<3>;
pub type Eighties = Sampler<4>;
pub type RhythmBox = Sampler<5>;
pub type Toms = Sampler<6>;

pub struct Sampler<const K: usize> {
    cv: [Cv; 2],
    ctx: [SampleCtx; 2],
    envelope: [Envelope; 2],
    choke_cv: [Cv; 2],
    choking: [bool; 2],
}

impl<const K: usize> Default for Sampler<K> {
    fn default() -> Self {
        let mut env = Envelope::default();
        env.set_attack_time(1.0);
        env.set_decay_time(1.0);
        env.set_sustain_time(1.0);
        env.set_sustain_level(1.0);
        Sampler { cv: [Cv::new(0.5); 2], ctx: [SampleCtx::default(); 2], envelope: [env; 2], choke_cv: [Cv::new(0.5); 2], choking: [false; 2] }
    }
}

impl<const K: usize> Sampler<K> {
    fn sample_id(io: &ModuleIo, which: usize) -> u8 {
        let k = &KINDS[K];
        let s = param_value(io, DRUM + which, IN_DRUM + which, 0.0, k.id_high);
        if s >= k.bank.len() as f32 || s < 0.0 {
            return 0;
        }
        cvtt(s) as u8
    }
    fn get_sample(current: u8) -> &'static DrumSample {
        let bank = KINDS[K].bank;
        if current < 1 || current as usize >= bank.len() {
            &bank[0]
        } else {
            &bank[current as usize - 1]
        }
    }
}

impl<const K: usize> RackModule for Sampler<K> {
    fn spec(&self) -> &'static ModuleSpec {
        SPECS[K]
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let open_hat = KINDS[K].open_hat;
        for i in 0..2 {
            if io.inputs[IN_GATE + i].is_connected() {
                self.cv[i].update(io.inputs[IN_GATE + i].voltages[0]);
                if self.cv[i].new_trigger() {
                    self.ctx[i].reset();
                    self.choking[i] = false;
                }
            }
            if open_hat && io.inputs[IN_CHOKE_GATE + i].is_connected() {
                self.choke_cv[i].update(io.inputs[IN_CHOKE_GATE + i].voltages[0]);
                if self.choke_cv[i].new_trigger() {
                    self.choking[i] = true;
                    self.envelope[i].trigger();
                }
            }
            if io.outputs[i].is_connected() {
                let which = Self::sample_id(io, i);
                self.ctx[i].sample = Some(Self::get_sample(which));
                let cv = if io.inputs[IN_TUNE + i].is_connected() { io.inputs[IN_TUNE + i].voltages[0] } else { 0.0 };
                let tune = (io.params[TUNE + i] + cv).clamp(0.2, 1.8);
                let mut out = self.ctx[i].step(tune, args.sample_rate);
                if open_hat {
                    let choke = if !self.choking[i] {
                        1.0
                    } else {
                        let t = param_value(io, CHOKE + i, IN_CHOKE_CV + i, 0.01, 0.5);
                        self.envelope[i].set_release_time((args.sample_rate as u32) as f32 * t);
                        self.envelope[i].step()
                    };
                    out *= choke;
                }
                io.outputs[i].voltages[0] = out;
            }
        }
    }
}
