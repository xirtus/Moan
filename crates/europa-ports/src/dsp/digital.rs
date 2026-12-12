// SPDX-License-Identifier: GPL-3.0-or-later
//! Rack `dsp/digital.hpp`: triggers, pulse generator, timer, clock divider.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tri {
    Low,
    High,
    Uninit,
}

/// Rack `BooleanTrigger`.
#[derive(Clone, Copy, Debug)]
pub struct BooleanTrigger(Tri);

impl Default for BooleanTrigger {
    fn default() -> Self {
        BooleanTrigger(Tri::Uninit)
    }
}

impl BooleanTrigger {
    pub fn reset(&mut self) {
        self.0 = Tri::Uninit;
    }
    pub fn process(&mut self, x: bool) -> bool {
        let t = self.0 == Tri::Low && x;
        self.0 = if x { Tri::High } else { Tri::Low };
        t
    }
    /// Rack 2's float trigger starts in the high state, so an untouched trigger reads high.
    pub fn is_high(&self) -> bool {
        self.0 != Tri::Low
    }
}

/// Trigger event (Rack `SchmittTrigger::Event`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    None,
    Triggered,
    Untriggered,
}

/// Rack scalar `SchmittTrigger` (starts uninitialised).
#[derive(Clone, Copy, Debug)]
pub struct SchmittTrigger(Tri);

impl Default for SchmittTrigger {
    fn default() -> Self {
        SchmittTrigger(Tri::Uninit)
    }
}

impl SchmittTrigger {
    pub fn reset(&mut self) {
        self.0 = Tri::Uninit;
    }
    /// Thresholds 0 / 1 V.
    #[inline]
    pub fn process(&mut self, x: f32) -> bool {
        self.process_th(x, 0.0, 1.0)
    }
    #[inline]
    pub fn process_th(&mut self, x: f32, lo: f32, hi: f32) -> bool {
        self.event_th(x, lo, hi) == Edge::Triggered
    }
    pub fn event_th(&mut self, x: f32, lo: f32, hi: f32) -> Edge {
        match self.0 {
            Tri::Low if x >= hi => {
                self.0 = Tri::High;
                Edge::Triggered
            }
            Tri::High if x <= lo => {
                self.0 = Tri::Low;
                Edge::Untriggered
            }
            Tri::Uninit if x >= hi => {
                self.0 = Tri::High;
                Edge::None
            }
            Tri::Uninit if x <= lo => {
                self.0 = Tri::Low;
                Edge::None
            }
            _ => Edge::None,
        }
    }
    /// Rack 2's float trigger starts in the high state, so an untouched trigger reads high.
    pub fn is_high(&self) -> bool {
        self.0 != Tri::Low
    }
}

/// One lane of Rack's SIMD `TSchmittTrigger<float_4>`, which starts HIGH (so a high input at
/// startup does not fire).
#[derive(Clone, Copy, Debug)]
pub struct SchmittTriggerLane(bool);

impl Default for SchmittTriggerLane {
    fn default() -> Self {
        SchmittTriggerLane(true)
    }
}

impl SchmittTriggerLane {
    pub fn reset(&mut self) {
        self.0 = true;
    }
    #[inline]
    pub fn process_th(&mut self, x: f32, lo: f32, hi: f32) -> bool {
        let on = x >= hi;
        let off = x <= lo;
        let t = !self.0 && on;
        self.0 = on || (self.0 && !off);
        t
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> bool {
        self.process_th(x, 0.0, 1.0)
    }
    pub fn is_high(&self) -> bool {
        self.0
    }
}

/// Rack `PulseGenerator`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PulseGenerator {
    pub remaining: f32,
}

impl PulseGenerator {
    pub fn reset(&mut self) {
        self.remaining = 0.0;
    }
    #[inline]
    pub fn process(&mut self, dt: f32) -> bool {
        if self.remaining > 0.0 {
            self.remaining -= dt;
            true
        } else {
            false
        }
    }
    pub fn is_high(&self) -> bool {
        self.remaining > 0.0
    }
    pub fn trigger(&mut self, duration: f32) {
        if duration > self.remaining {
            self.remaining = duration;
        }
    }
}

/// Rack `Timer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timer {
    pub time: f32,
}

impl Timer {
    pub fn reset(&mut self) {
        self.time = 0.0;
    }
    pub fn process(&mut self, dt: f32) -> f32 {
        self.time += dt;
        self.time
    }
}

/// Rack `ClockDivider`.
#[derive(Clone, Copy, Debug)]
pub struct ClockDivider {
    pub clock: u32,
    pub division: u32,
}

impl Default for ClockDivider {
    fn default() -> Self {
        ClockDivider { clock: 0, division: 1 }
    }
}

impl ClockDivider {
    pub fn new(division: u32) -> Self {
        ClockDivider { clock: 0, division }
    }
    pub fn reset(&mut self) {
        self.clock = 0;
    }
    #[inline]
    pub fn process(&mut self) -> bool {
        self.clock += 1;
        if self.clock >= self.division {
            self.clock = 0;
            true
        } else {
            false
        }
    }
}
