// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/physical_modelling/string.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Comb filter / KS string. "Lite" version of the implementation used in Rings.
use super::delay_line::DelayLine;
use crate::plaits::resources::LUT_SVF_SHIFT;
use crate::plaits::stmlib::*;
use crate::plaits::K_SAMPLE_RATE;

pub const K_DELAY_LINE_SIZE: usize = 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StringNonLinearity {
    CurvedBridge,
    Dispersion,
}

/// Byte offsets of the string's two delay lines in the shared RAM.
#[derive(Clone, Copy, Default)]
pub struct StringRam {
    pub string: usize,
    pub stretch: usize,
}

#[derive(Clone, Copy, Default)]
pub struct String {
    pub ram: StringRam,
    string: DelayLine<K_DELAY_LINE_SIZE>,
    stretch: DelayLine<{ K_DELAY_LINE_SIZE / 4 }>,
    iir_damping_filter: Svf,
    dc_blocker: DcBlocker,
    delay: f32,
    dispersion_noise: f32,
    curved_bridge: f32,
    // Very crappy linear interpolation upsampler used for low pitches that
    // do not fit the delay line. Rarely used.
    src_phase: f32,
    out_sample: [f32; 2],
}

impl String {
    pub fn init(&mut self, allocator: &mut BufferAllocator, ram: RamPtr) {
        self.ram.string = allocator.allocate_f32(K_DELAY_LINE_SIZE);
        self.ram.stretch = allocator.allocate_f32(K_DELAY_LINE_SIZE / 4);
        self.delay = 100.0;
        self.reset(ram);
    }

    pub fn reset(&mut self, ram: RamPtr) {
        // SAFETY: the two lines are disjoint allocations of this string.
        let (string_line, stretch_line) = unsafe { self.lines(ram) };
        self.string.reset(string_line);
        self.stretch.reset(stretch_line);
        self.iir_damping_filter.init();
        self.dc_blocker.init(1.0 - 20.0 / K_SAMPLE_RATE);
        self.dispersion_noise = 0.0;
        self.curved_bridge = 0.0;
        self.out_sample = [0.0; 2];
        self.src_phase = 0.0;
    }

    /// # Safety
    /// No other live slice may overlap this string's lines.
    unsafe fn lines<'a>(&self, ram: RamPtr) -> (&'a mut [f32], &'a mut [f32]) {
        (
            ram.f32s(self.ram.string, K_DELAY_LINE_SIZE),
            ram.f32s(self.ram.stretch, K_DELAY_LINE_SIZE / 4),
        )
    }

    pub fn process(
        &mut self,
        f0: f32,
        non_linearity_amount: f32,
        brightness: f32,
        damping: f32,
        input: &[f32],
        out: &mut [f32],
        ram: RamPtr,
    ) {
        if non_linearity_amount <= 0.0 {
            self.process_internal(
                StringNonLinearity::CurvedBridge,
                f0,
                -non_linearity_amount,
                brightness,
                damping,
                input,
                out,
                ram,
            );
        } else {
            self.process_internal(
                StringNonLinearity::Dispersion,
                f0,
                non_linearity_amount,
                brightness,
                damping,
                input,
                out,
                ram,
            );
        }
    }

    #[inline(always)]
    fn process_internal(
        &mut self,
        non_linearity: StringNonLinearity,
        f0: f32,
        non_linearity_amount: f32,
        brightness: f32,
        damping: f32,
        input: &[f32],
        out: &mut [f32],
        ram: RamPtr,
    ) {
        // SAFETY: `input`/`out` are other regions (temp buffer / engine outputs).
        let (string_line, stretch_line) = unsafe { self.lines(ram) };
        let size = out.len();
        let mut brightness = brightness;

        let delay = constrain(1.0 / f0, 4.0, K_DELAY_LINE_SIZE as f32 - 4.0);

        // If there is not enough delay time in the delay line, we play at the
        // lowest possible note and we upsample on the fly with a shitty linear
        // interpolator. We don't care because it's a corner case (f0 < 11.7Hz)
        let mut src_ratio = delay * f0;
        if src_ratio >= 0.9999 {
            // When we are above 11.7 Hz, we make sure that the linear interpolator
            // does not get in the way.
            self.src_phase = 1.0;
            src_ratio = 1.0;
        }

        let mut damping_cutoff = (12.0 + damping * damping * 60.0 + brightness * 24.0).min(84.0);
        let mut damping_f = (f0 * semitones_to_ratio(damping_cutoff)).min(0.499);

        // Crossfade to infinite decay.
        if damping >= 0.95 {
            let to_infinite = 20.0 * (damping - 0.95);
            brightness += to_infinite * (1.0 - brightness);
            damping_f += to_infinite * (0.4999 - damping_f);
            damping_cutoff += to_infinite * (128.0 - damping_cutoff);
        }

        self.iir_damping_filter
            .set_f_q(FrequencyApproximation::Fast, damping_f, 0.5);

        let damping_compensation = interpolate(&LUT_SVF_SHIFT, damping_cutoff, 1.0);

        // Linearly interpolate delay time.
        let mut delay_modulation =
            ParameterInterpolator::new(self.delay, delay * damping_compensation, size);

        let stretch_point = non_linearity_amount * (2.0 - non_linearity_amount) * 0.225;
        let stretch_correction = constrain((160.0 / K_SAMPLE_RATE) * delay, 1.0, 2.1);

        let noise_amount_sqrt = if non_linearity_amount > 0.75 {
            4.0 * (non_linearity_amount - 0.75)
        } else {
            0.0
        };
        let noise_amount = noise_amount_sqrt * noise_amount_sqrt * 0.1;
        let noise_filter = 0.06 + 0.94 * brightness * brightness;

        let bridge_curving_sqrt = non_linearity_amount;
        let bridge_curving = bridge_curving_sqrt * bridge_curving_sqrt * 0.01;

        let ap_gain = -0.618 * non_linearity_amount / (0.15 + non_linearity_amount.abs());

        for (o, &x) in out.iter_mut().zip(input.iter()) {
            self.src_phase += src_ratio;
            if self.src_phase > 1.0 {
                self.src_phase -= 1.0;

                let mut delay = delay_modulation.next();
                let mut s;

                if non_linearity == StringNonLinearity::Dispersion {
                    let noise = random::get_float() - 0.5;
                    one_pole(&mut self.dispersion_noise, noise, noise_filter);
                    delay *= 1.0 + self.dispersion_noise * noise_amount;
                } else {
                    delay *= 1.0 - self.curved_bridge * bridge_curving;
                }

                if non_linearity == StringNonLinearity::Dispersion {
                    let ap_delay = delay * stretch_point;
                    let main_delay =
                        delay - ap_delay * (0.408 - stretch_point * 0.308) * stretch_correction;
                    if ap_delay >= 4.0 && main_delay >= 4.0 {
                        s = self.string.read(string_line, main_delay);
                        s = self
                            .stretch
                            .allpass(stretch_line, s, ap_delay as usize, ap_gain);
                    } else {
                        s = self.string.read_hermite(string_line, delay);
                    }
                } else {
                    s = self.string.read_hermite(string_line, delay);
                }

                if non_linearity == StringNonLinearity::CurvedBridge {
                    let value = s.abs() - 0.025;
                    let sign = if s > 0.0 { 1.0 } else { -1.5 };
                    self.curved_bridge = (value.abs() + value) * sign;
                }

                s += x;
                s = constrain(s, -20.0, 20.0);

                let mut one = [s];
                self.dc_blocker.process(&mut one);
                s = self.iir_damping_filter.process(FilterMode::LowPass, one[0]);

                self.string.write(string_line, s);

                self.out_sample[1] = self.out_sample[0];
                self.out_sample[0] = s;
            }
            *o += crossfade(self.out_sample[1], self.out_sample[0], self.src_phase);
        }
        self.delay = delay_modulation.value;
    }
}
