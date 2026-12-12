// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/speech/lpc_speech_synth_controller.{h,cc}` and
//! `lpc_speech_synth_phonemes.cc` (Copyright 2016 Emilie Gillet, MIT licence).
//! Feeds frames to the LPC10 speech synth: word-bank bitstream decoding, phoneme scanning and
//! re-clocking from the 8 kHz synth rate.
use super::lpc_speech_synth::{Frame, LpcSpeechSynth, K_LPC_SPEECH_SYNTH_DEFAULT_F0};
use crate::plaits::stmlib::*;
use crate::plaits::K_SAMPLE_RATE;

pub struct BitStream<'a> {
    data: &'a [u8],
    p: usize,
    available: i32,
    bits: u16,
}

impl<'a> BitStream<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        BitStream {
            data,
            p: 0,
            available: 0,
            bits: 0,
        }
    }

    pub fn flush(&mut self) {
        while self.available != 0 {
            self.get_bits(1);
        }
    }

    pub fn get_bits(&mut self, num_bits: i32) -> u8 {
        let mut shift = num_bits;
        if num_bits > self.available {
            self.bits <<= self.available;
            shift -= self.available;
            // The C++ never reads past a word's end marker; return 0 past the bank instead.
            let byte = self.data.get(self.p).copied().unwrap_or(0);
            self.p += 1;
            self.bits |= byte.reverse_bits() as u16;
            self.available += 8;
        }
        self.bits <<= shift;
        let result = (self.bits >> 8) as u8;
        self.bits &= 0xff;
        self.available -= num_bits;
        result
    }

    pub fn ptr(&self) -> usize {
        self.p
    }
}

pub const K_LPC_SPEECH_SYNTH_MAX_WORDS: usize = 32;
pub const K_LPC_SPEECH_SYNTH_MAX_FRAMES: usize = 1024;
pub const K_LPC_SPEECH_SYNTH_NUM_VOWELS: i32 = 5;
pub const K_LPC_SPEECH_SYNTH_NUM_CONSONANTS: i32 = 10;
pub const K_LPC_SPEECH_SYNTH_NUM_PHONEMES: usize =
    (K_LPC_SPEECH_SYNTH_NUM_VOWELS + K_LPC_SPEECH_SYNTH_NUM_CONSONANTS) as usize;
pub const K_LPC_SPEECH_SYNTH_FPS: f32 = 40.0;

static ENERGY_LUT: [u8; 16] = [
    0x00, 0x02, 0x03, 0x04, 0x05, 0x07, 0x0a, 0x0f, 0x14, 0x20, 0x29, 0x39, 0x51, 0x72, 0xa1, 0xff,
];
static PERIOD_LUT: [u8; 64] = [
    0, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38,
    39, 40, 41, 42, 43, 45, 47, 49, 51, 53, 54, 57, 59, 61, 63, 66, 69, 71, 73, 77, 79, 81, 85, 87,
    92, 95, 99, 102, 106, 110, 115, 119, 123, 128, 133, 138, 143, 149, 154, 160,
];
static K0_LUT: [i16; 32] = [
    -32064, -31872, -31808, -31680, -31552, -31424, -31232, -30848, -30592, -30336, -30016, -29696,
    -29376, -28928, -28480, -27968, -26368, -24256, -21632, -18368, -14528, -10048, -5184, 0, 5184,
    10048, 14528, 18368, 21632, 24256, 26368, 27968,
];
static K1_LUT: [i16; 32] = [
    -20992, -19328, -17536, -15552, -13440, -11200, -8768, -6272, -3712, -1088, 1536, 4160, 6720,
    9216, 11584, 13824, 15936, 17856, 19648, 21248, 22656, 24000, 25152, 26176, 27072, 27840,
    28544, 29120, 29632, 30080, 30464, 32384,
];
static K2_LUT: [i8; 16] = [
    -110, -97, -83, -70, -56, -43, -29, -16, -2, 11, 25, 38, 52, 65, 79, 92,
];
static K3_LUT: [i8; 16] = [
    -82, -68, -54, -40, -26, -12, 1, 15, 29, 43, 57, 71, 85, 99, 113, 126,
];
static K4_LUT: [i8; 16] = [
    -82, -70, -59, -47, -35, -24, -12, -1, 11, 23, 34, 46, 57, 69, 81, 92,
];
static K5_LUT: [i8; 16] = [
    -64, -53, -42, -31, -20, -9, 3, 14, 25, 36, 47, 58, 69, 80, 91, 102,
];
static K6_LUT: [i8; 16] = [
    -77, -65, -53, -41, -29, -17, -5, 7, 19, 31, 43, 55, 67, 79, 90, 102,
];
static K7_LUT: [i8; 8] = [-64, -40, -16, 7, 31, 55, 79, 102];
static K8_LUT: [i8; 8] = [-64, -44, -24, -4, 16, 37, 57, 77];
static K9_LUT: [i8; 8] = [-51, -33, -15, 4, 22, 32, 59, 77];

/// `LPCSpeechSynthController::phonemes_`: 5 vowels and 10 consonants.
static PHONEMES: [Frame; K_LPC_SPEECH_SYNTH_NUM_PHONEMES] = [
    Frame::new(192, 80, (-18368, 11584, 52, 29, 23, 14, -17, 79, 37, 4)),
    Frame::new(192, 80, (-14528, 1536, 38, 29, 11, 14, -41, 79, 57, 4)),
    Frame::new(192, 80, (14528, 9216, 25, -54, -70, 36, 19, 79, 57, 22)),
    Frame::new(192, 80, (-14528, -13440, 38, 57, 57, 14, -53, 7, 37, 77)),
    Frame::new(192, 80, (-26368, 4160, 11, 15, -1, 36, -41, 31, 77, 22)),
    Frame::new(15, 0, (5184, 9216, -29, -12, 0, 0, 0, 0, 0, 0)),
    Frame::new(10, 0, (27968, 17856, 25, 43, -24, -20, -53, 55, -4, -51)),
    Frame::new(
        128,
        160,
        (14528, -3712, -43, -26, -24, -20, -53, 55, -4, -51),
    ),
    Frame::new(128, 160, (10048, 11584, -16, 15, 0, 0, 0, 0, 0, 0)),
    Frame::new(
        224,
        100,
        (18368, -13440, -97, -26, -12, -53, -41, 7, 57, 32),
    ),
    Frame::new(192, 80, (-10048, 9216, -70, 15, 34, -20, -17, 31, -24, 22)),
    Frame::new(96, 160, (-18368, 17856, -29, -12, -35, 3, -5, 7, 37, 22)),
    Frame::new(64, 80, (-21632, -6272, -83, 29, 57, 3, -5, 7, 16, 32)),
    Frame::new(192, 80, (0, -1088, 11, -26, -24, -9, -5, 55, 37, 22)),
    Frame::new(64, 80, (21632, -17536, -97, 85, 57, -20, -17, 31, -4, 59)),
];

/// `LPCSpeechSynthWordBank`. The decoded frames live in the voice's shared RAM.
#[derive(Clone, Copy)]
pub struct LpcSpeechSynthWordBank {
    word_banks: Option<&'static [&'static [u8]]>,
    num_banks: i32,
    loaded_bank: i32,
    num_frames: i32,
    num_words: i32,
    /// One extra slot: C++ writes `word_boundaries_[num_words_]` after the last word.
    word_boundaries: [i32; K_LPC_SPEECH_SYNTH_MAX_WORDS + 1],
    frames_offset: usize,
}

impl Default for LpcSpeechSynthWordBank {
    fn default() -> Self {
        LpcSpeechSynthWordBank {
            word_banks: None,
            num_banks: 0,
            loaded_bank: -1,
            num_frames: 0,
            num_words: 0,
            word_boundaries: [0; K_LPC_SPEECH_SYNTH_MAX_WORDS + 1],
            frames_offset: 0,
        }
    }
}

impl LpcSpeechSynthWordBank {
    pub fn init(&mut self, word_banks: &'static [&'static [u8]], allocator: &mut BufferAllocator) {
        self.word_banks = Some(word_banks);
        self.num_banks = word_banks.len() as i32;
        self.frames_offset = allocator
            .allocate(core::mem::size_of::<Frame>(), K_LPC_SPEECH_SYNTH_MAX_FRAMES)
            .expect("plaits shared buffer exhausted");
        self.reset();
    }

    pub fn reset(&mut self) {
        self.loaded_bank = -1;
        self.num_frames = 0;
        self.num_words = 0;
        self.word_boundaries = [0; K_LPC_SPEECH_SYNTH_MAX_WORDS + 1];
    }

    #[inline]
    pub fn num_frames(&self) -> i32 {
        self.num_frames
    }

    #[inline]
    pub fn num_words(&self) -> i32 {
        self.num_words
    }

    /// # Safety
    /// No other live slice may overlap the frame table.
    pub unsafe fn frames<'a>(&self, ram: RamPtr) -> &'a mut [Frame] {
        ram.typed::<Frame>(self.frames_offset, K_LPC_SPEECH_SYNTH_MAX_FRAMES)
    }

    pub fn get_word_boundaries(&self, address: f32) -> (i32, i32) {
        if self.num_words == 0 {
            (-1, -1)
        } else {
            let mut word = (address * self.num_words as f32) as i32;
            if word >= self.num_words {
                word = self.num_words - 1;
            }
            (
                self.word_boundaries[word as usize],
                self.word_boundaries[word as usize + 1] - 1,
            )
        }
    }

    fn load_next_word(&mut self, data: &[u8], frames: &mut [Frame]) -> usize {
        let mut bitstream = BitStream::new(data);
        let mut frame = Frame::default();

        loop {
            let energy = bitstream.get_bits(4);
            if energy == 0 {
                frame.energy = 0;
            } else if energy == 0xf {
                bitstream.flush();
                break;
            } else {
                frame.energy = ENERGY_LUT[energy as usize];
                let repeat = bitstream.get_bits(1) != 0;
                frame.period = PERIOD_LUT[bitstream.get_bits(6) as usize];
                if !repeat {
                    frame.k0 = K0_LUT[bitstream.get_bits(5) as usize];
                    frame.k1 = K1_LUT[bitstream.get_bits(5) as usize];
                    frame.k2 = K2_LUT[bitstream.get_bits(4) as usize];
                    frame.k3 = K3_LUT[bitstream.get_bits(4) as usize];
                    if frame.period != 0 {
                        frame.k4 = K4_LUT[bitstream.get_bits(4) as usize];
                        frame.k5 = K5_LUT[bitstream.get_bits(4) as usize];
                        frame.k6 = K6_LUT[bitstream.get_bits(4) as usize];
                        frame.k7 = K7_LUT[bitstream.get_bits(3) as usize];
                        frame.k8 = K8_LUT[bitstream.get_bits(3) as usize];
                        frame.k9 = K9_LUT[bitstream.get_bits(3) as usize];
                    }
                }
            }
            if (self.num_frames as usize) < K_LPC_SPEECH_SYNTH_MAX_FRAMES {
                frames[self.num_frames as usize] = frame;
            }
            self.num_frames += 1;
        }
        bitstream.ptr()
    }

    /// Returns true when a new bank got loaded.
    pub fn load(&mut self, bank: i32, ram: RamPtr) -> bool {
        if bank == self.loaded_bank || bank >= self.num_banks {
            return false;
        }
        let banks = match self.word_banks {
            Some(b) => b,
            None => return false,
        };

        self.num_frames = 0;
        self.num_words = 0;

        // SAFETY: the frame table is the only live view of its region.
        let frames = unsafe { self.frames(ram) };
        let bank_data: &[u8] = banks[bank as usize];
        let mut pos = 0usize;
        let mut size = bank_data.len();
        while size != 0 {
            self.word_boundaries[self.num_words as usize] = self.num_frames;
            let consumed = self.load_next_word(&bank_data[pos..], frames);
            pos += consumed;
            size -= consumed.min(size);
            self.num_words += 1;
        }
        self.word_boundaries[self.num_words as usize] = self.num_frames;
        self.loaded_bank = bank;
        true
    }
}

#[derive(Clone, Copy, Default)]
pub struct LpcSpeechSynthController {
    clock_phase: f32,
    sample: [f32; 2],
    next_sample: [f32; 2],
    gain: f32,
    synth: LpcSpeechSynth,
    playback_frame: i32,
    last_playback_frame: i32,
    remaining_frame_samples: usize,
}

impl LpcSpeechSynthController {
    pub fn init(&mut self) {
        self.clock_phase = 0.0;
        self.playback_frame = -1;
        self.last_playback_frame = -1;
        self.remaining_frame_samples = 0;
        self.sample = [0.0; 2];
        self.next_sample = [0.0; 2];
        self.gain = 0.0;
        self.synth.init();
    }

    pub fn render(
        &mut self,
        word_bank: &mut LpcSpeechSynthWordBank,
        ram: RamPtr,
        free_running: bool,
        trigger: bool,
        bank: i32,
        frequency: f32,
        prosody_amount: f32,
        speed: f32,
        address: f32,
        formant_shift: f32,
        gain: f32,
        excitation: &mut [f32],
        output: &mut [f32],
    ) {
        let size = output.len();
        let rate_ratio = semitones_to_ratio((formant_shift - 0.5) * 36.0);
        let rate = rate_ratio / 6.0;

        // All utterances have been normalized for an average f0 of 100 Hz.
        let pitch_shift = frequency / (rate_ratio * K_LPC_SPEECH_SYNTH_DEFAULT_F0 / K_SAMPLE_RATE);
        let time_stretch = semitones_to_ratio(
            -speed * 24.0
                + if formant_shift < 0.4 {
                    (formant_shift - 0.4) * -45.0
                } else if formant_shift > 0.6 {
                    (formant_shift - 0.6) * -45.0
                } else {
                    0.0
                },
        );

        if bank != -1 {
            let reset_everything = word_bank.load(bank, ram);
            if reset_everything {
                self.playback_frame = -1;
                self.last_playback_frame = -1;
            }
        }

        let num_frames = if bank == -1 {
            K_LPC_SPEECH_SYNTH_NUM_VOWELS
        } else {
            word_bank.num_frames()
        };

        // SAFETY: the frame table is the only live view of its region (outputs are elsewhere).
        let frames: &[Frame] = if bank == -1 {
            &PHONEMES
        } else {
            let all = unsafe { word_bank.frames(ram) };
            &all[..(num_frames.max(1) as usize).min(K_LPC_SPEECH_SYNTH_MAX_FRAMES)]
        };

        if trigger {
            if bank == -1 {
                // Pick a pseudo-random consonant, and play it for the duration of a frame.
                let r = ((address + 3.0 * formant_shift + 7.0 * frequency) * 8.0) as i32;
                self.playback_frame = r % K_LPC_SPEECH_SYNTH_NUM_CONSONANTS;
                self.playback_frame += K_LPC_SPEECH_SYNTH_NUM_VOWELS;
                self.last_playback_frame = self.playback_frame + 1;
            } else {
                let (s, e) = word_bank.get_word_boundaries(address);
                self.playback_frame = s;
                self.last_playback_frame = e;
            }
            self.remaining_frame_samples = 0;
        }

        if self.playback_frame == -1 && self.remaining_frame_samples == 0 {
            self.synth
                .play_frame(frames, address * (num_frames as f32 - 1.0001), true);
        } else {
            if self.remaining_frame_samples == 0 {
                // C++ reads `frames + playback_frame` directly (the decoded table or the
                // phoneme list); index the full table here.
                if bank == -1 {
                    self.synth
                        .play_frame(&PHONEMES, self.playback_frame as f32, false);
                } else {
                    // SAFETY: as above.
                    let all = unsafe { word_bank.frames(ram) };
                    self.synth
                        .play_frame(all, self.playback_frame as f32, false);
                }
                self.remaining_frame_samples =
                    (K_SAMPLE_RATE / K_LPC_SPEECH_SYNTH_FPS * time_stretch) as usize;
                self.playback_frame += 1;
                if self.playback_frame >= self.last_playback_frame {
                    let back_to_scan_mode = bank == -1 || free_running;
                    self.playback_frame = if back_to_scan_mode {
                        -1
                    } else {
                        self.last_playback_frame
                    };
                }
            }
            self.remaining_frame_samples -= size.min(self.remaining_frame_samples);
        }

        let mut gain_modulation = ParameterInterpolator::new(self.gain, gain, size);

        for (ex, out) in excitation.iter_mut().zip(output.iter_mut()) {
            let mut this_sample = self.next_sample;
            self.next_sample = [0.0; 2];

            self.clock_phase += rate;
            if self.clock_phase >= 1.0 {
                self.clock_phase -= 1.0;
                let reset_time = self.clock_phase / rate;
                let mut new_sample = [[0.0f32]; 2];
                let [ns0, ns1] = &mut new_sample;
                self.synth.render(prosody_amount, pitch_shift, ns0, ns1);
                let new_sample = [new_sample[0][0], new_sample[1][0]];

                let discontinuity = [
                    new_sample[0] - self.sample[0],
                    new_sample[1] - self.sample[1],
                ];
                this_sample[0] += discontinuity[0] * this_blep_sample(reset_time);
                self.next_sample[0] += discontinuity[0] * next_blep_sample(reset_time);
                this_sample[1] += discontinuity[1] * this_blep_sample(reset_time);
                self.next_sample[1] += discontinuity[1] * next_blep_sample(reset_time);
                self.sample = new_sample;
            }
            self.next_sample[0] += self.sample[0];
            self.next_sample[1] += self.sample[1];
            let gain = gain_modulation.next();
            *ex = this_sample[0] * gain;
            *out = this_sample[1] * gain;
        }
        self.gain = gain_modulation.value;
    }
}
