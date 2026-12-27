// SPDX-License-Identifier: GPL-3.0-only
//! Procedural wavetable generation with per-mip band-limiting.
//! Rust port of FableSynth `Wavetables.h` / `Wavetables.cpp`.

use std::f64::consts::PI;
use std::sync::{Arc, OnceLock};

pub const SIZE: usize = 2048;
pub const FRAMES: usize = 16;
pub const MIPS: usize = 11;
pub const VIZ_N: usize = 128;

pub const SUBSQ_SIZE: usize = 4096;
pub const SUBSQ_STRIDE: usize = SUBSQ_SIZE + 3;

#[derive(Clone, Debug)]
pub struct GeneratedTable {
    pub name: String,
    pub frames: usize,
    pub mips: usize,
    pub size: usize,
    pub data: Vec<f32>, // frames * mips * size, frame-major then mip-major
    pub viz: Vec<f32>,  // frames * VIZ_N (mip-0 downsample)
}

pub type TablePtr = Arc<GeneratedTable>;

/// In-place iterative radix-2 complex FFT (`re.len() == im.len()`, power of two).
pub fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    debug_assert_eq!(n, im.len());
    debug_assert!(n.is_power_of_two());

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let ang = (if inverse { 2.0 } else { -2.0 } * PI) / (len as f64);
        let (wi, wr) = ang.sin_cos();
        let half = len >> 1;
        let mut i = 0usize;
        while i < n {
            let mut cr = 1.0_f64;
            let mut ci = 0.0_f64;
            for k in 0..half {
                let ur = re[i + k];
                let ui = im[i + k];
                let xr = re[i + k + half];
                let xi = im[i + k + half];
                let vr = xr * cr - xi * ci;
                let vi = xr * ci + xi * cr;
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + half] = ur - vr;
                im[i + k + half] = ui - vi;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for i in 0..n {
            re[i] *= inv_n;
            im[i] *= inv_n;
        }
    }
}

#[inline]
fn set_harm(re: &mut [f64], im: &mut [f64], k: usize, a: f64, ph: f64) {
    let (s, c) = ph.sin_cos();
    re[k] += a * c;
    im[k] += a * s;
    re[SIZE - k] += a * c;
    im[SIZE - k] -= a * s;
}

const SINE_PH: f64 = -PI / 2.0;

#[inline]
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn spec_prime(t: f64, re: &mut [f64], im: &mut [f64]) {
    let seg = (t * 3.0).min(2.9999);
    let s = seg as usize;
    let f = seg - (s as f64);
    for k in 1..=1024 {
        let sine = if k == 1 { 1.0 } else { 0.0 };
        let tri = if k % 2 == 1 {
            let sign = if ((k - 1) / 2) % 2 == 0 { 1.0 } else { -1.0 };
            sign / ((k * k) as f64)
        } else {
            0.0
        };
        let saw = 1.0 / (k as f64);
        let sqr = if k % 2 == 1 { 1.27 / (k as f64) } else { 0.0 };
        let shapes = [sine, tri, saw, sqr];
        let a = lerp(shapes[s], shapes[s + 1], f);
        if a != 0.0 {
            set_harm(re, im, k, a, SINE_PH);
        }
    }
}

fn spec_bloom(t: f64, re: &mut [f64], im: &mut [f64]) {
    let n = 1.0 + (t * t * 220.0).floor();
    for k in 1..=1024 {
        let kf = k as f64;
        let roll = (-((kf / n).powi(4))).exp();
        let a = roll / kf.powf(1.25);
        if a < 1e-5 {
            break;
        }
        let ph = SINE_PH + (kf * 12.9898).sin() * 0.7 * t;
        set_harm(re, im, k, a, ph);
    }
}

fn spec_pulse(t: f64, re: &mut [f64], im: &mut [f64]) {
    let d = 0.5 - 0.44 * t;
    for k in 1..=1024 {
        let kf = k as f64;
        let a = (2.0 / (kf * PI)) * (PI * kf * d).sin();
        set_harm(re, im, k, a, SINE_PH - PI * kf * d);
    }
}

const VOX_F: [[f64; 3]; 5] = [
    [730.0, 1090.0, 2440.0],
    [530.0, 1840.0, 2480.0],
    [390.0, 1990.0, 2550.0],
    [570.0, 840.0, 2410.0],
    [440.0, 1020.0, 2240.0],
];
const VOX_AMPS: [f64; 3] = [1.0, 0.55, 0.32];
const VOX_BW: [f64; 3] = [95.0, 120.0, 160.0];

fn spec_vox(t: f64, re: &mut [f64], im: &mut [f64]) {
    let pos = t * 4.0;
    let v = (pos as usize).min(3);
    let f = pos - (v as f64);
    let mut formants = [0.0_f64; 3];
    for j in 0..3 {
        formants[j] = lerp(VOX_F[v][j], VOX_F[v + 1][j], f);
    }
    for k in 1..=256 {
        let kf = k as f64;
        let freq = kf * 110.0;
        let mut g = 0.04;
        for j in 0..3 {
            let d = (freq - formants[j]) / VOX_BW[j];
            g += VOX_AMPS[j] * (-0.5 * d * d).exp();
        }
        set_harm(re, im, k, g / kf.powf(0.75), SINE_PH);
    }
}

const PARTIALS: [usize; 10] = [1, 2, 3, 5, 7, 9, 13, 16, 19, 24];

fn spec_chime(t: f64, re: &mut [f64], im: &mut [f64]) {
    for (j, &k) in PARTIALS.iter().enumerate() {
        let jf = j as f64;
        let base = 1.0 / (jf + 1.0).powf(0.8);
        let a = base * t.max(0.001).powf(jf * 0.45);
        let ph = SINE_PH + ((jf * jf * 1.7) % (PI * 2.0));
        set_harm(re, im, k, a, ph);
        if j > 0 && t > 0.15 {
            set_harm(re, im, k + 1, a * 0.28 * t, ph + 1.1);
        }
    }
}

fn wave_glitch(t: f64, out: &mut [f64]) {
    let levels = lerp(40.0, 2.4, t);
    let hold = 1usize + (t * 40.0).round() as usize;
    let mut held = 0.0_f64;
    for (n, dst) in out.iter_mut().take(SIZE).enumerate() {
        if n % hold == 0 {
            let nf = n as f64;
            let sz = SIZE as f64;
            let x = ((2.0 * PI * nf) / sz).sin()
                + 0.45 * t * ((2.0 * PI * 5.0 * nf) / sz + 1.3).sin()
                + 0.2 * t * ((2.0 * PI * 9.0 * nf) / sz + 2.6).sin();
            held = (x * levels).round() / levels;
        }
        *dst = held;
    }
}

fn bandlimit_frame(
    re: &[f64],
    im: &[f64],
    data: &mut [f32],
    viz: &mut [f32],
    f: usize,
    wre: &mut [f64],
    wim: &mut [f64],
) {
    let mut scale = 1.0_f64;
    for m in 0..MIPS {
        let max_harm = 1024usize >> m;
        wre.copy_from_slice(re);
        wim.copy_from_slice(im);
        for k in (max_harm + 1)..=(SIZE - max_harm - 1) {
            wre[k] = 0.0;
            wim[k] = 0.0;
        }
        fft(wre, wim, true);

        if m == 0 {
            let mut peak = 1e-9_f64;
            for &v in wre.iter() {
                peak = peak.max(v.abs());
            }
            scale = 0.92 / peak;
        }

        let off = (f * MIPS + m) * SIZE;
        for i in 0..SIZE {
            data[off + i] = (wre[i] * scale) as f32;
        }
        if m == 0 {
            let step = SIZE / VIZ_N;
            let viz_off = f * VIZ_N;
            for i in 0..VIZ_N {
                viz[viz_off + i] = (wre[i * step] * scale) as f32;
            }
        }
    }
}

enum SpecKind {
    Spectrum(fn(f64, &mut [f64], &mut [f64])),
    Wave(fn(f64, &mut [f64])),
}

pub fn generate_tables() -> Vec<GeneratedTable> {
    let specs: [(&str, SpecKind); 6] = [
        ("PRIME", SpecKind::Spectrum(spec_prime)),
        ("BLOOM", SpecKind::Spectrum(spec_bloom)),
        ("PULSE", SpecKind::Spectrum(spec_pulse)),
        ("VOX", SpecKind::Spectrum(spec_vox)),
        ("CHIME", SpecKind::Spectrum(spec_chime)),
        ("GLITCH", SpecKind::Wave(wave_glitch)),
    ];

    let mut re = vec![0.0_f64; SIZE];
    let mut im = vec![0.0_f64; SIZE];
    let mut wre = vec![0.0_f64; SIZE];
    let mut wim = vec![0.0_f64; SIZE];
    let mut tmp = vec![0.0_f64; SIZE];
    let mut out = Vec::with_capacity(6);

    for (name, kind) in specs {
        let mut g = GeneratedTable {
            name: name.to_string(),
            frames: FRAMES,
            mips: MIPS,
            size: SIZE,
            data: vec![0.0_f32; FRAMES * MIPS * SIZE],
            viz: vec![0.0_f32; FRAMES * VIZ_N],
        };

        for f in 0..FRAMES {
            let t = (f as f64) / ((FRAMES - 1) as f64);
            re.fill(0.0);
            im.fill(0.0);
            match kind {
                SpecKind::Spectrum(fn_spec) => fn_spec(t, &mut re, &mut im),
                SpecKind::Wave(fn_wave) => {
                    fn_wave(t, &mut tmp);
                    for i in 0..SIZE {
                        re[i] = tmp[i];
                        im[i] = 0.0;
                    }
                    fft(&mut re, &mut im, false);
                }
            }
            re[0] = 0.0;
            im[0] = 0.0;
            re[SIZE / 2] = 0.0;
            im[SIZE / 2] = 0.0;
            bandlimit_frame(&re, &im, &mut g.data, &mut g.viz, f, &mut wre, &mut wim);
        }
        out.push(g);
    }
    out
}

pub fn shared_factory_tables() -> &'static [TablePtr] {
    static SHARED: OnceLock<Vec<TablePtr>> = OnceLock::new();
    SHARED.get_or_init(|| {
        generate_tables()
            .into_iter()
            .map(Arc::new)
            .collect()
    })
}

pub fn build_user_table(name: &str, frames: &[Vec<f32>]) -> GeneratedTable {
    let nf = frames.len().max(1);
    let mut g = GeneratedTable {
        name: name.to_string(),
        frames: nf,
        mips: MIPS,
        size: SIZE,
        data: vec![0.0_f32; nf * MIPS * SIZE],
        viz: vec![0.0_f32; nf * VIZ_N],
    };
    let mut re = vec![0.0_f64; SIZE];
    let mut im = vec![0.0_f64; SIZE];
    let mut wre = vec![0.0_f64; SIZE];
    let mut wim = vec![0.0_f64; SIZE];
    for f in 0..nf {
        re.fill(0.0);
        im.fill(0.0);
        if let Some(frame) = frames.get(f) {
            for (i, &v) in frame.iter().take(SIZE).enumerate() {
                re[i] = v as f64;
            }
        }
        fft(&mut re, &mut im, false);
        re[0] = 0.0;
        im[0] = 0.0;
        re[SIZE / 2] = 0.0;
        im[SIZE / 2] = 0.0;
        bandlimit_frame(&re, &im, &mut g.data, &mut g.viz, f, &mut wre, &mut wim);
    }
    g
}

pub fn sub_square_table() -> &'static [f32] {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut lut = vec![0.0_f64; SUBSQ_SIZE];
        for (j, dst) in lut.iter_mut().enumerate() {
            *dst = (2.0 * PI * (j as f64) / (SUBSQ_SIZE as f64)).sin();
        }
        let mut acc = vec![0.0_f64; SUBSQ_SIZE];
        let mut out = vec![0.0_f32; MIPS * SUBSQ_STRIDE];
        let coef = 4.0 / PI;
        let mut k = 1usize;
        for m in (0..MIPS).rev() {
            let max_harm = 1024usize >> m;
            while k <= max_harm {
                let inv = 1.0 / (k as f64);
                for i in 0..SUBSQ_SIZE {
                    acc[i] += lut[(k * i) & (SUBSQ_SIZE - 1)] * inv;
                }
                k += 2;
            }
            let o = &mut out[m * SUBSQ_STRIDE..(m + 1) * SUBSQ_STRIDE];
            for i in -1_isize..=(SUBSQ_SIZE as isize + 1) {
                let idx = ((i + SUBSQ_SIZE as isize) as usize) & (SUBSQ_SIZE - 1);
                o[(i + 1) as usize] = (acc[idx] * coef) as f32;
            }
        }
        out
    })
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SubSquareMip {
    pub off: usize,
    pub off_fine: usize,
    pub blend: f64,
}

#[inline]
pub fn sub_square_mip(inc: f64) -> SubSquareMip {
    let mut r = SubSquareMip::default();
    let mip_f = ((inc * 1024.0) / 0.475).log2();
    let mut mip = 0usize;
    if mip_f > 0.0 {
        mip = (MIPS - 1).min(mip_f.ceil() as usize);
        let over = mip_f - ((mip - 1) as f64);
        if over < 0.07 {
            r.blend = 1.0 - over / 0.07;
        }
    }
    r.off = mip * SUBSQ_STRIDE;
    r.off_fine = (if mip > 0 { mip - 1 } else { 0 }) * SUBSQ_STRIDE;
    r
}

#[inline]
fn sub_square_read_mip(t: &[f32], off: usize, ph: f64) -> f64 {
    let p = ph * (SUBSQ_SIZE as f64);
    let idx = p as usize;
    let f = p - (idx as f64);
    let base = off + idx;
    let ym1 = t[base] as f64;
    let y0 = t[base + 1] as f64;
    let y1 = t[base + 2] as f64;
    let y2 = t[base + 3] as f64;
    let c1 = 0.5 * (y1 - ym1);
    let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * f + c2) * f + c1) * f + y0
}

#[inline]
pub fn sub_square_read(t: &[f32], m: &SubSquareMip, ph: f64) -> f64 {
    let sc = sub_square_read_mip(t, m.off, ph);
    if m.blend < 0.001 {
        return sc;
    }
    sc + m.blend * (sub_square_read_mip(t, m.off_fine, ph) - sc)
}
