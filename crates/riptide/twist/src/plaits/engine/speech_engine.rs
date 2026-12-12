// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `plaits/dsp/engine/speech_engine.{h,cc}` (Copyright 2016 Emilie Gillet, MIT
//! licence). Various flavours of speech synthesis: naive formant synth, SAM-style synth,
//! LPC10 vowels and LPC10 word banks.
use super::{temp, Engine};
use crate::plaits::speech::lpc_speech_synth_controller::{
    LpcSpeechSynthController, LpcSpeechSynthWordBank,
};
use crate::plaits::speech::lpc_speech_synth_words::{LPC_SPEECH_SYNTH_NUM_WORD_BANKS, WORD_BANKS};
use crate::plaits::speech::naive_speech_synth::NaiveSpeechSynth;
use crate::plaits::speech::sam_speech_synth::SamSpeechSynth;
use crate::plaits::stmlib::*;
use crate::plaits::{
    note_to_frequency, EngineParameters, K_MAX_BLOCK_SIZE, TRIGGER_RISING_EDGE, TRIGGER_UNPATCHED,
};

#[derive(Clone, Copy, Default)]
pub struct SpeechEngine {
    word_bank_quantizer: HysteresisQuantizer,
    naive_speech_synth: NaiveSpeechSynth,
    sam_speech_synth: SamSpeechSynth,
    lpc_speech_synth_controller: LpcSpeechSynthController,
    lpc_speech_synth_word_bank: LpcSpeechSynthWordBank,
    temp_buffer: [usize; 2],
    prosody_amount: f32,
    speed: f32,
}

impl SpeechEngine {
    #[inline]
    pub fn set_prosody_amount(&mut self, prosody_amount: f32) {
        self.prosody_amount = prosody_amount;
    }
    #[inline]
    pub fn set_speed(&mut self, speed: f32) {
        self.speed = speed;
    }
}

impl Engine for SpeechEngine {
    fn init(&mut self, allocator: &mut BufferAllocator, _ram: RamPtr) {
        self.sam_speech_synth.init();
        self.naive_speech_synth.init();
        self.lpc_speech_synth_word_bank.init(&WORD_BANKS, allocator);
        self.lpc_speech_synth_controller.init();
        self.word_bank_quantizer.init();
        self.temp_buffer[0] = allocator.allocate_f32(K_MAX_BLOCK_SIZE);
        self.temp_buffer[1] = allocator.allocate_f32(K_MAX_BLOCK_SIZE);
        self.prosody_amount = 0.0;
        self.speed = 1.0;
    }

    fn reset(&mut self, _ram: RamPtr) {
        self.lpc_speech_synth_word_bank.reset();
    }

    fn render(
        &mut self,
        p: &EngineParameters,
        out: &mut [f32],
        aux: &mut [f32],
        already_enveloped: &mut bool,
        ram: RamPtr,
    ) {
        let size = out.len();
        let f0 = note_to_frequency(p.note);
        let group = p.harmonics * 6.0;
        let unpatched = p.trigger & TRIGGER_UNPATCHED != 0;
        let rising = p.trigger & TRIGGER_RISING_EDGE != 0;

        // Interpolates between the 3 models: naive, SAM, LPC.
        if group <= 2.0 {
            *already_enveloped = false;

            // SAFETY: two disjoint engine-owned scratch regions (after the frame table).
            let t0 = &mut unsafe { temp(ram, self.temp_buffer[0]) }[..size];
            let t1 = &mut unsafe { temp(ram, self.temp_buffer[1]) }[..size];

            let mut blend = group;
            if group <= 1.0 {
                self.naive_speech_synth.render(
                    p.trigger == TRIGGER_RISING_EDGE,
                    f0,
                    p.morph,
                    p.timbre,
                    t0,
                    aux,
                    out,
                );
            } else {
                self.lpc_speech_synth_controller.render(
                    &mut self.lpc_speech_synth_word_bank,
                    ram,
                    unpatched,
                    rising,
                    -1,
                    f0,
                    0.0,
                    0.0,
                    p.morph,
                    p.timbre,
                    1.0,
                    aux,
                    out,
                );
                blend = 2.0 - blend;
            }

            self.sam_speech_synth.render(
                p.trigger == TRIGGER_RISING_EDGE,
                f0,
                p.morph,
                p.timbre,
                t0,
                t1,
            );

            blend *= blend * (3.0 - 2.0 * blend);
            blend *= blend * (3.0 - 2.0 * blend);
            for i in 0..size {
                aux[i] += (t0[i] - aux[i]) * blend;
                out[i] += (t1[i] - out[i]) * blend;
            }
        } else {
            // Change phonemes/words for LPC.
            let word_bank = self.word_bank_quantizer.process(
                (group - 2.0) * 0.275,
                LPC_SPEECH_SYNTH_NUM_WORD_BANKS as i32 + 1,
            ) - 1;

            let replay_prosody = word_bank >= 0 && !unpatched;

            *already_enveloped = replay_prosody;

            self.lpc_speech_synth_controller.render(
                &mut self.lpc_speech_synth_word_bank,
                ram,
                unpatched,
                rising,
                word_bank,
                f0,
                self.prosody_amount,
                self.speed,
                p.morph,
                p.timbre,
                if replay_prosody { p.accent } else { 1.0 },
                aux,
                out,
            );
        }
    }
}
