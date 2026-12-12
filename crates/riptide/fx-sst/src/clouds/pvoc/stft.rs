// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/pvoc/stft.h/.cc` (Copyright 2014 Emilie Gillet, MIT licence; see
//! NOTICE.md), with the portable `ShyFFT` path (`USE_ARM_FFT` undefined, as in Surge).
use super::frame_transformation::FrameTransformation;
use crate::clouds::mem::{Mem, Ptr};
use crate::clouds::parameters::{FloatFrame, Parameters};
use crate::clouds::resources::LUT_SINE_WINDOW_4096;
use crate::clouds::shy_fft::{ShyFft, FFT_SIZE};
use crate::clouds::stmlib::{clip16, Random};

/// Scratch copies of the two FFT regions: the transform runs on plain slices and the results
/// (including the scratch use of the input buffer) are written back to the arena.
pub struct FftScratch {
    pub a: alloc::vec::Vec<f32>,
    pub b: alloc::vec::Vec<f32>,
}

impl FftScratch {
    pub fn new() -> Self {
        FftScratch {
            a: alloc::vec![0.0; FFT_SIZE],
            b: alloc::vec![0.0; FFT_SIZE],
        }
    }
}

#[derive(Default)]
pub struct Stft {
    fft_size: usize,
    hop_size: usize,
    buffer_size: usize,
    fft_in: Ptr,
    fft_out: Ptr,
    ifft_out: Ptr,
    ifft_in: Ptr,
    window_stride: usize,
    analysis: Ptr,
    synthesis: Ptr,
    buffer_ptr: usize,
    process_ptr: usize,
    block_size: usize,
    ready: usize,
    done: usize,
    /// `parameters_ != NULL`: set once `Process` has run (it always points at the processor's
    /// own parameters, which `buffer` receives).
    has_parameters: bool,
}

impl Stft {
    #[allow(clippy::too_many_arguments)]
    pub fn init(
        &mut self,
        mem: &mut Mem,
        fft: &mut ShyFft,
        fft_size: usize,
        hop_size: usize,
        fft_buffer: Ptr,
        ifft_buffer: Ptr,
        analysis_synthesis_buffer: Ptr,
    ) {
        self.fft_size = fft_size;
        self.hop_size = hop_size;
        self.buffer_size = fft_size + hop_size;
        fft.init();
        self.analysis = analysis_synthesis_buffer;
        self.synthesis = analysis_synthesis_buffer.add(self.buffer_size * 2);
        self.fft_in = fft_buffer;
        self.ifft_in = fft_buffer;
        self.fft_out = ifft_buffer;
        self.ifft_out = ifft_buffer;
        self.window_stride = LUT_SINE_WINDOW_4096.len() / fft_size;
        self.has_parameters = false;
        self.reset(mem);
    }

    pub fn reset(&mut self, mem: &mut Mem) {
        self.buffer_ptr = 0;
        self.process_ptr = (2 * self.hop_size) % self.buffer_size;
        self.block_size = 0;
        mem.fill_bytes(self.analysis, self.buffer_size * 2, 0);
        mem.fill_bytes(self.synthesis, self.buffer_size * 2, 0);
        self.ready = 0;
        self.done = 0;
    }

    /// `Process(parameters, &input[0].l + ch, &output[0].l + ch, size, 2)`.
    pub fn process(
        &mut self,
        mem: &mut Mem,
        input: &[FloatFrame],
        output: &mut [FloatFrame],
        ch: usize,
    ) {
        self.has_parameters = true;
        let mut size = input.len();
        let mut k = 0;
        while size != 0 {
            let processed = size.min(self.hop_size - self.block_size);
            for i in 0..processed {
                let sample = (input[k][ch] * 32768.0) as i32;
                mem.set_i16(
                    self.analysis,
                    (self.buffer_ptr + i) as isize,
                    clip16(sample) as i16,
                );
                output[k][ch] =
                    mem.i16(self.synthesis, (self.buffer_ptr + i) as isize) as f32 / 16384.0;
                k += 1;
            }
            self.block_size += processed;
            size -= processed;
            self.buffer_ptr += processed;
            if self.buffer_ptr >= self.buffer_size {
                self.buffer_ptr -= self.buffer_size;
            }
            if self.block_size >= self.hop_size {
                self.block_size -= self.hop_size;
                self.ready += 1;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn buffer(
        &mut self,
        mem: &mut Mem,
        fft: &mut ShyFft,
        scratch: &mut FftScratch,
        modifier: &mut FrameTransformation,
        rng: &mut Random,
        parameters: &Parameters,
    ) {
        if self.ready == self.done {
            return;
        }
        let n = self.fft_size;
        // Copy block to FFT buffer and apply window.
        let mut source_ptr = self.process_ptr;
        let mut w = 0;
        for i in 0..n {
            let v = LUT_SINE_WINDOW_4096[w] * mem.i16(self.analysis, source_ptr as isize) as f32;
            mem.set_f32(self.fft_in, i as isize, v);
            source_ptr += 1;
            if source_ptr >= self.buffer_size {
                source_ptr -= self.buffer_size;
            }
            w += self.window_stride;
        }

        // Compute FFT. fft_in is lost.
        mem.read_f32s(self.fft_in, &mut scratch.a[..n]);
        mem.read_f32s(self.fft_out, &mut scratch.b[..n]);
        fft.direct(&mut scratch.a, &mut scratch.b);
        mem.write_f32s(self.fft_in, &scratch.a[..n]);
        mem.write_f32s(self.fft_out, &scratch.b[..n]);

        // Process in the frequency domain.
        if self.has_parameters {
            modifier.process(mem, rng, parameters, self.fft_out, self.ifft_in);
        } else {
            for i in 0..n as isize {
                let v = mem.f32(self.fft_out, i);
                mem.set_f32(self.ifft_in, i, v);
            }
        }

        // Compute IFFT. ifft_in is lost.
        mem.read_f32s(self.ifft_in, &mut scratch.a[..n]);
        mem.read_f32s(self.ifft_out, &mut scratch.b[..n]);
        fft.inverse(&mut scratch.a, &mut scratch.b);
        mem.write_f32s(self.ifft_in, &scratch.a[..n]);
        mem.write_f32s(self.ifft_out, &scratch.b[..n]);

        let mut destination_ptr = self.process_ptr;
        let inverse_window_size =
            1.0 / ((self.fft_size * self.fft_size / self.hop_size) >> 1) as f32;
        let mut w = 0;
        for i in 0..n {
            let s = scratch.b[i] * LUT_SINE_WINDOW_4096[w] * inverse_window_size;
            let mut x = s as i32;
            if i < self.fft_size - self.hop_size {
                // Overlap-add.
                x += mem.i16(self.synthesis, destination_ptr as isize) as i32;
            }
            mem.set_i16(self.synthesis, destination_ptr as isize, clip16(x) as i16);
            destination_ptr += 1;
            if destination_ptr >= self.buffer_size {
                destination_ptr -= self.buffer_size;
            }
            w += self.window_stride;
        }

        self.done += 1;
        self.process_ptr += self.hop_size;
        if self.process_ptr >= self.buffer_size {
            self.process_ptr -= self.buffer_size;
        }
    }
}
