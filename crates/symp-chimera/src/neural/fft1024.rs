//! Pure-Rust, zero-allocation Radix-2 `1024`-point Real FFT / Inverse Real FFT and exact
//! COLA Overlap-Add (`hop = 240`, `n_fft = 1024`, periodic Hann window).
//!
//! Uses a packed 512-point complex radix-2 Cooley-Tukey core (`2×` faster than a 1024-point
//! complex FFT) with all twiddle factors, bit-reversal permutation, Hann window, COLA denominator,
//! and scratch buffers pre-allocated inside [`Fft1024`]. Zero heap allocations occur during
//! [`Fft1024::rfft_1024`], [`Fft1024::irfft_1024`], or [`ColaOla1024::push_frame`].

use core::f64::consts::TAU;

pub const N_FFT: usize = 1024;
pub const N_HALF: usize = 512;
pub const N_BINS: usize = 513;
pub const HOP: usize = 240;

/// Precomputed 1024-point Real FFT / IRFFT engine with zero runtime allocations.
#[derive(Clone)]
pub struct Fft1024 {
    bitrev: [u16; N_HALF],
    /// Complex 512-pt FFT twiddles: `cos(-2π k / 512)`, `sin(-2π k / 512)` for `k = 0..256`.
    tw512_re: [f32; N_HALF / 2],
    tw512_im: [f32; N_HALF / 2],
    /// Real-FFT unpack twiddles: `cos(-2π k / 1024)`, `sin(-2π k / 1024)` for `k = 0..256`.
    unpack_re: [f32; N_HALF / 2],
    unpack_im: [f32; N_HALF / 2],
    /// Periodic Hann window: `0.5 - 0.5 * cos(2π n / 1024)`.
    hann: [f32; N_FFT],
    /// Exact steady-state COLA squared-window sum for `hop = 240`.
    ola_denom: [f32; HOP],
    /// Precomputed reciprocal `1.0 / ola_denom[s]`.
    ola_inv_denom: [f32; HOP],
    /// Internal zero-alloc complex scratch buffers.
    buf_re: [f32; N_HALF],
    buf_im: [f32; N_HALF],
    /// Internal zero-alloc windowed time-domain scratch buffer.
    time_scratch: [f32; N_FFT],
}

impl Default for Fft1024 {
    fn default() -> Self {
        Self::new()
    }
}

impl Fft1024 {
    pub fn new() -> Self {
        // 9-bit reversal for N_HALF = 512 = 2^9.
        let mut bitrev = [0u16; N_HALF];
        for (i, slot) in bitrev.iter_mut().enumerate() {
            let mut x = i;
            let mut r = 0usize;
            for _ in 0..9 {
                r = (r << 1) | (x & 1);
                x >>= 1;
            }
            *slot = r as u16;
        }

        let mut tw512_re = [0.0f32; N_HALF / 2];
        let mut tw512_im = [0.0f32; N_HALF / 2];
        for k in 0..(N_HALF / 2) {
            let angle = -TAU * (k as f64) / (N_HALF as f64);
            tw512_re[k] = libm::cos(angle) as f32;
            tw512_im[k] = libm::sin(angle) as f32;
        }

        let mut unpack_re = [0.0f32; N_HALF / 2];
        let mut unpack_im = [0.0f32; N_HALF / 2];
        for k in 0..(N_HALF / 2) {
            let angle = -TAU * (k as f64) / (N_FFT as f64);
            unpack_re[k] = libm::cos(angle) as f32;
            unpack_im[k] = libm::sin(angle) as f32;
        }

        let mut hann = [0.0f32; N_FFT];
        let mut hann_f64 = [0.0f64; N_FFT];
        for n in 0..N_FFT {
            let w = 0.5 - 0.5 * libm::cos(TAU * (n as f64) / (N_FFT as f64));
            hann_f64[n] = w;
            hann[n] = w as f32;
        }

        let mut ola_denom = [0.0f32; HOP];
        let mut ola_inv_denom = [0.0f32; HOP];
        for s in 0..HOP {
            let mut sum = 0.0f64;
            let mut idx = s;
            while idx < N_FFT {
                let w = hann_f64[idx];
                sum += w * w;
                idx += HOP;
            }
            ola_denom[s] = sum as f32;
            ola_inv_denom[s] = (1.0 / sum.max(1e-12)) as f32;
        }

        Self {
            bitrev,
            tw512_re,
            tw512_im,
            unpack_re,
            unpack_im,
            hann,
            ola_denom,
            ola_inv_denom,
            buf_re: [0.0; N_HALF],
            buf_im: [0.0; N_HALF],
            time_scratch: [0.0; N_FFT],
        }
    }

    #[inline]
    pub fn hann_window(&self) -> &[f32; N_FFT] {
        &self.hann
    }

    #[inline]
    pub fn ola_denom_240(&self) -> &[f32; HOP] {
        &self.ola_denom
    }

    #[inline]
    pub fn ola_inv_denom_240(&self) -> &[f32; HOP] {
        &self.ola_inv_denom
    }

    /// In-place 512-point forward complex radix-2 Cooley-Tukey FFT on `(buf_re, buf_im)`.
    #[inline]
    fn fft512_forward_inplace(&mut self) {
        let re = &mut self.buf_re;
        let im = &mut self.buf_im;

        // Stage 1 (m = 2, twiddle = 1).
        let mut i = 0;
        while i < N_HALF {
            let r0 = re[i];
            let i0 = im[i];
            let r1 = re[i + 1];
            let i1 = im[i + 1];
            re[i] = r0 + r1;
            im[i] = i0 + i1;
            re[i + 1] = r0 - r1;
            im[i + 1] = i0 - i1;
            i += 2;
        }

        // Stages 2..=9 (m = 4, 8, 16, 32, 64, 128, 256, 512).
        let mut half = 2usize;
        let mut step = N_HALF / 4; // 128 -> 64 -> ... -> 1
        while half < N_HALF {
            let m = half << 1;
            let mut base = 0usize;
            while base < N_HALF {
                for j in 0..half {
                    let tw_idx = j * step;
                    let wr = self.tw512_re[tw_idx];
                    let wi = self.tw512_im[tw_idx];

                    let a = base + j;
                    let b = a + half;
                    let br = re[b];
                    let bi = im[b];
                    let tr = wr * br - wi * bi;
                    let ti = wr * bi + wi * br;

                    let ar = re[a];
                    let ai = im[a];
                    re[a] = ar + tr;
                    im[a] = ai + ti;
                    re[b] = ar - tr;
                    im[b] = ai - ti;
                }
                base += m;
            }
            half = m;
            step >>= 1;
        }
    }

    /// Zero-allocation 1024-point real FFT (`input[0..1024] -> (out_re[0..513], out_im[0..513])`).
    ///
    /// Matches NumPy / MLX `rfft(x, n=1024)` normalization identically.
    pub fn rfft_1024(
        &mut self,
        input: &[f32; N_FFT],
        out_re: &mut [f32; N_BINS],
        out_im: &mut [f32; N_BINS],
    ) {
        // Pack x[2k] + i*x[2k+1] directly in bit-reversed order.
        for i in 0..N_HALF {
            let src = self.bitrev[i] as usize;
            self.buf_re[i] = input[src * 2];
            self.buf_im[i] = input[src * 2 + 1];
        }

        self.fft512_forward_inplace();

        // Unpack DC (bin 0) and Nyquist (bin 512).
        let z0_re = self.buf_re[0];
        let z0_im = self.buf_im[0];
        out_re[0] = z0_re + z0_im;
        out_im[0] = 0.0;
        out_re[N_HALF] = z0_re - z0_im;
        out_im[N_HALF] = 0.0;

        // Bin 256 (self-paired).
        out_re[N_HALF / 2] = self.buf_re[N_HALF / 2];
        out_im[N_HALF / 2] = -self.buf_im[N_HALF / 2];

        // Paired bins k and 512 - k for k = 1..256.
        for k in 1..(N_HALF / 2) {
            let m = N_HALF - k;
            let zk_re = self.buf_re[k];
            let zk_im = self.buf_im[k];
            let zm_re = self.buf_re[m];
            let zm_im = self.buf_im[m];

            let e_re = 0.5 * (zk_re + zm_re);
            let e_im = 0.5 * (zk_im - zm_im);
            let o_re = 0.5 * (zk_im + zm_im);
            let o_im = 0.5 * (zm_re - zk_re);

            let wr = self.unpack_re[k];
            let wi = self.unpack_im[k];
            let t_re = wr * o_re - wi * o_im;
            let t_im = wr * o_im + wi * o_re;

            out_re[k] = e_re + t_re;
            out_im[k] = e_im + t_im;
            out_re[m] = e_re - t_re;
            out_im[m] = t_im - e_im;
        }
    }

    /// Zero-allocation windowed 1024-point real FFT using the internal Hann window & scratch buffer.
    pub fn windowed_rfft_1024(
        &mut self,
        input: &[f32; N_FFT],
        out_re: &mut [f32; N_BINS],
        out_im: &mut [f32; N_BINS],
    ) {
        for i in 0..N_FFT {
            self.time_scratch[i] = input[i] * self.hann[i];
        }
        // Pack directly from self.time_scratch to avoid borrow conflict with `rfft_1024`.
        for i in 0..N_HALF {
            let src = self.bitrev[i] as usize;
            self.buf_re[i] = self.time_scratch[src * 2];
            self.buf_im[i] = self.time_scratch[src * 2 + 1];
        }

        self.fft512_forward_inplace();

        let z0_re = self.buf_re[0];
        let z0_im = self.buf_im[0];
        out_re[0] = z0_re + z0_im;
        out_im[0] = 0.0;
        out_re[N_HALF] = z0_re - z0_im;
        out_im[N_HALF] = 0.0;

        out_re[N_HALF / 2] = self.buf_re[N_HALF / 2];
        out_im[N_HALF / 2] = -self.buf_im[N_HALF / 2];

        for k in 1..(N_HALF / 2) {
            let m = N_HALF - k;
            let zk_re = self.buf_re[k];
            let zk_im = self.buf_im[k];
            let zm_re = self.buf_re[m];
            let zm_im = self.buf_im[m];

            let e_re = 0.5 * (zk_re + zm_re);
            let e_im = 0.5 * (zk_im - zm_im);
            let o_re = 0.5 * (zk_im + zm_im);
            let o_im = 0.5 * (zm_re - zk_re);

            let wr = self.unpack_re[k];
            let wi = self.unpack_im[k];
            let t_re = wr * o_re - wi * o_im;
            let t_im = wr * o_im + wi * o_re;

            out_re[k] = e_re + t_re;
            out_im[k] = e_im + t_im;
            out_re[m] = e_re - t_re;
            out_im[m] = t_im - e_im;
        }
    }

    /// Zero-allocation 1024-point inverse real FFT (`(in_re[0..513], in_im[0..513]) -> out[0..1024]`).
    ///
    /// Matches NumPy / MLX `irfft(X, n=1024)` normalization (`1 / 1024` scaling) identically.
    pub fn irfft_1024(
        &mut self,
        in_re: &[f32; N_BINS],
        in_im: &[f32; N_BINS],
        out: &mut [f32; N_FFT],
    ) {
        // Pack Hermitian spectrum into 512 complex bins `Z`, conjugated so forward FFT computes
        // `IFFT(Z) = conj(FFT(conj(Z))) / 512`.
        // Note: store `conj(Z)` directly into `time_scratch[0..512]` (re) & `[512..1024]` (im),
        // then bit-reverse into `(buf_re, buf_im)`.
        let z0_re = 0.5 * (in_re[0] + in_re[N_HALF]);
        let z0_im = 0.5 * (in_re[0] - in_re[N_HALF]);
        self.time_scratch[0] = z0_re;
        self.time_scratch[N_HALF] = -z0_im;

        self.time_scratch[N_HALF / 2] = in_re[N_HALF / 2];
        self.time_scratch[N_HALF + N_HALF / 2] = in_im[N_HALF / 2]; // conj(re, -im) = (re, +im)

        for k in 1..(N_HALF / 2) {
            let m = N_HALF - k;
            let xk_re = in_re[k];
            let xk_im = in_im[k];
            let xm_re = in_re[m];
            let xm_im = in_im[m];

            let e_re = 0.5 * (xk_re + xm_re);
            let e_im = 0.5 * (xk_im - xm_im);
            let d_re = 0.5 * (xk_re - xm_re);
            let d_im = 0.5 * (xk_im + xm_im);

            // Inverse twiddle W_k^* = (unpack_re[k], -unpack_im[k]).
            let wr = self.unpack_re[k];
            let wi = self.unpack_im[k];
            let o_re = wr * d_re + wi * d_im;
            let o_im = wr * d_im - wi * d_re;

            // Z[k] = E + i*O = (e_re - o_im, e_im + o_re) -> conj(Z[k]) = (e_re - o_im, -(e_im + o_re))
            self.time_scratch[k] = e_re - o_im;
            self.time_scratch[N_HALF + k] = -(e_im + o_re);

            // Z[m] = conj(E - i*O) = (e_re + o_im, o_re - e_im) -> conj(Z[m]) = (e_re + o_im, e_im - o_re)
            self.time_scratch[m] = e_re + o_im;
            self.time_scratch[N_HALF + m] = e_im - o_re;
        }

        // Bit-reverse load into (buf_re, buf_im).
        for i in 0..N_HALF {
            let src = self.bitrev[i] as usize;
            self.buf_re[i] = self.time_scratch[src];
            self.buf_im[i] = self.time_scratch[N_HALF + src];
        }

        self.fft512_forward_inplace();

        // Final conjugate + 1/512 scale and unpack real pairs.
        const INV_HALF: f32 = 1.0 / (N_HALF as f32);
        for k in 0..N_HALF {
            out[k * 2] = self.buf_re[k] * INV_HALF;
            out[k * 2 + 1] = -self.buf_im[k] * INV_HALF;
        }
    }
}

/// Zero-allocation streaming exact COLA Overlap-Add accumulator (`n_fft = 1024`, `hop = 240`).
#[derive(Clone)]
pub struct ColaOla1024 {
    acc: [f32; N_FFT],
}

impl Default for ColaOla1024 {
    fn default() -> Self {
        Self::new()
    }
}

impl ColaOla1024 {
    pub fn new() -> Self {
        Self { acc: [0.0; N_FFT] }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.acc.fill(0.0);
    }

    /// Window `frame` with `win`, overlap-add into the accumulator, emit the next `240` normalized
    /// output samples into `out_240`, and shift the remaining tail (`784` samples) left.
    #[inline]
    pub fn push_frame(
        &mut self,
        frame: &[f32; N_FFT],
        win: &[f32; N_FFT],
        inv_denom: &[f32; HOP],
        out_240: &mut [f32; HOP],
    ) {
        for i in 0..N_FFT {
            self.acc[i] += frame[i] * win[i];
        }
        for i in 0..HOP {
            let s = self.acc[i] * inv_denom[i];
            out_240[i] = if s.is_finite() && s.abs() >= 1e-30 { s } else { 0.0 };
        }
        self.acc.copy_within(HOP..N_FFT, 0);
        self.acc[N_FFT - HOP..N_FFT].fill(0.0);
    }

    /// Flush one hop (`240` samples) of zero-input tail out of the accumulator.
    #[inline]
    pub fn flush_zeros(&mut self, inv_denom: &[f32; HOP], out_240: &mut [f32; HOP]) {
        for i in 0..HOP {
            let s = self.acc[i] * inv_denom[i];
            out_240[i] = if s.is_finite() && s.abs() >= 1e-30 { s } else { 0.0 };
        }
        self.acc.copy_within(HOP..N_FFT, 0);
        self.acc[N_FFT - HOP..N_FFT].fill(0.0);
    }
}

/// Offline centered exact COLA iSTFT matching MLX `STFTProcessor.istft` (used for parity tooling
/// and offline tests; allocates output `Vec<f32>`).
pub fn istft_offline_centered(
    fft: &mut Fft1024,
    re_frames: &[[f32; N_BINS]],
    im_frames: &[[f32; N_BINS]],
) -> Vec<f32> {
    let t = re_frames.len().min(im_frames.len());
    if t < 2 {
        return Vec::new();
    }
    let out_len = (t - 1) * HOP + N_FFT;
    let mut acc = vec![0.0f64; out_len];
    let mut denom = vec![0.0f64; out_len];
    let mut frame = [0.0f32; N_FFT];
    let win = *fft.hann_window();

    for m in 0..t {
        fft.irfft_1024(&re_frames[m], &im_frames[m], &mut frame);
        let start = m * HOP;
        for i in 0..N_FFT {
            let w = win[i] as f64;
            acc[start + i] += (frame[i] as f64) * w;
            denom[start + i] += w * w;
        }
    }

    let pad = N_FFT / 2;
    let valid_len = (t - 1) * HOP;
    let mut out = Vec::with_capacity(valid_len);
    for i in 0..valid_len {
        let d = denom[pad + i].max(1e-6);
        out.push((acc[pad + i] / d) as f32);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft1024_and_cola_ola_exact_reconstruction() {
        let mut fft = Fft1024::new();

        // 1. Verify rfft_1024 against direct DFT on a rich multi-tone + transient signal.
        let mut x = [0.0f32; N_FFT];
        for (n, slot) in x.iter_mut().enumerate() {
            let t = n as f64 / 48_000.0;
            *slot = (0.5 * libm::sin(TAU * 440.0 * t)
                + 0.3 * libm::cos(TAU * 1763.5 * t)
                + 0.2 * libm::sin(TAU * 9123.0 * t)
                + if n == 37 { 0.8 } else { 0.0 }) as f32;
        }
        let mut re = [0.0f32; N_BINS];
        let mut im = [0.0f32; N_BINS];
        fft.rfft_1024(&x, &mut re, &mut im);

        // Spot-check selected bins against exact f64 DFT.
        for &bin in &[0usize, 1, 7, 64, 199, 256, 389, 511, 512] {
            let mut dft_re = 0.0f64;
            let mut dft_im = 0.0f64;
            for (n, &xn) in x.iter().enumerate() {
                let ang = -TAU * (bin as f64) * (n as f64) / (N_FFT as f64);
                dft_re += (xn as f64) * libm::cos(ang);
                dft_im += (xn as f64) * libm::sin(ang);
            }
            let err_re = (re[bin] as f64 - dft_re).abs();
            let err_im = (im[bin] as f64 - dft_im).abs();
            assert!(
                err_re < 2e-3 && err_im < 2e-3,
                "bin {bin} DFT mismatch: got ({}, {}), expected ({dft_re}, {dft_im})",
                re[bin],
                im[bin]
            );
        }

        // 2. Verify irfft_1024(rfft_1024(x)) == x to <= 1e-5 max abs error.
        let mut x_rec = [0.0f32; N_FFT];
        fft.irfft_1024(&re, &im, &mut x_rec);
        let max_roundtrip_err = x
            .iter()
            .zip(x_rec.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            max_roundtrip_err <= 1e-5,
            "irfft(rfft(x)) max abs error too large: {max_roundtrip_err}"
        );

        // 3. Verify exact streaming COLA OLA reconstruction (hop=240, n_fft=1024, Hann window)
        //    to <= 1e-5 max abs error!
        let n_hops = 20usize;
        let sig_len = n_hops * HOP + N_FFT;
        let mut sig = vec![0.0f32; sig_len];
        for (n, s) in sig.iter_mut().enumerate() {
            let t = n as f64 / 48_000.0;
            *s = (0.45 * libm::sin(TAU * 311.13 * t)
                + 0.35 * libm::cos(TAU * 1480.0 * t + 0.4)
                + 0.15 * libm::sin(TAU * 6200.0 * t)) as f32;
        }

        let mut ola = ColaOla1024::new();
        let win = *fft.hann_window();
        let inv_denom = *fft.ola_inv_denom_240();
        let mut reconstructed = Vec::with_capacity(n_hops * HOP);
        let mut frame_in = [0.0f32; N_FFT];
        let mut frame_out = [0.0f32; N_FFT];
        let mut hop_out = [0.0f32; HOP];

        for m in 0..n_hops {
            let start = m * HOP;
            frame_in.copy_from_slice(&sig[start..start + N_FFT]);
            fft.windowed_rfft_1024(&frame_in, &mut re, &mut im);
            fft.irfft_1024(&re, &im, &mut frame_out);
            ola.push_frame(&frame_out, &win, &inv_denom, &mut hop_out);
            reconstructed.extend_from_slice(&hop_out);
        }

        // Steady-state region begins once all overlapping windows cover the sample (i >= N_FFT - HOP).
        let steady_start = N_FFT - HOP;
        let max_cola_err = sig[steady_start..reconstructed.len()]
            .iter()
            .zip(reconstructed[steady_start..].iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            max_cola_err <= 1e-5,
            "streaming COLA OLA max abs error too large: {max_cola_err}"
        );

        // 4. Verify offline centered STFT -> istft_offline_centered roundtrip <= 1e-5.
        let valid_len = 16 * HOP;
        let pad = N_FFT / 2;
        let mut padded = vec![0.0f32; valid_len + 2 * pad];
        padded[pad..pad + valid_len].copy_from_slice(&sig[..valid_len]);
        let n_frames = valid_len / HOP + 1;
        let mut re_all = Vec::with_capacity(n_frames);
        let mut im_all = Vec::with_capacity(n_frames);
        for m in 0..n_frames {
            frame_in.copy_from_slice(&padded[m * HOP..m * HOP + N_FFT]);
            fft.windowed_rfft_1024(&frame_in, &mut re, &mut im);
            re_all.push(re);
            im_all.push(im);
        }
        let centered_rec = istft_offline_centered(&mut fft, &re_all, &im_all);
        let max_centered_err = sig[..valid_len]
            .iter()
            .zip(centered_rec.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            max_centered_err <= 1e-5,
            "offline centered COLA iSTFT error too large: {max_centered_err}"
        );
    }
}
