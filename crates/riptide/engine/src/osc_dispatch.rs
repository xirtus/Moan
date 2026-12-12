// SPDX-License-Identifier: GPL-3.0-or-later
//! Oscillator slot: the Rust form of Surge XT `spawn_osc` placement-new into a voice's
//! oscillator buffer (Surge XT, GPL-3.0-or-later, (c) Surge Synth Team).
//!
//! Every oscillator algorithm is one variant, so a voice holds its three oscillators inline and
//! switching type never touches the heap. The exceptions are the string model, whose two
//! 16384-sample delay lines (about 131 KB), and the twist model (about 150 KB), are boxed so every voice doesn't carry them; it
//! allocates once when an oscillator is switched to it, like Surge's own per-voice buffers.
use symp_riptide_core::consts::{OscType, BLOCK_SIZE_OS};
use symp_riptide_core::osc::{OscCtx, Oscillator};
use symp_riptide_core::storage::Storage;

/// Output for a slot with no algorithm.
static SILENCE: [f32; BLOCK_SIZE_OS] = [0.0; BLOCK_SIZE_OS];

macro_rules! osc_slot {
    ($( $var:ident => $ty:path ),* $(,)?) => {
        #[allow(clippy::large_enum_variant)]
        pub enum OscSlot {
            Empty,
            $( $var($ty), )*
        }

        impl OscSlot {
            /// Surge `spawn_osc`: build the algorithm for `t` (not yet initialised).
            pub fn spawn(t: OscType, storage: &Storage) -> OscSlot {
                match t {
                    $( OscType::$var => OscSlot::$var(<$ty>::new(storage)), )*
                    #[allow(unreachable_patterns)]
                    _ => OscSlot::Empty,
                }
            }

            #[inline]
            pub fn get(&mut self) -> Option<&mut dyn Oscillator> {
                match self {
                    OscSlot::Empty => None,
                    $( OscSlot::$var(o) => Some(o as &mut dyn Oscillator), )*
                }
            }

            #[inline]
            pub fn get_ref(&self) -> Option<&dyn Oscillator> {
                match self {
                    OscSlot::Empty => None,
                    $( OscSlot::$var(o) => Some(o as &dyn Oscillator), )*
                }
            }
        }
    };
}

osc_slot! {
    Classic => symp_riptide_osc_a::ClassicOscillator,
    Modern => symp_riptide_osc_a::ModernOscillator,
    Wavetable => symp_riptide_osc_a::WavetableOscillator,
    Window => symp_riptide_osc_a::WindowOscillator,
    AudioInput => symp_riptide_osc_a::AudioInputOscillator,
    Sine => symp_riptide_osc_b::SineOscillator,
    Fm2 => symp_riptide_osc_b::Fm2Oscillator,
    Fm3 => symp_riptide_osc_b::Fm3Oscillator,
    ShNoise => symp_riptide_osc_b::SampleAndHoldOscillator,
    Alias => symp_riptide_osc_b::AliasOscillator,
    String => BoxedString,
    Twist => BoxedTwist,
}

/// The twist oscillator (about 150 KB of engine state and shared RAM) on the heap.
pub struct BoxedTwist(alloc::boxed::Box<symp_riptide_twist::TwistOscillator>);

impl BoxedTwist {
    pub fn new(storage: &Storage) -> Self {
        BoxedTwist(alloc::boxed::Box::new(symp_riptide_twist::TwistOscillator::new(storage)))
    }
}

impl Oscillator for BoxedTwist {
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nzid: bool) {
        self.0.init(ctx, pitch, is_display, nzid)
    }
    fn retrigger(&mut self, ctx: &OscCtx, pitch: f32, nzid: bool, reset_phase: bool) {
        self.0.retrigger(ctx, pitch, nzid, reset_phase)
    }
    fn process_block(&mut self, ctx: &OscCtx, pitch: f32, drift: f32, stereo: bool, fm: Option<&[f32; BLOCK_SIZE_OS]>, fm_depth: f32) {
        self.0.process_block(ctx, pitch, drift, stereo, fm, fm_depth)
    }
    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        self.0.output()
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        self.0.output_r()
    }
    fn set_gate(&mut self, gate: bool) {
        self.0.set_gate(gate)
    }
}

/// The string oscillator on the heap.
pub struct BoxedString(alloc::boxed::Box<symp_riptide_osc_b::StringOscillator>);

impl BoxedString {
    pub fn new(storage: &Storage) -> Self {
        BoxedString(alloc::boxed::Box::new(symp_riptide_osc_b::StringOscillator::new(storage)))
    }
}

impl Oscillator for BoxedString {
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nzid: bool) {
        self.0.init(ctx, pitch, is_display, nzid)
    }
    fn retrigger(&mut self, ctx: &OscCtx, pitch: f32, nzid: bool, reset_phase: bool) {
        self.0.retrigger(ctx, pitch, nzid, reset_phase)
    }
    fn process_block(&mut self, ctx: &OscCtx, pitch: f32, drift: f32, stereo: bool, fm: Option<&[f32; BLOCK_SIZE_OS]>, fm_depth: f32) {
        self.0.process_block(ctx, pitch, drift, stereo, fm, fm_depth)
    }
    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        self.0.output()
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        self.0.output_r()
    }
    fn set_gate(&mut self, gate: bool) {
        self.0.set_gate(gate)
    }
}

impl OscSlot {
    pub fn is_some(&self) -> bool {
        !matches!(self, OscSlot::Empty)
    }

    pub fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        self.get_ref().map(|o| o.output()).unwrap_or(&SILENCE)
    }

    pub fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        self.get_ref().map(|o| o.output_r()).unwrap_or(&SILENCE)
    }

    pub fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nzid: bool) {
        if let Some(o) = self.get() {
            o.init(ctx, pitch, is_display, nzid);
        }
    }

    pub fn retrigger(&mut self, ctx: &OscCtx, pitch: f32, nzid: bool, reset_phase: bool) {
        if let Some(o) = self.get() {
            o.retrigger(ctx, pitch, nzid, reset_phase);
        }
    }

    pub fn set_gate(&mut self, g: bool) {
        if let Some(o) = self.get() {
            o.set_gate(g);
        }
    }

    pub fn process_block(&mut self, ctx: &OscCtx, pitch: f32, drift: f32, stereo: bool, fm: Option<&[f32; BLOCK_SIZE_OS]>, fm_depth: f32) {
        if let Some(o) = self.get() {
            o.process_block(ctx, pitch, drift, stereo, fm, fm_depth);
        }
    }
}
