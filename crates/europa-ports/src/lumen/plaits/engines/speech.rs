// SPDX-License-Identifier: MIT
//! Plaits `SpeechEngine`: naive/SAM formant vowels, LPC phonemes and word banks.

use crate::lumen::plaits::engines::drums::trigger_bits;
use crate::lumen::plaits::speech::{LpcSpeechSynthController, LpcWordBank, NaiveSpeechSynth, SamSpeechSynth, LPC_NUM_WORD_BANKS};
use crate::lumen::plaits::{note_to_frequency, Engine, EngineParameters, TriggerState, MAX_BLOCK_SIZE};
use crate::lumen::stmlib::HysteresisQuantizer;

#[derive(Default)]
pub struct SpeechEngine {
    word_bank_quantizer: HysteresisQuantizer,
    naive: NaiveSpeechSynth,
    sam: SamSpeechSynth,
    lpc: LpcSpeechSynthController,
    word_bank: LpcWordBank,
    temp0: [f32; MAX_BLOCK_SIZE],
    temp1: [f32; MAX_BLOCK_SIZE],
    prosody_amount: f32,
    speed: f32,
}

impl Engine for SpeechEngine {
    fn init(&mut self) {
        self.sam.init();
        self.naive.init();
        self.word_bank.reset();
        self.lpc.init();
        self.word_bank_quantizer.init();
        self.prosody_amount = 0.0;
        self.speed = 1.0;
    }
    fn reset(&mut self) {
        self.word_bank.reset();
    }
    fn set_prosody_amount(&mut self, v: f32) {
        self.prosody_amount = v;
    }
    fn set_speed(&mut self, v: f32) {
        self.speed = v;
    }
    fn render(&mut self, p: &EngineParameters, out: &mut [f32], aux: &mut [f32], already_enveloped: &mut bool) {
        let size = out.len();
        let f0 = note_to_frequency(p.note);
        let group = p.harmonics * 6.0;
        let (unpatched, rising) = trigger_bits(p.trigger);
        let exactly_rising = p.trigger == TriggerState::RisingEdge;
        if group <= 2.0 {
            *already_enveloped = false;
            let mut blend = group;
            let t0 = &mut self.temp0[..size];
            let t1 = &mut self.temp1[..size];
            if group <= 1.0 {
                self.naive.render(exactly_rising, f0, p.morph, p.timbre, &mut [], aux, out);
            } else {
                self.lpc.render(&mut self.word_bank, unpatched, rising, -1, f0, 0.0, 0.0, p.morph, p.timbre, 1.0, aux, out);
                blend = 2.0 - blend;
            }
            self.sam.render(exactly_rising, f0, p.morph, p.timbre, t0, t1);
            blend *= blend * (3.0 - 2.0 * blend);
            blend *= blend * (3.0 - 2.0 * blend);
            for i in 0..size {
                aux[i] += (t0[i] - aux[i]) * blend;
                out[i] += (t1[i] - out[i]) * blend;
            }
        } else {
            let word_bank = self.word_bank_quantizer.process(0, (group - 2.0) * 0.275, LPC_NUM_WORD_BANKS + 1, 0.25) - 1;
            let replay_prosody = word_bank >= 0 && !unpatched;
            *already_enveloped = replay_prosody;
            self.lpc.render(
                &mut self.word_bank,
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
