// SPDX-License-Identifier: GPL-3.0-or-later
//! Vale Feedback Delay Network: up to 16 prime-length delay lines mixed through a random
//! orthonormal matrix, with pre-delay, size, separate low/high T60 decay and dry/wet.
//! Port of ChowDSP ChowFDN.
//!
//! Upstream seeds its mixing matrix from the wall clock (`srand(time(NULL))`), so every
//! instance sounds slightly different. Here instance n uses C `rand()` seeded with n + 1, so
//! a patch sounds the same every time it loads.

use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use super::delay_line::DelayLine;
use crate::dsp::crand::GlibcRand;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

const N: usize = 16;
const MAX_PRE_DELAY_MS: f32 = 500.0;

const PRE_DELAY: usize = 0;
const SIZE: usize = 1;
const T60_HIGH: usize = 2;
const T60_LOW: usize = 3;
const NUM_DELAYS: usize = 4;
const DRY_WET: usize = 5;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.vale.fdn_reverb",
    name: "Vale Feedback Delay Network",
    family: "Vale",
    description: "Feedback-delay-network reverb: up to 16 lines, size, pre-delay and low/high decay times",
    tags: &["reverb", "delay", "effect"],
    hp: 8,
    params: &[
        ParamSpec::knob("Pre-delay", 0.0, 1.0, 0.5).unit(" ms", MAX_PRE_DELAY_MS, 1.0, 0.0),
        ParamSpec::knob("Size", 0.1, 1.0, 0.5),
        ParamSpec::knob("T60 high", 0.5, 10.0, 0.5).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("T60 low", 0.5, 10.0, 1.0).unit(" s", 0.0, 1.0, 0.0),
        ParamSpec::knob("Delay lines", 1.0, 16.0, 4.0),
        ParamSpec::knob("Dry/wet", 0.0, 1.0, 1.0),
    ],
    inputs: &["Audio"],
    outputs: &["Audio"],
    lights: 0,
    origin: super::origin("ChowFDN"),
};

// ---- r8lib (column-major n x n, flat) ----

fn r8mat_mm(n: usize, a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut c = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut s = 0.0;
            for k in 0..n {
                s += a[i + k * n] * b[k + j * n];
            }
            c[i + j * n] = s;
        }
    }
    c
}

fn r8mat_add(alpha: f64, a: &[f64], beta: f64, b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| alpha * x + beta * y).collect()
}

fn identity(n: usize) -> Vec<f64> {
    let mut e = vec![0.0; n * n];
    for i in 0..n {
        e[i + i * n] = 1.0;
    }
    e
}

/// `r8mat_fss_new`: solve A X = B by Gaussian elimination with partial pivoting.
fn r8mat_fss(n: usize, a: &mut [f64], b: &[f64]) -> Vec<f64> {
    let nb = n;
    let mut x = b.to_vec();
    for jcol in 1..=n {
        let mut piv = a[jcol - 1 + (jcol - 1) * n].abs();
        let mut ipiv = jcol;
        for i in jcol + 1..=n {
            if piv < a[i - 1 + (jcol - 1) * n].abs() {
                piv = a[i - 1 + (jcol - 1) * n].abs();
                ipiv = i;
            }
        }
        if piv == 0.0 {
            // Upstream exits the program; an orthonormal start can't produce this.
            return identity(n);
        }
        if jcol != ipiv {
            for j in 1..=n {
                a.swap(jcol - 1 + (j - 1) * n, ipiv - 1 + (j - 1) * n);
            }
            for j in 0..nb {
                x.swap(jcol - 1 + j * n, ipiv - 1 + j * n);
            }
        }
        let t = a[jcol - 1 + (jcol - 1) * n];
        a[jcol - 1 + (jcol - 1) * n] = 1.0;
        for j in jcol + 1..=n {
            a[jcol - 1 + (j - 1) * n] /= t;
        }
        for j in 0..nb {
            x[jcol - 1 + j * n] /= t;
        }
        for i in jcol + 1..=n {
            if a[i - 1 + (jcol - 1) * n] != 0.0 {
                let t = -a[i - 1 + (jcol - 1) * n];
                a[i - 1 + (jcol - 1) * n] = 0.0;
                for j in jcol + 1..=n {
                    a[i - 1 + (j - 1) * n] += t * a[jcol - 1 + (j - 1) * n];
                }
                for j in 0..nb {
                    x[i - 1 + j * n] += t * x[jcol - 1 + j * n];
                }
            }
        }
    }
    for jcol in (2..=n).rev() {
        for i in 1..jcol {
            for j in 0..nb {
                x[i - 1 + j * n] -= a[i - 1 + (jcol - 1) * n] * x[jcol - 1 + j * n];
            }
        }
    }
    x
}

/// `r8mat_expm1`: Moler & Van Loan's Pade (q = 6) scaling-and-squaring matrix exponential.
fn r8mat_expm1(n: usize, a: &[f64]) -> Vec<f64> {
    const Q: i32 = 6;
    let mut a2 = a.to_vec();
    let mut a_norm = 0.0f64;
    for i in 0..n {
        let mut row = 0.0;
        for j in 0..n {
            row += a2[i + j * n].abs();
        }
        a_norm = a_norm.max(row);
    }
    let log2 = if a_norm == 0.0 { -f64::MAX } else { libm::log(a_norm.abs()) / libm::log(2.0) };
    let ee = log2 as i32 + 1;
    let s = 0.max(ee + 1);
    let t = 1.0 / libm::pow(2.0, s as f64);
    a2.iter_mut().for_each(|v| *v *= t);
    let mut x = a2.clone();
    let mut c = 0.5;
    let id = identity(n);
    let mut e = r8mat_add(1.0, &id, c, &a2);
    let mut d = r8mat_add(1.0, &id, -c, &a2);
    let mut p = true;
    for k in 2..=Q {
        c = c * (Q - k + 1) as f64 / (k * (2 * Q - k + 1)) as f64;
        x = r8mat_mm(n, &a2, &x);
        e = r8mat_add(c, &x, 1.0, &e);
        d = if p { r8mat_add(c, &x, 1.0, &d) } else { r8mat_add(-c, &x, 1.0, &d) };
        p = !p;
    }
    let mut lu = d;
    e = r8mat_fss(n, &mut lu, &e);
    for _ in 1..=s {
        e = r8mat_mm(n, &e, &e);
    }
    e
}

/// `MixingMatrixUtils::orthonormal`, drawing from a C `rand()` stream.
fn orthonormal(rand: &mut GlibcRand) -> [[f32; N]; N] {
    let mut a = [[0.0f32; N]; N];
    for i1 in 0..N {
        for i2 in i1..N {
            let nf = rand.next() as f32 / 2147483647i32 as f32;
            let d = (i2 - i1) as f32;
            a[i1][i2] = (-1.0 + 2.0 * nf) * (d * d);
            a[i2][i1] = -a[i1][i2];
        }
    }
    let flat: Vec<f64> = (0..N * N).map(|k| a[k / N][k % N] as f64).collect();
    let out = r8mat_expm1(N, &flat);
    let mut m = [[0.0f32; N]; N];
    for r in 0..N {
        for c in 0..N {
            m[r][c] = out[r * N + c] as f32;
        }
    }
    m
}

fn is_prime(n: i32) -> bool {
    if n <= 1 {
        return false;
    }
    if n <= 3 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut i = 5;
    while i * i <= n {
        if n % i == 0 || n % (i + 2) == 0 {
            return false;
        }
        i += 6;
    }
    true
}

fn next_prime(n: i32) -> i32 {
    if n <= 1 {
        return 2;
    }
    let mut p = n;
    loop {
        p += 1;
        if is_prime(p) {
            return p;
        }
    }
}

fn delay_lengths_ms() -> [i32; N] {
    let mut l = [0i32; N];
    l[0] = 45;
    let mut cur = 45.0f32;
    for k in 1..N {
        cur *= 1.1;
        cur = next_prime(cur as i32) as f32;
        l[k] = cur as i32;
    }
    for i in 0..N / 2 {
        l.swap(i, N - i - 1);
    }
    l
}

fn gain_for_t60(delay_samples: i32, fs: f32, t60: f32) -> f32 {
    let n_times = t60 * fs / delay_samples as f32;
    libm::powf(0.001, 1.0 / n_times)
}

/// ChowDSP first-order shelf (`OnePole` in transposed direct form II).
#[derive(Clone, Copy, Default)]
struct Shelf {
    b: [f32; 2],
    a1: f32,
    z1: f32,
}

impl Shelf {
    fn calc(&mut self, low: f32, high: f32, fc: f32, fs: f32) {
        if low == high {
            self.b = [low, 0.0];
            self.a1 = 0.0;
            return;
        }
        let wc = 2.0f32 as f64 * core::f64::consts::PI * fc as f64;
        let p = libm::sqrt(wc * wc * (high * high - low * high) as f64 / (low * high - low * low) as f64);
        let k = p / libm::tan(p / (2.0 * fs) as f64);
        let b0 = high as f64 / p;
        let b1 = low as f64;
        let a0 = 1.0f32 as f64 / p;
        let a1 = 1.0f64;
        let a0z = a0 * k + a1;
        self.b[0] = ((b0 * k + b1) / a0z) as f32;
        self.b[1] = ((-b0 * k + b1) / a0z) as f32;
        self.a1 = ((-a0 * k + a1) / a0z) as f32;
    }
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.z1 + x * self.b[0];
        self.z1 = x * self.b[1] - y * self.a1;
        y
    }
}

static INSTANCE: AtomicU32 = AtomicU32::new(0);

pub struct ChowFdn {
    pre_delay: DelayLine,
    lines: Vec<DelayLine>,
    lengths_ms: [i32; N],
    cur_delay_samples: [f32; N],
    shelves: [Shelf; N],
    g_low: [f32; N],
    g_high: [f32; N],
    matrix: [[f32; N]; N],
    reads: [f32; N],
    old_size: f32,
    old_t60_low: f32,
    old_t60_high: f32,
    old_cur_delays: i32,
    sample_rate: f32,
}

impl Default for ChowFdn {
    fn default() -> Self {
        let seed = INSTANCE.fetch_add(1, Ordering::Relaxed) as i32 + 1;
        let lengths_ms = delay_lengths_ms();
        let mut m = ChowFdn {
            pre_delay: DelayLine::new(0),
            lines: Vec::new(),
            lengths_ms,
            cur_delay_samples: [1.0; N],
            shelves: [Shelf::default(); N],
            g_low: [0.0; N],
            g_high: [0.0; N],
            matrix: orthonormal(&mut GlibcRand::new(seed & 0x3fff_ffff)),
            reads: [0.0; N],
            old_size: -1.0,
            old_t60_low: -1.0,
            old_t60_high: -1.0,
            old_cur_delays: -1,
            sample_rate: 0.0,
        };
        m.allocate(48000.0);
        m
    }
}

impl ChowFdn {
    fn allocate(&mut self, fs: f32) {
        if fs <= self.sample_rate {
            return;
        }
        self.sample_rate = fs;
        let longest = *self.lengths_ms.iter().max().unwrap_or(&1000) as f32;
        let fdn_max = (longest / 1000.0 * fs) as usize + 2;
        let pre_max = (MAX_PRE_DELAY_MS / 1000.0 * fs) as usize + 2;
        self.pre_delay.ensure(pre_max);
        if self.lines.is_empty() {
            self.lines = (0..N).map(|_| DelayLine::new(fdn_max)).collect();
        } else {
            self.lines.iter_mut().for_each(|l| l.ensure(fdn_max));
        }
    }

    fn prepare(&mut self, fs: f32, size: f32, t60_low: f32, t60_high: f32, cur: i32) {
        let size_update = size != self.old_size || cur != self.old_cur_delays;
        let shelf_update = t60_low != self.old_t60_low || t60_high != self.old_t60_high || size_update;
        if !shelf_update {
            return;
        }
        let cur_n = cur.clamp(0, N as i32) as usize;
        if size_update {
            for d in 0..cur_n {
                let ms = self.lengths_ms[d] as f32 * size;
                self.cur_delay_samples[d] = (ms / 1000.0) * fs;
                self.lines[d].set_delay(self.cur_delay_samples[d]);
            }
            self.old_size = size;
        }
        if t60_low != self.old_t60_low || size_update {
            for d in 0..cur_n {
                self.g_low[d] = gain_for_t60(self.cur_delay_samples[d] as i32, fs, t60_low);
            }
            self.old_t60_low = t60_low;
        }
        if t60_high != self.old_t60_high || size_update {
            for d in 0..cur_n {
                self.g_high[d] = gain_for_t60(self.cur_delay_samples[d] as i32, fs, t60_high);
            }
            self.old_t60_high = t60_high;
        }
        for d in 0..cur_n {
            self.shelves[d].calc(self.g_low[d].clamp(-1.0, 1.0), self.g_high[d].clamp(-1.0, 1.0), 800.0, fs);
        }
        self.old_cur_delays = cur;
    }

    fn process_fdn(&mut self, x: f32, cur: usize) -> f32 {
        let mut y = 0.0f32;
        for d in 0..cur {
            self.reads[d] = self.lines[d].pop();
        }
        for d in 0..cur {
            let mut acc = 0.0f32;
            for k in 0..cur {
                acc += self.matrix[d][k] * self.reads[k];
            }
            y += acc;
            acc += x;
            acc = self.shelves[d].process(acc);
            self.lines[d].push(acc);
            self.lines[d].advance_read();
        }
        y
    }
}

impl RackModule for ChowFdn {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0)]
    }

    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        self.allocate(sample_rate);
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        self.allocate(args.sample_rate);
        let x = io.inputs[0].voltage(0);
        let delay_ms = libm::powf(MAX_PRE_DELAY_MS, io.params[PRE_DELAY]);
        self.pre_delay.set_delay(args.sample_rate * delay_ms / 1000.0);
        let mut y = self.pre_delay.process(x);
        let cur = io.params[NUM_DELAYS] as i32;
        self.prepare(args.sample_rate, io.params[SIZE], io.params[T60_LOW], io.params[T60_HIGH], cur);
        // Upstream trusts the knob range; kept to the 16 lines here.
        y = self.process_fdn(y, cur.clamp(0, N as i32) as usize);
        let mix = io.params[DRY_WET];
        io.outputs[0].set_voltage(mix * y + (1.0 - mix) * x, 0);
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.pre_delay.reset();
        self.lines.iter_mut().for_each(|l| l.reset());
        self.shelves.iter_mut().for_each(|s| s.z1 = 0.0);
    }
}
