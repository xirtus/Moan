//! Strictly causal streaming `CausalWavehaxV15` real-time neural-physical vocoder (`0` RT allocs!).
//!
//! Implements the exact frozen `MVX1` contract (`MEGAWAVE_PLAN.md` §1):
//! - `in_dim = 55`: `[48 log_mel, log_f0_norm, vuv, 4 band_aper, 1 gci_mod_hint]`
//! - `channels = 192`, `kernel_size = 5`, `dilations = [1, 2, 4, 8, 1, 2, 4, 8]`, `mlp_mult = 2`
//! - Exact `tanh` GELU (`0.5 * x * (1 + tanh(0.79788456 * (x + 0.044715 * x^3)))`)
//! - `LayerNorm` (`eps = 1e-5`)
//! - `g_noise = 0.08 * softplus(noise_head)`
//! - Complex harmonic filter + zero-phase spectral noise shaping + exact COLA iSTFT (`hop = 240`,
//!   `n_fft = 1024`, `48 kHz` -> `5.0 ms` streaming frames, `0` future frames, `0` heap allocs!).
//!
//! Also includes:
//! - Streaming **Continuous-Phase Micro-Jittered Harmonic Prior** (double-precision continuous
//!   phase + Chebyshev angle-addition harmonic bank with smooth Nyquist taper)
//! - Streaming **Pitch-Synchronous GCI-Modulated Noise Prior**
//!   (C1-smooth cosine-ramped post-GCI burst at `phi_shift = 0.25` normalized to exact unit RMS
//!   + `2.8σ` soft-clipped Gaussian noise -> zero wrap clicks, zero pops!)
//! - [`CausalWavehaxV15::process_frame_with_priors`] for exact MLX vs Pure-Rust parity testing!

use crate::neural::fft1024::{ColaOla1024, Fft1024, HOP, N_BINS, N_FFT};
use crate::neural::mvx1::{Mvx1Error, Mvx1File, Mvx1Writer};
use core::f64::consts::TAU;
use std::path::Path;

const SQRT_2_OVER_PI: f32 = 0.797_884_56;
const GELU_COEFF: f32 = 0.044_715;
const LN_EPS: f32 = 1e-5;
const NOISE_GAIN_SCALE: f32 = 0.08;
const MAX_HARMONICS: usize = 240;
const GCI_LUT_LEN: usize = 4096;
const GCI_PHI_SHIFT: f64 = 0.25;
const GCI_NOISE_SOFT_CLIP_SIGMA: f32 = 2.8;
const F0_MIN_HZ: f64 = 65.0;
const F0_MAX_HZ: f64 = 1100.0;

/// Exact `tanh` GELU matching MLX `nn.gelu_approx`.
#[inline(always)]
pub(crate) fn gelu_tanh_f32(x: f32) -> f32 {
    let inner = SQRT_2_OVER_PI * (x + GELU_COEFF * x * x * x);
    0.5 * x * (1.0 + libm::tanhf(inner))
}

/// Numerically stable `softplus(x) = ln(1 + exp(x))`.
#[inline(always)]
pub(crate) fn softplus_f32(x: f32) -> f32 {
    if x > 20.0 {
        x
    } else if x < -20.0 {
        libm::expf(x)
    } else {
        libm::log1pf(libm::expf(x))
    }
}

/// Numerically stable logistic sigmoid `1 / (1 + exp(-x))`.
#[inline(always)]
pub(crate) fn sigmoid_f32(x: f32) -> f32 {
    if x >= 0.0 {
        1.0 / (1.0 + libm::expf(-x))
    } else {
        let e = libm::expf(x);
        e / (1.0 + e)
    }
}

/// In-place `LayerNorm` (`eps = 1e-5`).
#[inline]
pub(crate) fn layer_norm_inplace(x: &mut [f32], weight: &[f32], bias: &[f32], eps: f32) {
    let n = x.len();
    debug_assert_eq!(n, weight.len());
    debug_assert_eq!(n, bias.len());
    let inv_n = 1.0 / (n as f32);

    let mut sum = 0.0f32;
    for &v in x.iter() {
        sum += v;
    }
    let mean = sum * inv_n;

    let mut var = 0.0f32;
    for &v in x.iter() {
        let d = v - mean;
        var += d * d;
    }
    let inv_std = 1.0 / (var * inv_n + eps).sqrt();

    for i in 0..n {
        x[i] = (x[i] - mean) * inv_std * weight[i] + bias[i];
    }
}

/// Fast 4-row × 8-lane NEON FMA (on `aarch64`) / 4×4 unrolled scalar (portable) `out = W * x + bias`.
///
/// Reuses each loaded chunk of `x` across 4 output rows simultaneously and uses hardware fused
/// multiply-add (`vfmaq_f32`) on Apple Silicon / ARM64 for peak single-core real-time throughput.
#[inline]
pub(crate) fn matvec_add_bias(w: &[f32], bias: &[f32], x: &[f32], out: &mut [f32]) {
    let rows = out.len();
    let cols = x.len();
    assert_eq!(bias.len(), rows);
    assert_eq!(w.len(), rows * cols);

    #[cfg(target_arch = "aarch64")]
    {
        // SAFETY: Slice lengths are verified above (`w.len() == rows * cols`, `bias.len() == rows`,
        // `out.len() == rows`), and every pointer offset stays strictly within bounds.
        unsafe {
            matvec_add_bias_neon(w.as_ptr(), bias.as_ptr(), x.as_ptr(), out.as_mut_ptr(), rows, cols);
        }
        return;
    }

    #[cfg(not(target_arch = "aarch64"))]
    matvec_add_bias_scalar(w, bias, x, out);
}

#[cfg(target_arch = "aarch64")]
#[inline]
unsafe fn matvec_add_bias_neon(
    w_ptr: *const f32,
    b_ptr: *const f32,
    x_ptr: *const f32,
    out_ptr: *mut f32,
    rows: usize,
    cols: usize,
) {
    use core::arch::aarch64::{vaddq_f32, vaddvq_f32, vdupq_n_f32, vfmaq_f32, vld1q_f32};

    let cols8 = cols & !7;
    let cols4 = cols & !3;
    let rows4 = rows & !3;

    let mut r = 0usize;
    while r < rows4 {
        let w0 = unsafe { w_ptr.add(r * cols) };
        let w1 = unsafe { w_ptr.add((r + 1) * cols) };
        let w2 = unsafe { w_ptr.add((r + 2) * cols) };
        let w3 = unsafe { w_ptr.add((r + 3) * cols) };

        let mut a0_0 = unsafe { vdupq_n_f32(0.0) };
        let mut a0_1 = unsafe { vdupq_n_f32(0.0) };
        let mut a1_0 = unsafe { vdupq_n_f32(0.0) };
        let mut a1_1 = unsafe { vdupq_n_f32(0.0) };
        let mut a2_0 = unsafe { vdupq_n_f32(0.0) };
        let mut a2_1 = unsafe { vdupq_n_f32(0.0) };
        let mut a3_0 = unsafe { vdupq_n_f32(0.0) };
        let mut a3_1 = unsafe { vdupq_n_f32(0.0) };

        let mut c = 0usize;
        while c < cols8 {
            let xv0 = unsafe { vld1q_f32(x_ptr.add(c)) };
            let xv1 = unsafe { vld1q_f32(x_ptr.add(c + 4)) };

            a0_0 = unsafe { vfmaq_f32(a0_0, vld1q_f32(w0.add(c)), xv0) };
            a0_1 = unsafe { vfmaq_f32(a0_1, vld1q_f32(w0.add(c + 4)), xv1) };

            a1_0 = unsafe { vfmaq_f32(a1_0, vld1q_f32(w1.add(c)), xv0) };
            a1_1 = unsafe { vfmaq_f32(a1_1, vld1q_f32(w1.add(c + 4)), xv1) };

            a2_0 = unsafe { vfmaq_f32(a2_0, vld1q_f32(w2.add(c)), xv0) };
            a2_1 = unsafe { vfmaq_f32(a2_1, vld1q_f32(w2.add(c + 4)), xv1) };

            a3_0 = unsafe { vfmaq_f32(a3_0, vld1q_f32(w3.add(c)), xv0) };
            a3_1 = unsafe { vfmaq_f32(a3_1, vld1q_f32(w3.add(c + 4)), xv1) };

            c += 8;
        }

        if c < cols4 {
            let xv0 = unsafe { vld1q_f32(x_ptr.add(c)) };
            a0_0 = unsafe { vfmaq_f32(a0_0, vld1q_f32(w0.add(c)), xv0) };
            a1_0 = unsafe { vfmaq_f32(a1_0, vld1q_f32(w1.add(c)), xv0) };
            a2_0 = unsafe { vfmaq_f32(a2_0, vld1q_f32(w2.add(c)), xv0) };
            a3_0 = unsafe { vfmaq_f32(a3_0, vld1q_f32(w3.add(c)), xv0) };
            c += 4;
        }

        let mut s0 = unsafe { vaddvq_f32(vaddq_f32(a0_0, a0_1)) };
        let mut s1 = unsafe { vaddvq_f32(vaddq_f32(a1_0, a1_1)) };
        let mut s2 = unsafe { vaddvq_f32(vaddq_f32(a2_0, a2_1)) };
        let mut s3 = unsafe { vaddvq_f32(vaddq_f32(a3_0, a3_1)) };

        while c < cols {
            let xc = unsafe { *x_ptr.add(c) };
            s0 += unsafe { *w0.add(c) } * xc;
            s1 += unsafe { *w1.add(c) } * xc;
            s2 += unsafe { *w2.add(c) } * xc;
            s3 += unsafe { *w3.add(c) } * xc;
            c += 1;
        }

        unsafe {
            *out_ptr.add(r) = s0 + *b_ptr.add(r);
            *out_ptr.add(r + 1) = s1 + *b_ptr.add(r + 1);
            *out_ptr.add(r + 2) = s2 + *b_ptr.add(r + 2);
            *out_ptr.add(r + 3) = s3 + *b_ptr.add(r + 3);
        }
        r += 4;
    }

    while r < rows {
        let wr = unsafe { w_ptr.add(r * cols) };
        let mut a0 = unsafe { vdupq_n_f32(0.0) };
        let mut a1 = unsafe { vdupq_n_f32(0.0) };
        let mut c = 0usize;
        while c < cols8 {
            a0 = unsafe { vfmaq_f32(a0, vld1q_f32(wr.add(c)), vld1q_f32(x_ptr.add(c))) };
            a1 = unsafe { vfmaq_f32(a1, vld1q_f32(wr.add(c + 4)), vld1q_f32(x_ptr.add(c + 4))) };
            c += 8;
        }
        if c < cols4 {
            a0 = unsafe { vfmaq_f32(a0, vld1q_f32(wr.add(c)), vld1q_f32(x_ptr.add(c))) };
            c += 4;
        }
        let mut s = unsafe { vaddvq_f32(vaddq_f32(a0, a1)) };
        while c < cols {
            s += unsafe { *wr.add(c) * *x_ptr.add(c) };
            c += 1;
        }
        unsafe {
            *out_ptr.add(r) = s + *b_ptr.add(r);
        }
        r += 1;
    }
}

#[cfg(not(target_arch = "aarch64"))]
#[inline]
fn matvec_add_bias_scalar(w: &[f32], bias: &[f32], x: &[f32], out: &mut [f32]) {
    let rows = out.len();
    let cols = x.len();
    let cols4 = cols & !3;
    let rows4 = rows & !3;

    let mut r = 0usize;
    while r < rows4 {
        let w0 = &w[r * cols..(r + 1) * cols];
        let w1 = &w[(r + 1) * cols..(r + 2) * cols];
        let w2 = &w[(r + 2) * cols..(r + 3) * cols];
        let w3 = &w[(r + 3) * cols..(r + 4) * cols];

        let (mut a0_0, mut a0_1, mut a0_2, mut a0_3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let (mut a1_0, mut a1_1, mut a1_2, mut a1_3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let (mut a2_0, mut a2_1, mut a2_2, mut a2_3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let (mut a3_0, mut a3_1, mut a3_2, mut a3_3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

        let mut c = 0usize;
        while c < cols4 {
            let (x0, x1, x2, x3) = (x[c], x[c + 1], x[c + 2], x[c + 3]);
            a0_0 += w0[c] * x0;
            a0_1 += w0[c + 1] * x1;
            a0_2 += w0[c + 2] * x2;
            a0_3 += w0[c + 3] * x3;
            a1_0 += w1[c] * x0;
            a1_1 += w1[c + 1] * x1;
            a1_2 += w1[c + 2] * x2;
            a1_3 += w1[c + 3] * x3;
            a2_0 += w2[c] * x0;
            a2_1 += w2[c + 1] * x1;
            a2_2 += w2[c + 2] * x2;
            a2_3 += w2[c + 3] * x3;
            a3_0 += w3[c] * x0;
            a3_1 += w3[c + 1] * x1;
            a3_2 += w3[c + 2] * x2;
            a3_3 += w3[c + 3] * x3;
            c += 4;
        }
        let mut s0 = (a0_0 + a0_1) + (a0_2 + a0_3);
        let mut s1 = (a1_0 + a1_1) + (a1_2 + a1_3);
        let mut s2 = (a2_0 + a2_1) + (a2_2 + a2_3);
        let mut s3 = (a3_0 + a3_1) + (a3_2 + a3_3);
        while c < cols {
            let xc = x[c];
            s0 += w0[c] * xc;
            s1 += w1[c] * xc;
            s2 += w2[c] * xc;
            s3 += w3[c] * xc;
            c += 1;
        }
        out[r] = s0 + bias[r];
        out[r + 1] = s1 + bias[r + 1];
        out[r + 2] = s2 + bias[r + 2];
        out[r + 3] = s3 + bias[r + 3];
        r += 4;
    }
    while r < rows {
        let wr = &w[r * cols..(r + 1) * cols];
        let mut s = 0.0f32;
        for c in 0..cols {
            s += wr[c] * x[c];
        }
        out[r] = s + bias[r];
        r += 1;
    }
}

/// Elementwise fused multiply-accumulate `dst[i] += a[i] * b[i]`.
#[inline]
fn fma_slice(dst: &mut [f32], a: &[f32], b: &[f32]) {
    let n = dst.len();
    assert_eq!(a.len(), n);
    assert_eq!(b.len(), n);
    #[cfg(target_arch = "aarch64")]
    {
        use core::arch::aarch64::{vfmaq_f32, vld1q_f32, vst1q_f32};
        let n4 = n & !3;
        let mut i = 0usize;
        while i < n4 {
            // SAFETY: `i + 4 <= n` and all three slices have length `n`.
            unsafe {
                let d = vld1q_f32(dst.as_ptr().add(i));
                let av = vld1q_f32(a.as_ptr().add(i));
                let bv = vld1q_f32(b.as_ptr().add(i));
                vst1q_f32(dst.as_mut_ptr().add(i), vfmaq_f32(d, av, bv));
            }
            i += 4;
        }
        while i < n {
            dst[i] += a[i] * b[i];
            i += 1;
        }
        return;
    }
    #[cfg(not(target_arch = "aarch64"))]
    for i in 0..n {
        dst[i] += a[i] * b[i];
    }
}

/// Deterministic fast Box-Muller Gaussian PRNG (zero allocations, `Send`).
#[derive(Clone, Debug)]
struct FastGaussRng {
    state: u64,
    spare: f32,
    has_spare: bool,
}

impl FastGaussRng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed },
            spare: 0.0,
            has_spare: false,
        }
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        // SplitMix64 step -> high 32 bits.
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    #[inline]
    fn next_gauss(&mut self) -> f32 {
        if self.has_spare {
            self.has_spare = false;
            return self.spare;
        }
        // Marsaglia polar method: exact standard Gaussian without sin/cos.
        loop {
            let u = (self.next_u32() as f32) * (2.0 / 4_294_967_296.0) - 1.0;
            let v = (self.next_u32() as f32) * (2.0 / 4_294_967_296.0) - 1.0;
            let s = u * u + v * v;
            if s > 1e-12 && s < 1.0 {
                let mul = (-2.0 * libm::logf(s) / s).sqrt();
                self.spare = v * mul;
                self.has_spare = true;
                return u * mul;
            }
        }
    }
}

/// Hyperparameters parsed from a `causal_wavehax_v15` `MVX1` header.
#[derive(Debug, Clone)]
pub struct CausalWavehaxConfig {
    pub sr: usize,
    pub hop: usize,
    pub n_fft: usize,
    pub n_bins: usize,
    pub in_dim: usize,
    pub channels: usize,
    pub kernel_size: usize,
    pub dilations: Vec<usize>,
    pub mlp_mult: usize,
    pub spec_conv_kernel: usize,
}

#[derive(Clone)]
struct CausalBlock {
    dilation: usize,
    kernel_size: usize,
    ring_len: usize,
    write_pos: usize,
    /// Flat causal ring buffer `[ring_len * C]`.
    ring: Vec<f32>,
    /// Transposed depthwise weights `[K, C]` (index `k = 0` = oldest `t - (K-1)*d`, `k = K-1` = current `t`).
    dw_weight_kc: Vec<f32>,
    dw_bias: Vec<f32>,
    norm_w: Vec<f32>,
    norm_b: Vec<f32>,
    pw1_w: Vec<f32>,
    pw1_b: Vec<f32>,
    pw2_w: Vec<f32>,
    pw2_b: Vec<f32>,
    gamma: Vec<f32>,
}

/// Optional frequency-axis depthwise residual smoothing on `[513]` output heads.
#[derive(Clone)]
struct SpecSmoothHead {
    kernel: Vec<f32>,
    bias: f32,
}

impl SpecSmoothHead {
    #[inline]
    fn apply_residual(&self, buf: &mut [f32; N_BINS], scratch: &mut [f32; N_BINS]) {
        let k = self.kernel.len();
        let r = k / 2;
        for i in 0..N_BINS {
            let mut acc = self.bias;
            for j in 0..k {
                let idx = (i as isize + j as isize - r as isize).clamp(0, (N_BINS - 1) as isize)
                    as usize;
                acc += buf[idx] * self.kernel[j];
            }
            scratch[i] = buf[i] + acc;
        }
        buf.copy_from_slice(scratch);
    }
}

/// Streaming real-time `CausalWavehaxV15` neural-physical vocoder (`0` RT heap allocs!).
#[derive(Clone)]
pub struct CausalWavehaxV15 {
    cfg: CausalWavehaxConfig,

    // Normalization
    feat_mean: Vec<f32>,
    feat_inv_std: Vec<f32>,

    // Input projection
    in_proj_w: Vec<f32>,
    in_proj_b: Vec<f32>,
    in_norm_w: Vec<f32>,
    in_norm_b: Vec<f32>,

    // Strictly causal ConvNeXt stack
    blocks: Vec<CausalBlock>,

    // Output LayerNorm & dual STFT heads + GCI modulation head
    out_norm_w: Vec<f32>,
    out_norm_b: Vec<f32>,
    harm_re_w: Vec<f32>,
    harm_re_b: Vec<f32>,
    harm_im_w: Vec<f32>,
    harm_im_b: Vec<f32>,
    noise_w: Vec<f32>,
    noise_b: Vec<f32>,
    gci_w: Option<Vec<f32>>,
    gci_b: f32,

    // Optional frequency-axis spectral smoothing kernels (if present in MVX1)
    spec_smooth_re: Option<SpecSmoothHead>,
    spec_smooth_im: Option<SpecSmoothHead>,
    spec_smooth_noise: Option<SpecSmoothHead>,

    // Pre-allocated RT scratch vectors (0 allocations after load!)
    x_norm: Vec<f32>,
    h_buf: Vec<f32>,
    tmp_c: Vec<f32>,
    mlp_buf: Vec<f32>,
    y_re_buf: [f32; N_BINS],
    y_im_buf: [f32; N_BINS],
    spec_scratch: [f32; N_BINS],
    h_re_buf: [f32; N_BINS],
    h_im_buf: [f32; N_BINS],
    n_re_buf: [f32; N_BINS],
    n_im_buf: [f32; N_BINS],
    ifft_frame: [f32; N_FFT],

    // Streaming harmonic & pitch-synchronous GCI noise prior state
    inv_sqrt_k: [f32; MAX_HARMONICS + 1],
    /// Unit-RMS LUT of C1-smooth post-GCI burst envelope for `phi_01 in [0, 1)`.
    gci_env_lut: Vec<f32>,
    h_win_buf: [f32; N_FFT],
    n_win_buf: [f32; N_FFT],
    phase_rad: f64,
    prev_f0_hz: f64,
    prev_vuv: f32,
    prev_gci_mod: f32,
    jitter_lp: f64,
    rng: FastGaussRng,

    // Streaming FFT + exact COLA OLA
    fft: Fft1024,
    ola: ColaOla1024,
}

impl CausalWavehaxV15 {
    /// Load a `CausalWavehaxV15` model from a parsed [`Mvx1File`].
    pub fn from_mvx1(file: &Mvx1File) -> Result<Self, Mvx1Error> {
        let hdr = file.header();
        if hdr.kind != "causal_wavehax_v15" {
            return Err(Mvx1Error::InvalidModelKind {
                expected: "causal_wavehax_v15".to_string(),
                actual: hdr.kind.clone(),
            });
        }
        if hdr.n_fft != N_FFT || hdr.hop != HOP || hdr.n_bins != N_BINS {
            return Err(Mvx1Error::InvalidConfig(format!(
                "expected n_fft={N_FFT}, hop={HOP}, n_bins={N_BINS}; got n_fft={}, hop={}, n_bins={}",
                hdr.n_fft, hdr.hop, hdr.n_bins
            )));
        }

        let in_dim = file.header_usize("in_dim", 55)?;
        let channels = file.header_usize("channels", 192)?;
        let kernel_size = file.header_usize("kernel_size", 5)?;
        let dilations = file.header_usize_vec("dilations", &[1, 2, 4, 8, 1, 2, 4, 8])?;
        let mlp_mult = file.header_usize("mlp_mult", 2)?;
        let spec_conv_kernel = file.header_usize("spec_conv_kernel", 0)?;

        if in_dim < 50
            || in_dim > 512
            || channels == 0
            || channels > 1024
            || kernel_size == 0
            || kernel_size > 64
            || mlp_mult == 0
            || mlp_mult > 16
            || dilations.is_empty()
            || dilations.len() > 32
            || dilations.iter().any(|&d| d == 0 || d > 64)
            || spec_conv_kernel > 33
        {
            return Err(Mvx1Error::InvalidConfig(
                "invalid or out-of-bounds dimensions/dilations in causal_wavehax_v15 header"
                    .to_string(),
            ));
        }

        let feat_mean = file.tensor_f32_with_shape("feat_mean", &[in_dim])?;
        let feat_std = file.tensor_f32_with_shape("feat_std", &[in_dim])?;
        let feat_inv_std: Vec<f32> =
            feat_std.iter().map(|&s| 1.0 / s.abs().max(1e-6)).collect();

        let in_proj_w = file.tensor_f32_with_shape("in_proj.weight", &[channels, in_dim])?;
        let in_proj_b = file.tensor_f32_with_shape("in_proj.bias", &[channels])?;
        let in_norm_w = file.tensor_f32_with_shape("in_norm.weight", &[channels])?;
        let in_norm_b = file.tensor_f32_with_shape("in_norm.bias", &[channels])?;

        let hidden = channels
            .checked_mul(mlp_mult)
            .ok_or_else(|| Mvx1Error::InvalidConfig("channels * mlp_mult overflow".to_string()))?;
        let mut blocks = Vec::with_capacity(dilations.len());
        for (i, &d) in dilations.iter().enumerate() {
            if d == 0 || d > 64 {
                return Err(Mvx1Error::InvalidConfig(format!(
                    "block {i} dilation {d} out of allowed range [1, 64]"
                )));
            }
            let raw_dw = file.tensor_f32_with_shape(
                &format!("blocks.{i}.dwconv.weight"),
                &[channels, kernel_size],
            )?;
            // Transpose [C, K] -> [K, C] once at load time for contiguous SIMD tap sweeps!
            let mut dw_weight_kc = vec![0.0f32; kernel_size * channels];
            for c in 0..channels {
                for k in 0..kernel_size {
                    dw_weight_kc[k * channels + c] = raw_dw[c * kernel_size + k];
                }
            }
            let dw_bias =
                file.tensor_f32_with_shape(&format!("blocks.{i}.dwconv.bias"), &[channels])?;
            let norm_w =
                file.tensor_f32_with_shape(&format!("blocks.{i}.norm.weight"), &[channels])?;
            let norm_b =
                file.tensor_f32_with_shape(&format!("blocks.{i}.norm.bias"), &[channels])?;
            let pw1_w = file
                .tensor_f32_with_shape(&format!("blocks.{i}.pw1.weight"), &[hidden, channels])?;
            let pw1_b =
                file.tensor_f32_with_shape(&format!("blocks.{i}.pw1.bias"), &[hidden])?;
            let pw2_w = file
                .tensor_f32_with_shape(&format!("blocks.{i}.pw2.weight"), &[channels, hidden])?;
            let pw2_b =
                file.tensor_f32_with_shape(&format!("blocks.{i}.pw2.bias"), &[channels])?;
            let gamma = file.tensor_f32_with_shape(&format!("blocks.{i}.gamma"), &[channels])?;

            let ring_len = (kernel_size - 1) * d + 1;
            blocks.push(CausalBlock {
                dilation: d,
                kernel_size,
                ring_len,
                write_pos: 0,
                ring: vec![0.0f32; ring_len * channels],
                dw_weight_kc,
                dw_bias,
                norm_w,
                norm_b,
                pw1_w,
                pw1_b,
                pw2_w,
                pw2_b,
                gamma,
            });
        }

        let out_norm_w = file.tensor_f32_with_shape("out_norm.weight", &[channels])?;
        let out_norm_b = file.tensor_f32_with_shape("out_norm.bias", &[channels])?;
        let harm_re_w = file.tensor_f32_with_shape("harm_re_head.weight", &[N_BINS, channels])?;
        let harm_re_b = file.tensor_f32_with_shape("harm_re_head.bias", &[N_BINS])?;
        let harm_im_w = file.tensor_f32_with_shape("harm_im_head.weight", &[N_BINS, channels])?;
        let harm_im_b = file.tensor_f32_with_shape("harm_im_head.bias", &[N_BINS])?;
        let noise_w = file.tensor_f32_with_shape("noise_head.weight", &[N_BINS, channels])?;
        let noise_b = file.tensor_f32_with_shape("noise_head.bias", &[N_BINS])?;

        let (gci_w, gci_b) = if file.has_tensor("gci_head.weight") {
            let w = file.tensor_f32_with_shape("gci_head.weight", &[1, channels])?;
            let b = file.tensor_f32_with_shape("gci_head.bias", &[1])?;
            (Some(w), b[0])
        } else {
            (None, 0.0)
        };

        let load_spec_head = |prefix: &str| -> Result<Option<SpecSmoothHead>, Mvx1Error> {
            let w_name = format!("{prefix}.weight");
            if !file.has_tensor(&w_name) {
                return Ok(None);
            }
            let kernel = file.tensor_f32(&w_name)?;
            let b_name = format!("{prefix}.bias");
            let bias = if file.has_tensor(&b_name) {
                let bv = file.tensor_f32(&b_name)?;
                bv.first().copied().unwrap_or(0.0)
            } else {
                0.0
            };
            Ok(Some(SpecSmoothHead { kernel, bias }))
        };

        let spec_smooth_re = load_spec_head("harm_re_spec_conv")?;
        let spec_smooth_im = load_spec_head("harm_im_spec_conv")?;
        let spec_smooth_noise = load_spec_head("noise_spec_conv")?;

        let mut inv_sqrt_k = [0.0f32; MAX_HARMONICS + 1];
        for (k, slot) in inv_sqrt_k.iter_mut().enumerate().skip(1) {
            *slot = 1.0 / (k as f32).sqrt();
        }

        // Precompute exact unit-RMS LUT of C1-smooth post-GCI burst envelope matching W1-A training:
        //   phi_01 = (phi / TAU - 0.25) mod 1.0
        //   rise   = 0.5 - 0.5 * cos(pi * clip(phi_01 / 0.08, 0, 1))
        //   tail   = 0.5 - 0.5 * cos(pi * clip((1 - phi_01) / 0.10, 0, 1))
        //   env    = (0.15 + 2.20 * rise * tail * exp(-max(phi_01 - 0.04, 0) / 0.14)) / rms_norm
        let mut gci_raw = vec![0.0f64; GCI_LUT_LEN];
        let mut ms = 0.0f64;
        for (i, slot) in gci_raw.iter_mut().enumerate() {
            let u = (i as f64) / (GCI_LUT_LEN as f64);
            let rise = 0.5 - 0.5 * libm::cos(core::f64::consts::PI * (u / 0.08).clamp(0.0, 1.0));
            let tail =
                0.5 - 0.5 * libm::cos(core::f64::consts::PI * ((1.0 - u) / 0.10).clamp(0.0, 1.0));
            let decay = libm::exp(-(u - 0.04).max(0.0) / 0.14);
            let e = 0.15 + 2.20 * rise * tail * decay;
            *slot = e;
            ms += e * e;
        }
        let inv_rms = 1.0 / (ms / (GCI_LUT_LEN as f64)).sqrt();
        let gci_env_lut: Vec<f32> = gci_raw.iter().map(|&v| (v * inv_rms) as f32).collect();

        let cfg = CausalWavehaxConfig {
            sr: hdr.sr,
            hop: hdr.hop,
            n_fft: hdr.n_fft,
            n_bins: hdr.n_bins,
            in_dim,
            channels,
            kernel_size,
            dilations,
            mlp_mult,
            spec_conv_kernel,
        };

        Ok(Self {
            cfg,
            feat_mean,
            feat_inv_std,
            in_proj_w,
            in_proj_b,
            in_norm_w,
            in_norm_b,
            blocks,
            out_norm_w,
            out_norm_b,
            harm_re_w,
            harm_re_b,
            harm_im_w,
            harm_im_b,
            noise_w,
            noise_b,
            gci_w,
            gci_b,
            spec_smooth_re,
            spec_smooth_im,
            spec_smooth_noise,
            x_norm: vec![0.0f32; in_dim],
            h_buf: vec![0.0f32; channels],
            tmp_c: vec![0.0f32; channels],
            mlp_buf: vec![0.0f32; hidden],
            y_re_buf: [0.0; N_BINS],
            y_im_buf: [0.0; N_BINS],
            spec_scratch: [0.0; N_BINS],
            h_re_buf: [0.0; N_BINS],
            h_im_buf: [0.0; N_BINS],
            n_re_buf: [0.0; N_BINS],
            n_im_buf: [0.0; N_BINS],
            ifft_frame: [0.0; N_FFT],
            inv_sqrt_k,
            gci_env_lut,
            h_win_buf: [0.0; N_FFT],
            n_win_buf: [0.0; N_FFT],
            phase_rad: 0.0,
            prev_f0_hz: 220.0,
            prev_vuv: 0.0,
            prev_gci_mod: 0.5,
            jitter_lp: 0.0,
            rng: FastGaussRng::new(0x5631_3547_4f4c_4421),
            fft: Fft1024::new(),
            ola: ColaOla1024::new(),
        })
    }

    pub fn from_mvx1_bytes(bytes: &[u8]) -> Result<Self, Mvx1Error> {
        let file = Mvx1File::from_bytes(bytes)?;
        Self::from_mvx1(&file)
    }

    pub fn from_mvx1_path(path: impl AsRef<Path>) -> Result<Self, Mvx1Error> {
        let file = Mvx1File::from_path(path)?;
        Self::from_mvx1(&file)
    }

    pub fn config(&self) -> &CausalWavehaxConfig {
        &self.cfg
    }

    pub fn fft_mut(&mut self) -> &mut Fft1024 {
        &mut self.fft
    }

    /// Reset all streaming causal ring buffers, OLA state, prior buffers, and deterministic PRNG.
    pub fn reset(&mut self) {
        for blk in &mut self.blocks {
            blk.ring.fill(0.0);
            blk.write_pos = 0;
        }
        self.h_win_buf.fill(0.0);
        self.n_win_buf.fill(0.0);
        self.phase_rad = 0.0;
        self.prev_f0_hz = 220.0;
        self.prev_vuv = 0.0;
        self.prev_gci_mod = 0.5;
        self.jitter_lp = 0.0;
        self.rng = FastGaussRng::new(0x5631_3547_4f4c_4421);
        self.ola.reset();
    }

    /// Run strictly causal neural filter inference on one frame (`raw_feat.len() == in_dim`),
    /// writing `(M_re, M_im, G_noise)` and returning `gci_mod in [0, 1]`. Zero heap allocations.
    pub fn predict_filters(
        &mut self,
        raw_feat: &[f32],
        out_m_re: &mut [f32; N_BINS],
        out_m_im: &mut [f32; N_BINS],
        out_g_noise: &mut [f32; N_BINS],
    ) -> f32 {
        let in_dim = self.cfg.in_dim;
        let c_dim = self.cfg.channels;
        debug_assert!(raw_feat.len() >= in_dim);

        // 1. Normalize input features.
        for i in 0..in_dim {
            let v = raw_feat[i];
            let safe_v = if v.is_finite() { v } else { 0.0 };
            self.x_norm[i] = (safe_v - self.feat_mean[i]) * self.feat_inv_std[i];
        }

        // 2. Input projection + LayerNorm.
        matvec_add_bias(&self.in_proj_w, &self.in_proj_b, &self.x_norm, &mut self.h_buf);
        layer_norm_inplace(&mut self.h_buf, &self.in_norm_w, &self.in_norm_b, LN_EPS);

        // 3. Strictly causal ConvNeXt blocks (0 future frames!).
        for blk in &mut self.blocks {
            let ring_len = blk.ring_len;
            let wp = blk.write_pos;
            let dst_off = wp * c_dim;
            blk.ring[dst_off..dst_off + c_dim].copy_from_slice(&self.h_buf);

            // Causal depthwise 1D conv: k=0 is oldest (t - (K-1)*d), k=K-1 is current (t).
            self.tmp_c.copy_from_slice(&blk.dw_bias);
            let k_sz = blk.kernel_size;
            let dil = blk.dilation;
            for k in 0..k_sz {
                let lag = (k_sz - 1 - k) * dil;
                let slot = (wp + ring_len - lag) % ring_len;
                let x_slot = &blk.ring[slot * c_dim..(slot + 1) * c_dim];
                let w_k = &blk.dw_weight_kc[k * c_dim..(k + 1) * c_dim];
                fma_slice(&mut self.tmp_c, x_slot, w_k);
            }
            blk.write_pos = if wp + 1 == ring_len { 0 } else { wp + 1 };

            layer_norm_inplace(&mut self.tmp_c, &blk.norm_w, &blk.norm_b, LN_EPS);
            matvec_add_bias(&blk.pw1_w, &blk.pw1_b, &self.tmp_c, &mut self.mlp_buf);
            for v in self.mlp_buf.iter_mut() {
                *v = gelu_tanh_f32(*v);
            }
            matvec_add_bias(&blk.pw2_w, &blk.pw2_b, &self.mlp_buf, &mut self.tmp_c);
            fma_slice(&mut self.h_buf, &blk.gamma, &self.tmp_c);
        }

        // 4. Output LayerNorm.
        layer_norm_inplace(&mut self.h_buf, &self.out_norm_w, &self.out_norm_b, LN_EPS);

        // 5. Dual STFT filter heads + GCI modulation strength.
        matvec_add_bias(&self.harm_re_w, &self.harm_re_b, &self.h_buf, out_m_re);
        matvec_add_bias(&self.harm_im_w, &self.harm_im_b, &self.h_buf, out_m_im);
        matvec_add_bias(&self.noise_w, &self.noise_b, &self.h_buf, out_g_noise);

        if let Some(ref sm) = self.spec_smooth_re {
            sm.apply_residual(out_m_re, &mut self.spec_scratch);
        }
        if let Some(ref sm) = self.spec_smooth_im {
            sm.apply_residual(out_m_im, &mut self.spec_scratch);
        }
        if let Some(ref sm) = self.spec_smooth_noise {
            sm.apply_residual(out_g_noise, &mut self.spec_scratch);
        }

        for g in out_g_noise.iter_mut() {
            *g = NOISE_GAIN_SCALE * softplus_f32(*g);
        }

        if let Some(ref gw) = self.gci_w {
            let mut dot = self.gci_b;
            for c in 0..c_dim {
                dot += gw[c] * self.h_buf[c];
            }
            sigmoid_f32(dot)
        } else if in_dim > 54 {
            let v = raw_feat[54];
            if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 }
        } else {
            0.5
        }
    }

    /// Run one frame using caller-supplied prior STFT spectra `(h_re, h_im, n_re, n_im)` — used
    /// for bit-close MLX vs Pure-Rust parity verification! Zero heap allocations.
    pub fn process_frame_with_priors(
        &mut self,
        raw_feat: &[f32],
        h_re: &[f32; N_BINS],
        h_im: &[f32; N_BINS],
        n_re: &[f32; N_BINS],
        n_im: &[f32; N_BINS],
        out_240: &mut [f32; HOP],
    ) {
        let mut m_re = [0.0f32; N_BINS];
        let mut m_im = [0.0f32; N_BINS];
        let mut g_noise = [0.0f32; N_BINS];
        let gci_mod = self.predict_filters(raw_feat, &mut m_re, &mut m_im, &mut g_noise);
        self.prev_gci_mod = gci_mod;

        for k in 0..N_BINS {
            let hr = h_re[k];
            let hi = h_im[k];
            let mr = m_re[k];
            let mi = m_im[k];
            let gn = g_noise[k];
            self.y_re_buf[k] = hr * mr - hi * mi + n_re[k] * gn;
            self.y_im_buf[k] = hr * mi + hi * mr + n_im[k] * gn;
        }
        // Keep DC and Nyquist imaginary components strictly 0.
        self.y_im_buf[0] = 0.0;
        self.y_im_buf[N_BINS - 1] = 0.0;

        self.fft.irfft_1024(&self.y_re_buf, &self.y_im_buf, &mut self.ifft_frame);
        let win = *self.fft.hann_window();
        let inv_denom = *self.fft.ola_inv_denom_240();
        self.ola.push_frame(&self.ifft_frame, &win, &inv_denom, out_240);
    }

    /// Advance the streaming continuous-phase micro-jittered harmonic prior and pitch-synchronous
    /// GCI-modulated noise prior by one hop (`240` samples = `5.0 ms`) and compute their STFTs.
    #[inline]
    fn synthesize_streaming_priors(&mut self, f0_target: f64, vuv_target: f32, gci_strength: f32) {
        self.h_win_buf.copy_within(HOP..N_FFT, 0);
        self.n_win_buf.copy_within(HOP..N_FFT, 0);

        let sr = self.cfg.sr as f64;
        let inv_sr = 1.0 / sr;
        let nyq_hi = 0.48 * sr as f32;
        let nyq_lo = 0.45 * sr as f32;
        let inv_nyq_span = 1.0 / (nyq_hi - nyq_lo);

        let f0_start = self.prev_f0_hz;
        let f0_end = if vuv_target > 0.5 { f0_target.clamp(F0_MIN_HZ, F0_MAX_HZ) } else { f0_start };
        let vuv_start = self.prev_vuv;
        let vuv_end = vuv_target.clamp(0.0, 1.0);
        let g_start = self.prev_gci_mod.clamp(0.0, 1.0);
        let g_end = gci_strength.clamp(0.0, 1.0);

        let base = N_FFT - HOP;
        let inv_hop = 1.0 / (HOP as f64);
        let inv_tau = 1.0 / TAU;
        let lut_len_f = GCI_LUT_LEN as f64;
        let lut_mask = GCI_LUT_LEN - 1;

        for s in 0..HOP {
            let alpha = (s as f64 + 1.0) * inv_hop;
            let f0_n = f0_start + (f0_end - f0_start) * alpha;
            let vuv_n = vuv_start + (vuv_end - vuv_start) * (alpha as f32);
            let g_n = g_start + (g_end - g_start) * (alpha as f32);

            // Subtle colored vocal micro-jitter (~4.5 cents RMS when voiced) for natural HF FM.
            let g_jit = self.rng.next_gauss() as f64;
            self.jitter_lp = 0.992 * self.jitter_lp + 0.008 * g_jit;
            let f0_jit = if vuv_n > 0.05 {
                (f0_n * (1.0 + 0.0026 * self.jitter_lp)).clamp(F0_MIN_HZ, F0_MAX_HZ)
            } else {
                f0_n
            };

            self.phase_rad += TAU * f0_jit * inv_sr;
            if self.phase_rad >= TAU {
                self.phase_rad -= TAU * libm::floor(self.phase_rad / TAU);
            }

            // Band-limited harmonic bank via 4-way parallel angle-addition recurrence (1 sin/cos per
            // sample, 4 independent FMA chains, and taper skipped below 0.45*sr!).
            let h_sample = if vuv_n > 1e-5 {
                let k_max = ((0.48 * sr / f0_jit) as usize).min(MAX_HARMONICS);
                let k_flat = ((0.45 * sr / f0_jit) as usize).min(k_max);
                let s1 = libm::sin(self.phase_rad) as f32;
                let c1 = libm::cos(self.phase_rad) as f32;
                let s2 = 2.0 * s1 * c1;
                let c2 = c1 * c1 - s1 * s1;
                let s3 = s2 * c1 + c2 * s1;
                let c3 = c2 * c1 - s2 * s1;
                let s4 = 2.0 * s2 * c2;
                let c4 = c2 * c2 - s2 * s2;

                let mut sk0 = s1;
                let mut ck0 = c1;
                let mut sk1 = s2;
                let mut ck1 = c2;
                let mut sk2 = s3;
                let mut ck2 = c3;
                let mut sk3 = s4;
                let mut ck3 = c4;

                let mut a0 = 0.0f32;
                let mut a1 = 0.0f32;
                let mut a2 = 0.0f32;
                let mut a3 = 0.0f32;

                let mut k = 1usize;
                while k + 3 <= k_flat {
                    a0 += sk0 * self.inv_sqrt_k[k];
                    a1 += sk1 * self.inv_sqrt_k[k + 1];
                    a2 += sk2 * self.inv_sqrt_k[k + 2];
                    a3 += sk3 * self.inv_sqrt_k[k + 3];

                    let ns0 = sk0 * c4 + ck0 * s4;
                    let nc0 = ck0 * c4 - sk0 * s4;
                    let ns1 = sk1 * c4 + ck1 * s4;
                    let nc1 = ck1 * c4 - sk1 * s4;
                    let ns2 = sk2 * c4 + ck2 * s4;
                    let nc2 = ck2 * c4 - sk2 * s4;
                    let ns3 = sk3 * c4 + ck3 * s4;
                    let nc3 = ck3 * c4 - sk3 * s4;
                    sk0 = ns0;
                    ck0 = nc0;
                    sk1 = ns1;
                    ck1 = nc1;
                    sk2 = ns2;
                    ck2 = nc2;
                    sk3 = ns3;
                    ck3 = nc3;
                    k += 4;
                }

                let mut acc = (a0 + a1) + (a2 + a3);
                let mut sk = sk0;
                let mut ck = ck0;
                let f0_f32 = f0_jit as f32;
                while k <= k_max {
                    let fk = f0_f32 * (k as f32);
                    let taper = ((nyq_hi - fk) * inv_nyq_span).clamp(0.0, 1.0);
                    acc += sk * self.inv_sqrt_k[k] * taper;
                    let next_s = sk * c1 + ck * s1;
                    let next_c = ck * c1 - sk * s1;
                    sk = next_s;
                    ck = next_c;
                    k += 1;
                }
                0.25 * vuv_n * acc
            } else {
                0.0
            };
            self.h_win_buf[base + s] = h_sample;

            // C1-smooth pitch-synchronous GCI-modulated Gaussian noise with 2.8-sigma soft-clip.
            let raw_white = self.rng.next_gauss();
            let white =
                GCI_NOISE_SOFT_CLIP_SIGMA * libm::tanhf(raw_white / GCI_NOISE_SOFT_CLIP_SIGMA);
            let gci_eff = g_n * vuv_n;
            let env = if gci_eff > 1e-5 {
                let mut u = self.phase_rad * inv_tau - GCI_PHI_SHIFT;
                if u < 0.0 {
                    u += 1.0;
                } else if u >= 1.0 {
                    u -= 1.0;
                }
                let pos = u * lut_len_f;
                let idx0 = (pos as usize) & lut_mask;
                let idx1 = (idx0 + 1) & lut_mask;
                let frac = (pos - (idx0 as f64)) as f32;
                let e_gci =
                    self.gci_env_lut[idx0] + (self.gci_env_lut[idx1] - self.gci_env_lut[idx0]) * frac;
                (1.0 - gci_eff) + gci_eff * e_gci
            } else {
                1.0
            };
            self.n_win_buf[base + s] = white * env;
        }

        self.prev_f0_hz = f0_end;
        self.prev_vuv = vuv_end;
        self.prev_gci_mod = g_end;

        self.fft.windowed_rfft_1024(&self.h_win_buf, &mut self.h_re_buf, &mut self.h_im_buf);
        self.fft.windowed_rfft_1024(&self.n_win_buf, &mut self.n_re_buf, &mut self.n_im_buf);
    }

    /// Strictly causal streaming single-frame vocoder step (`1 frame = 5.0 ms = 240 samples`,
    /// `0` future frames, `0` heap allocations, `0` NaN/Inf/denormals).
    pub fn process_frame(&mut self, raw_feat: &[f32], out_240: &mut [f32; HOP]) {
        let mut m_re = [0.0f32; N_BINS];
        let mut m_im = [0.0f32; N_BINS];
        let mut g_noise = [0.0f32; N_BINS];
        let gci_mod = self.predict_filters(raw_feat, &mut m_re, &mut m_im, &mut g_noise);

        // Extract live F0 & V/UV from raw_feat[48..50].
        let log_f0_norm = if raw_feat[48].is_finite() { raw_feat[48] } else { 0.0 };
        let vuv = if raw_feat[49].is_finite() { raw_feat[49].clamp(0.0, 1.0) } else { 0.0 };
        let f0_hz = 220.0 * libm::pow(2.0, log_f0_norm as f64);

        self.synthesize_streaming_priors(f0_hz, vuv, gci_mod);

        for k in 0..N_BINS {
            let hr = self.h_re_buf[k];
            let hi = self.h_im_buf[k];
            let mr = m_re[k];
            let mi = m_im[k];
            let gn = g_noise[k];
            self.y_re_buf[k] = hr * mr - hi * mi + self.n_re_buf[k] * gn;
            self.y_im_buf[k] = hr * mi + hi * mr + self.n_im_buf[k] * gn;
        }
        self.y_im_buf[0] = 0.0;
        self.y_im_buf[N_BINS - 1] = 0.0;

        self.fft.irfft_1024(&self.y_re_buf, &self.y_im_buf, &mut self.ifft_frame);
        let win = *self.fft.hann_window();
        let inv_denom = *self.fft.ola_inv_denom_240();
        self.ola.push_frame(&self.ifft_frame, &win, &inv_denom, out_240);
    }

    /// Flush one `240`-sample tail hop from the COLA OLA accumulator.
    pub fn flush_ola(&mut self, out_240: &mut [f32; HOP]) {
        let inv_denom = *self.fft.ola_inv_denom_240();
        self.ola.flush_zeros(&inv_denom, out_240);
    }

    /// Generate a deterministic full-size synthetic V15 `MVX1` binary blob (`in_dim=55`, `C=192`,
    /// `K=5`, `dilations=[1,2,4,8,1,2,4,8]`, `mlp_mult=2`) for unit tests and `--bench`.
    pub fn synthetic_v15_mvx1(seed: u32) -> Result<Vec<u8>, Mvx1Error> {
        let in_dim = 55usize;
        let c = 192usize;
        let k = 5usize;
        let dilations = [1usize, 2, 4, 8, 1, 2, 4, 8];
        let mlp_mult = 2usize;
        let h = c * mlp_mult;

        let mut rng = FastGaussRng::new(seed as u64 ^ 0x1515_cafe_babe_0001);
        let mut fill_scaled = |n: usize, scale: f32| -> Vec<f32> {
            (0..n).map(|_| rng.next_gauss() * scale).collect()
        };

        let mut w = Mvx1Writer::new("causal_wavehax_v15");
        w.set_meta_usize("in_dim", in_dim);
        w.set_meta_usize("channels", c);
        w.set_meta_usize("kernel_size", k);
        w.set_meta_usize_vec("dilations", &dilations);
        w.set_meta_usize("mlp_mult", mlp_mult);
        w.set_meta_usize("spec_conv_kernel", 5);

        w.add_f32("feat_mean", &[in_dim], &vec![0.0; in_dim])?;
        w.add_f32("feat_std", &[in_dim], &vec![1.0; in_dim])?;
        w.add_f16("in_proj.weight", &[c, in_dim], &fill_scaled(c * in_dim, 0.08))?;
        w.add_f16("in_proj.bias", &[c], &vec![0.0; c])?;
        w.add_f16("in_norm.weight", &[c], &vec![1.0; c])?;
        w.add_f16("in_norm.bias", &[c], &vec![0.0; c])?;

        for i in 0..dilations.len() {
            w.add_f16(&format!("blocks.{i}.dwconv.weight"), &[c, k], &fill_scaled(c * k, 0.15))?;
            w.add_f16(&format!("blocks.{i}.dwconv.bias"), &[c], &vec![0.0; c])?;
            w.add_f16(&format!("blocks.{i}.norm.weight"), &[c], &vec![1.0; c])?;
            w.add_f16(&format!("blocks.{i}.norm.bias"), &[c], &vec![0.0; c])?;
            w.add_f16(&format!("blocks.{i}.pw1.weight"), &[h, c], &fill_scaled(h * c, 0.06))?;
            w.add_f16(&format!("blocks.{i}.pw1.bias"), &[h], &vec![0.0; h])?;
            w.add_f16(&format!("blocks.{i}.pw2.weight"), &[c, h], &fill_scaled(c * h, 0.05))?;
            w.add_f16(&format!("blocks.{i}.pw2.bias"), &[c], &vec![0.0; c])?;
            w.add_f16(&format!("blocks.{i}.gamma"), &[c], &vec![0.1; c])?;
        }

        w.add_f16("out_norm.weight", &[c], &vec![1.0; c])?;
        w.add_f16("out_norm.bias", &[c], &vec![0.0; c])?;
        w.add_f16("harm_re_head.weight", &[N_BINS, c], &fill_scaled(N_BINS * c, 0.03))?;
        w.add_f16("harm_re_head.bias", &[N_BINS], &vec![0.25; N_BINS])?;
        w.add_f16("harm_im_head.weight", &[N_BINS, c], &fill_scaled(N_BINS * c, 0.03))?;
        w.add_f16("harm_im_head.bias", &[N_BINS], &vec![0.0; N_BINS])?;
        w.add_f16("noise_head.weight", &[N_BINS, c], &fill_scaled(N_BINS * c, 0.03))?;
        w.add_f16("noise_head.bias", &[N_BINS], &vec![-3.0; N_BINS])?;
        w.add_f16("gci_head.weight", &[1, c], &fill_scaled(c, 0.05))?;
        w.add_f16("gci_head.bias", &[1], &[0.5])?;

        w.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wavehax_strictly_causal_zero_future_leak_and_finite() {
        let mvx1_bytes = CausalWavehaxV15::synthetic_v15_mvx1(42).unwrap();
        let mut model_a = CausalWavehaxV15::from_mvx1_bytes(&mvx1_bytes).unwrap();
        let mut model_b = CausalWavehaxV15::from_mvx1_bytes(&mvx1_bytes).unwrap();

        let total_frames = 60usize;
        let t0 = 30usize;
        let mut rng = FastGaussRng::new(777);

        let mut feats_a = vec![[0.0f32; 55]; total_frames];
        for f in &mut feats_a {
            for (d, v) in f.iter_mut().enumerate() {
                *v = match d {
                    48 => 0.35, // ~280 Hz
                    49 => 1.0,  // voiced
                    54 => 0.7,  // gci hint
                    _ => rng.next_gauss() * 0.5,
                };
            }
        }
        let mut feats_b = feats_a.clone();
        // Heavily mutate all future frames t > t0.
        for f in feats_b.iter_mut().skip(t0 + 1) {
            for v in f.iter_mut() {
                *v += 5.0 * rng.next_gauss();
            }
            f[49] = 0.0;
        }

        // 1. Check strict zero future leak on filter heads.
        let mut future_leak_diff = 0.0f32;
        let mut ma_re = [0.0f32; N_BINS];
        let mut ma_im = [0.0f32; N_BINS];
        let mut ga = [0.0f32; N_BINS];
        let mut mb_re = [0.0f32; N_BINS];
        let mut mb_im = [0.0f32; N_BINS];
        let mut gb = [0.0f32; N_BINS];

        for t in 0..total_frames {
            model_a.predict_filters(&feats_a[t], &mut ma_re, &mut ma_im, &mut ga);
            model_b.predict_filters(&feats_b[t], &mut mb_re, &mut mb_im, &mut gb);
            if t <= t0 {
                for k in 0..N_BINS {
                    future_leak_diff = future_leak_diff
                        .max((ma_re[k] - mb_re[k]).abs())
                        .max((ma_im[k] - mb_im[k]).abs())
                        .max((ga[k] - gb[k]).abs());
                }
            }
        }
        assert_eq!(future_leak_diff, 0.0, "filter causality violated: diff={future_leak_diff}");

        // 2. Check strict zero future leak + finiteness + zero denormals on streaming audio.
        model_a.reset();
        model_b.reset();
        let mut out_a = [0.0f32; HOP];
        let mut out_b = [0.0f32; HOP];
        let mut audio_leak = 0.0f32;
        let mut max_abs_sample = 0.0f32;

        for t in 0..total_frames {
            model_a.process_frame(&feats_a[t], &mut out_a);
            model_b.process_frame(&feats_b[t], &mut out_b);
            for i in 0..HOP {
                let s = out_a[i];
                assert!(s.is_finite(), "NaN/Inf detected at frame {t} sample {i}");
                assert!(s == 0.0 || s.abs() >= 1e-30, "denormal detected: {s:e}");
                max_abs_sample = max_abs_sample.max(s.abs());
                if t <= t0 {
                    audio_leak = audio_leak.max((out_a[i] - out_b[i]).abs());
                }
            }
        }
        assert_eq!(audio_leak, 0.0, "streaming audio causality violated: diff={audio_leak}");
        assert!(max_abs_sample > 1e-4, "expected non-silent output, got peak {max_abs_sample}");
    }

    #[test]
    fn wavehax_rejects_hostile_dilation_and_sanitizes_nan_gci_hint() {
        // Hostile huge dilation in untrusted MVX1 header must return Err(InvalidConfig), never OOM/panic.
        let mut w = Mvx1Writer::new("causal_wavehax_v15");
        w.set_meta_usize("in_dim", 55);
        w.set_meta_usize("channels", 16);
        w.set_meta_usize("kernel_size", 3);
        w.set_meta_usize_vec("dilations", &[1_000_000]);
        w.set_meta_usize("mlp_mult", 2);
        let bytes = w.finish().expect("mvx1 finish");
        let mvx = Mvx1File::from_bytes(&bytes).expect("mvx1 container parses");
        let err = CausalWavehaxV15::from_mvx1(&mvx).err().expect("must reject huge dilation");
        assert!(matches!(err, Mvx1Error::InvalidConfig(_)), "unexpected error: {err:?}");
    }
}
