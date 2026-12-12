// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Clouds `dsp/pvoc/phase_vocoder.h/.cc` (Copyright 2014 Emilie Gillet, MIT licence;
//! see NOTICE.md).
use super::frame_transformation::{
    FrameTransformation, HIGH_FREQUENCY_TRUNCATION, MAX_NUM_TEXTURES,
};
use super::stft::{FftScratch, Stft};
use crate::clouds::mem::{Mem, Ptr};
use crate::clouds::parameters::{FloatFrame, Parameters};
use crate::clouds::shy_fft::ShyFft;
use crate::clouds::stmlib::{BufferAllocator, Random};

pub struct PhaseVocoder {
    fft: ShyFft,
    scratch: FftScratch,
    stft: [Stft; 2],
    frame_transformation: [FrameTransformation; 2],
    num_channels: i32,
}

impl PhaseVocoder {
    pub fn new() -> Self {
        PhaseVocoder {
            fft: ShyFft::default(),
            scratch: FftScratch::new(),
            stft: [Stft::default(), Stft::default()],
            frame_transformation: [
                FrameTransformation::default(),
                FrameTransformation::default(),
            ],
            num_channels: 0,
        }
    }

    /// `Init(buffer, buffer_size, lut_sine_window_4096, 4096, num_channels, resolution, sr)`.
    pub fn init(
        &mut self,
        mem: &mut Mem,
        buffer: [Ptr; 2],
        buffer_size: [usize; 2],
        largest_fft_size: usize,
        num_channels: i32,
    ) {
        self.num_channels = num_channels;
        let fft_size = largest_fft_size;
        let hop_ratio = 4;

        let mut allocator = [
            BufferAllocator::new(buffer[0], buffer_size[0]),
            BufferAllocator::new(buffer[1], buffer_size[1]),
        ];
        let nc = num_channels as usize;
        let fft_buffer = allocator[0].allocate(4, fft_size);
        let ifft_buffer = allocator[nc - 1].allocate(4, fft_size);

        let mut num_textures = MAX_NUM_TEXTURES;
        let texture_size = (fft_size >> 1) - HIGH_FREQUENCY_TRUNCATION as usize;
        for i in 0..nc {
            let ana_syn_buffer = allocator[i].allocate(2, (fft_size + (fft_size >> 1)) * 2);
            num_textures = num_textures.min(allocator[i].free() / (4 * texture_size));
            self.stft[i].init(
                mem,
                &mut self.fft,
                fft_size,
                fft_size / hop_ratio,
                fft_buffer,
                ifft_buffer,
                ana_syn_buffer,
            );
        }
        for i in 0..nc {
            let texture_buffer = allocator[i].allocate(4, num_textures * texture_size);
            self.frame_transformation[i].init(
                mem,
                texture_buffer,
                fft_size as i32,
                num_textures as i32,
            );
        }
    }

    pub fn process(&mut self, mem: &mut Mem, input: &[FloatFrame], output: &mut [FloatFrame]) {
        for i in 0..self.num_channels as usize {
            self.stft[i].process(mem, input, output, i);
        }
    }

    pub fn buffer(&mut self, mem: &mut Mem, rng: &mut Random, parameters: &Parameters) {
        for i in 0..self.num_channels as usize {
            self.stft[i].buffer(
                mem,
                &mut self.fft,
                &mut self.scratch,
                &mut self.frame_transformation[i],
                rng,
                parameters,
            );
        }
    }
}
