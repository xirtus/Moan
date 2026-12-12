// SPDX-License-Identifier: GPL-3.0-or-later
//! Atelier Spectral Window: scrolling spectrogram of the input; the energy inside a box the
//! player draws on it (a frequency band over a span of recent frames) comes out as CV.
//! Port of Bidoo fLAME. The FFT matches pffft to float precision, not bit for bit.

use alloc::vec;
use alloc::vec::Vec;

use crate::dsp::fft::RealFft;
use crate::dsp::SchmittTrigger;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

/// Rows of spectrogram history.
pub const DEPTH: usize = 256;
/// Display width the box coordinates refer to.
pub const DISPLAY_WIDTH: f32 = 130.0;
const OSAMP: usize = 2;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.atelier.spectral_window",
    name: "Atelier Spectral Window",
    family: "Atelier",
    description: "Spectrogram display; the energy in a box you draw over it becomes a control voltage",
    tags: &["visual", "analysis", "envelope follower"],
    hp: 10,
    params: &[
        ParamSpec::button("512-point FFT"),
        ParamSpec::button("1024-point FFT"),
        ParamSpec::button("2048-point FFT"),
        ParamSpec::button("Yellow"),
        ParamSpec::button("Blue"),
        ParamSpec::button("Green"),
    ],
    inputs: &["In"],
    outputs: &["CV"],
    lights: 6,
    origin: super::origin("fLAME"),
};

/// Upstream `FfftAnalysis`: windowed, 2x overlapped magnitude spectra.
struct Analysis {
    n: usize,
    fft: RealFft,
    fifo: Vec<f32>,
    work: Vec<f32>,
    out: Vec<f32>,
    rover: usize,
}

impl Analysis {
    fn new(n: usize) -> Self {
        Analysis { n, fft: RealFft::new(n), fifo: vec![0.0; n], work: vec![0.0; n], out: vec![0.0; n], rover: 0 }
    }

    /// Runs one block of `n` samples, pushing each new spectrum row and band sum to the front.
    fn process(&mut self, input: &[f32], rows: &mut Vec<Vec<f32>>, sums: &mut Vec<f32>, min: i64, max: i64) {
        let n = self.n;
        let step = n / OSAMP;
        let latency = n - step;
        let inv = (1.0f32 / n as f32) as f64;
        for &x in input.iter().take(n) {
            self.fifo[self.rover] = x;
            self.rover += 1;
            if self.rover >= n {
                self.rover = latency;
                for k in 0..n {
                    let w = -0.5 * libm::cos((2.0f32 as f64 * core::f64::consts::PI) * k as f64 * inv) + 0.5;
                    self.work[k] = (self.fifo[k] as f64 * w) as f32;
                }
                self.fft.rfft(&self.work, &mut self.out);
                let mut sum = 0.0f32;
                let mut row = vec![0.0f32; n / 2];
                for k in 0..=n / 2 {
                    // Upstream reads two floats past the spectrum for the Nyquist bin; zero here.
                    let (re, im) = if k < n / 2 { (self.out[2 * k] as f64, self.out[2 * k + 1] as f64) } else { (0.0, 0.0) };
                    let magn = 2.0 * libm::sqrt(re * re + im * im);
                    if k < n / 2 {
                        row[k] = magn as f32;
                    }
                    if k as i64 >= min && k as i64 <= max {
                        sum = (sum as f64 + magn) as f32;
                    }
                }
                rows.rotate_right(1);
                rows[0] = row;
                sums.rotate_right(1);
                sums[0] = sum;
                self.fifo.copy_within(step..n, 0);
            }
        }
    }
}

pub struct Flame {
    pub n: usize,
    analysis: Analysis,
    /// Spectrogram history, newest first: `DEPTH` rows of `n / 2` magnitudes.
    pub rows: Vec<Vec<f32>>,
    window_sum: Vec<f32>,
    in_buffer: Vec<f32>,
    /// Selection box in display units (x over `DISPLAY_WIDTH`, y over `DEPTH`).
    pub x_box: f32,
    pub y_box: f32,
    pub w_box: f32,
    pub h_box: f32,
    running_sum: f32,
    init_running_sum: bool,
    size_trigger: SchmittTrigger,
    colour_triggers: [SchmittTrigger; 3],
    pub colour_scheme: i32,
}

impl Default for Flame {
    fn default() -> Self {
        let n = 1024;
        Flame {
            n,
            analysis: Analysis::new(n),
            rows: vec![vec![0.0; n / 2]; DEPTH],
            window_sum: vec![0.0; DEPTH],
            in_buffer: Vec::with_capacity(2048),
            // Upstream leaves the box uninitialised until it is drawn or loaded.
            x_box: 0.0,
            y_box: 0.0,
            w_box: 0.0,
            h_box: 0.0,
            running_sum: 0.0,
            init_running_sum: false,
            size_trigger: SchmittTrigger::default(),
            colour_triggers: [SchmittTrigger::default(); 3],
            colour_scheme: 0,
        }
    }
}

/// C float -> size_t for the values this module produces (negative clamps to 0 here).
fn to_size(x: f32) -> usize {
    if x > 0.0 {
        x as usize
    } else {
        0
    }
}

impl Flame {
    fn set_size(&mut self, n: usize) {
        self.n = n;
        self.analysis = Analysis::new(n);
        self.rows = vec![vec![0.0; n / 2]; DEPTH];
        self.window_sum = vec![0.0; DEPTH];
        self.in_buffer.clear();
    }

    /// The UI calls this when the player finishes drawing the box.
    pub fn set_box(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.x_box = x;
        self.y_box = y;
        self.w_box = w;
        self.h_box = h;
        self.init_running_sum = true;
    }
}

impl RackModule for Flame {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        // Upstream runs all three size buttons through the same trigger.
        for (k, size) in [512usize, 1024, 2048].into_iter().enumerate() {
            if self.size_trigger.process(io.params[k]) {
                self.set_size(size);
            }
        }
        for (k, n) in [512usize, 1024, 2048].into_iter().enumerate() {
            io.lights[k] = if self.n == n { 1.0 } else { 0.0 };
        }
        for k in 0..3 {
            if self.colour_triggers[k].process(io.params[3 + k]) {
                self.colour_scheme = k as i32;
            }
            io.lights[3 + k] = if self.colour_scheme == k as i32 { 1.0 } else { 0.0 };
        }

        let n2 = (self.n / 2) as f32;
        let depth = DEPTH as f32;
        let rows = self.rows.len() as f32;
        let (xb, yb, wb, hb) = (self.x_box, self.y_box, self.w_box, self.h_box);
        let x_lo = if wb < 0.0 { xb + wb } else { xb };
        let x_hi = if wb < 0.0 { xb } else { xb + wb };
        let x_win = to_size((1.0 - libm::powf(1.0 - x_lo / DISPLAY_WIDTH, 0.1)) * n2);
        let nx_win = to_size((1.0 - libm::powf(1.0 - x_hi / DISPLAY_WIDTH, 0.1)) * n2);
        let y_win = to_size((if hb < 0.0 { depth - yb } else { depth - yb - hb }) / depth * rows);
        let w_win = to_size(wb.abs() / DISPLAY_WIDTH * n2);
        let h_win = to_size(hb.abs() * rows / depth);

        self.in_buffer.push(io.inputs[0].voltage(0) / 10.0);
        let area = (w_win * h_win) as f32;
        let sum_at = |s: &Vec<f32>, i: usize| s.get(i).copied().unwrap_or(0.0);

        if w_win > 0 && h_win > 0 && self.init_running_sum {
            let mut s = 0.0f32;
            for i in y_win..y_win + h_win {
                s += sum_at(&self.window_sum, i);
            }
            self.running_sum = s / area;
            self.init_running_sum = false;
        }

        if self.in_buffer.len() == self.n {
            self.analysis.process(&self.in_buffer, &mut self.rows, &mut self.window_sum, x_win as i64, nx_win as i64);
            self.in_buffer.clear();
            // Upstream divides by zero (NaN output) while no box is drawn; held at 0 here.
            if area > 0.0 {
                self.running_sum -= sum_at(&self.window_sum, y_win + h_win + 1) / area;
                self.running_sum += sum_at(&self.window_sum, y_win) / area;
            }
        }
        io.outputs[0].set_voltage(self.running_sum.clamp(0.0, 10.0), 0);
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "xBox": self.x_box,
            "yBox": self.y_box,
            "wBox": self.w_box,
            "hBox": self.h_box,
            "frameSize": self.n as f64,
            "colorScheme": self.colour_scheme as f64,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let real = |k: &str| j.get(k).map(|v| if v.is_f64() { v.as_f64().unwrap_or(0.0) } else { 0.0 });
        if let Some(v) = real("xBox") {
            self.x_box = v as f32;
        }
        if let Some(v) = real("yBox") {
            self.y_box = v as f32;
        }
        if let Some(v) = real("wBox") {
            self.w_box = v as f32;
        }
        if let Some(v) = real("hBox") {
            self.h_box = v as f32;
        }
        if let Some(v) = real("colorScheme") {
            self.colour_scheme = v as i32;
        }
        // Only the three sizes the panel offers are accepted (other values break the FFT).
        let n = match real("frameSize").map(|v| v as usize) {
            Some(512) => 512,
            Some(2048) => 2048,
            Some(_) => 1024,
            None => self.n,
        };
        self.set_size(n);
    }
}
