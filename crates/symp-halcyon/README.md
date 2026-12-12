# SYMP Halcyon

Six-voice, two-DCO polysynth for Moan, in pure Rust (GPL-3.0-only).

- 2 DCOs (16'/8'/4'/2', noise/square/pulse/saw, coarse + fine tune, LFO and envelope pitch mod)
- Cross mod: off, sync 1 (DCO2 slaved to DCO1), sync 2 (DCO1 slaved to DCO2), X-mod (DCO1 FM into DCO2)
- Mixer with envelope-modulated DCO2 level, 4-step high-pass, 24 dB/oct resonant ZDF ladder
- Two RC envelopes with key follow, normal or inverted routing per destination, 4-step velocity dynamics
- Delayed LFO (random / square / triangle), two-mode stereo BBD chorus
- Poly, unison (detuned stack) and solo (last-note, legato) assign, portamento, sustain pedal, aftertouch vibrato
- 16 original factory tones; imports 59-byte tone SysEx dumps (single tones or whole banks) as a user bank

Clean-room: designed from the publicly documented behaviour of mid-80s two-DCO polysynths and their
published MIDI tone layout. No code, data or artwork from any other synth or plugin is included.

Test with your own banks: `HALCYON_SYX_DIR=<folder> cargo test -p symp-halcyon --release external -- --nocapture`
Studio UI: open `studio/index.html` (see studio/README.md).
Demo render (writes a WAV, plays nothing): `cargo run -p symp-halcyon --release --example render_demo -- out.wav [bank.syx]`
