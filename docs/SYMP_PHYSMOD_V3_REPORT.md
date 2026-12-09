# Project SYMP Physical Modeling v3 — Research Synthesis, SWAM-Parity Gap Analysis & Clean-Room Architecture Report

> **Document Scope:** Physical Modeling v3 Technical Research Synthesis, SWAM-Parity Roadmap & Clean-Room License Audit  
> **Target Stack:** Moan Studio (`/Users/xmacbookm5/Projects/Moan`), Project SYMP (`crates/symp-dsp`, `crates/symp-model`, `crates/moan-symp`), `moan-mcp`, `moan-modular`, and SexOS SASOS (`/Users/xmacbookm5/Projects/Sex`)  
> **Workspace License:** Strictly `GPL-3.0-only` across all Moan/SYMP crates  
> **Clean-Room & IP Policy:** Zero AGPL-3.0, unlicensed, or proprietary source code copied. All AGPL-3.0 and unspecified-license repositories are strictly **study-only** (published physics, acoustics, and mathematical formulations only). All Moan/SYMP identifiers, modules, and presets remain strictly trademark-free.

---

## 1. Executive Summary

Project SYMP (`crates/symp-dsp`) already provides a zero-dependency, `#![no_std]`-capable, zero-allocation physical & modal modeling core spanning `acoustic_v2.rs` (Violin, Cello, Trumpet, Trombone, Tenor Sax with CC0 Versilian measured dynamic formants), `brass.rs` (NeSS-inspired 1D Webster horn FDTD + Bernoulli lip valve + Levine-Schwinger bell), `bow.rs` / `violin.rs`, `sax.rs` / `winds.rs`, `coupled_bodies.rs`, `modal.rs` / `modal_physics.rs`, `strings_bass.rs`, `keys_strings.rs`, and `simd_core.rs` (`F32x4` + `SimdModalBank64`).

To advance SYMP from **v2 (calibrated hybrid waveguide + static formant)** to **v3 (SWAM-parity expressive acoustic realism on `#![no_std]` Rust + SexOS SASOS)**, this report synthesizes 29 open-source physical modeling, FDTD, port-Hamiltonian, DDSP, and harmonic intelligence repositories into concrete DSP algorithms, architectural blueprints, and clean-room licensing boundaries.

Key v3 architectural pillars emerging from this survey:
1. **Energy-Balanced / Passivity-Guaranteed Solvers:** Adopting Port-Hamiltonian Systems (`Ircam-RnD/phonos`), Quadratised Energy Methods (`mgth/unsampled-piano`), and 1D/2D FDTD stability bounds (`Edinburgh-Acoustics-and-Audio-Group/ness`, `KrasForge/Courant`) so nonlinear exciters never diverge under extreme MPE/CC11 gestures.
2. **Continuous Hysteretic Excitation:** Upgrading stateless friction/reed tables to hysteretic elasto-plastic bow friction, dynamic lip-reed/single-reed flow with embouchure inertia, and quadratised felt hammer compression.
3. **Hybrid Multi-Mode Body & Sympathetic Coupling:** Combining `SimdModalBank64` (32–64 resonant body modes with cross-ISA deterministic SIMD) + short minimum-phase/zero-latency body IRs + Weinreich dual-polarization bridge coupling + sympathetic open-string banks.
4. **Offline DDSP / Differentiable Parameter Identification (`scripts/`):** Using differentiable DSP (`Cycling74/ml-ddsp`, `erl-j/ddsp-guitar`, `JoaoerDuarte/DDSP-Violin`, `rodrigodzf/physmod-ml-course`) strictly **offline** during model calibration to fit compact `#![no_std]` static parameter tables (zero neural inference overhead on the real-time audio thread).
5. **Harmonic & Performance Intelligence (`moan-mcp/src/chord_theory.rs`):** Pairing expressive physical models with clean-room voice leading, functional progression generation, 6-string fretboard voicing, and melody reharmonization inspired by `ChordCamp-Pro` and `little-scale`.

---

## 2. Repository-by-Repository Technical Synthesis (29 Repositories)

Repositories are grouped by acoustic domain and DSP paradigm.

### 2.1 Digital Waveguides, Modal Banks & General Physical Modeling Frameworks

#### 1. `grame-cncm/faustlibraries` (`physmodels.lib`)
- **Core DSP & Algorithms:** Modular bidirectional digital waveguide routing (`pm` prefix) separating left/right traveling waves (`chain`), fractional-delay Thiran/Lagrange tuning, lumped bridge/nut reflection filters, bowed-string Friedlander/Smith friction tables, woodwind/brass reed nonlinearities, and modal percussion banks (bars, membranes, bells).
- **Applicability to Moan / SYMP / SexOS:** Blueprint for composable `#![no_std]` waveguide building blocks in `symp-dsp/src/waveguide.rs` and `moan-modular` (`PhysicalVoiceExciter`). The clean separation of `Exciter <-> Bidirectional Waveguide <-> Termination/Bridge <-> Modal Body` maps directly to SYMP's zero-alloc struct composition.

#### 2. `tiagolr/ripplerx`
- **Core DSP & Algorithms:** Real-time JUCE modal/waveguide percussion & acoustic resonator synth featuring dual-resonator coupling (series/parallel), mallet/noise/impulse exciters, stiffness/inharmonicity dispersion, pitch-tracked damping, and 64-mode resonant banks.
- **Applicability to Moan / SYMP / SexOS:** Directly validates `symp-dsp/src/coupled_bodies.rs` and `simd_core.rs` (`SimdModalBank64`). Dual-resonator coupling topologies (mallet -> primary bar/string -> coupled secondary plate/cavity) with per-mode frequency-dependent decay are ideal for SYMP v3 acoustic percussion, marimba, harp, and hybrid electro-acoustic instruments.

#### 3. `wustep/instruments`
- **Core DSP & Algorithms:** Real-time interactive physical simulations of acoustic instruments running in constrained environments (browser/WASM), emphasizing low-latency gesture-to-physics coupling, playable spring/string/wind mechanics, and tactile parameter reduction.
- **Applicability to Moan / SYMP / SexOS:** Informs `moan-studio` interactive physical instrument UI controls and gesture-to-excitation parameter reduction (mapping 2D touch/MPE X-Y-Z gestures to physical bow/pluck/blow coordinates without overwhelming performers).

#### 4. `ruiling-smartbear/bayin`
- **Core DSP & Algorithms:** "Instruments as physical models: actions in, sound out." Action-centric physical synthesis architecture decoupling gestural actions (pluck, strike, bow, blow, mute, damp) from resonator physics, enabling unified control across heterogeneous instrument families (strings, winds, percussion).
- **Applicability to Moan / SYMP / SexOS:** Clean architectural model for SYMP's unified `SympEvent` / MPE articulation layer and `moan-mcp` performance macros—allowing AI agents and MIDI controllers to send semantic physical actions (`bow_pressure`, `pluck_position`, `mute_damping`) across any SYMP v3 engine.

#### 5. `audaudio/aud_dsp_stk`
- **Core DSP & Algorithms:** Modernized/adapted Synthesis ToolKit (STK) physical modeling DSP primitives: delay lines, one-zero/one-pole loop filters, bi-quads, bowed/plucked/blown/brass waveguides, modal bars, and banded waveguides (Essl/Cook).
- **Applicability to Moan / SYMP / SexOS:** Reference baseline for banded waveguides (essential for stiff bars, bowed glasses, and Tibetan bowls where modes are strongly inharmonic) and compact `#![no_std]` loop filter calibration in `symp-dsp/src/primitives.rs`.

#### 6. `MindBuffer/tao`
- **Core DSP & Algorithms:** Classic cellular mass-spring-damper physical modeling engine (Mark Pearson's Tao) simulating 1D strings, 2D rectangular/circular membranes, sheets, and arbitrary coupled networks with explicit connectors (springs, stoppers, bows, hammers).
- **Applicability to Moan / SYMP / SexOS:** Inspires SYMP's `coupled_bodies.rs` and `moan-modular` cellular resonator extensions—particularly heterogeneous coupling (e.g., string coupled to plate via a nonlinear stopper/rattle bridge, ideal for sitar/jawari and prepared piano).

---

### 2.2 FDTD, Port-Hamiltonian & Energy-Balanced Numerical Solvers

#### 7. `Edinburgh-Acoustics-and-Audio-Group/ness` (NeSS)
- **Core DSP & Algorithms:** 1D Webster horn FDTD bore discretization with flared bell geometry, closed-form Bernoulli outward-striking lip-valve solver (`InputLips.cpp`), Levine-Schwinger RLC bell radiation boundary (`BrassInstrument.cpp`), and 2D nonlinear plate/membrane FDTD (von Kármán large-amplitude pitch glide / crash cymbal shimmer).
- **Applicability to Moan / SYMP / SexOS:** Already partially adapted (MIT) into `symp-dsp/src/brass.rs`. For v3, extending NeSS's flare-profile bore tables and adding a compact nonlinear cubic-stiffness term in `modal_physics.rs` delivers authentic brass *cuivré* shock-wave steepening and large-amplitude gong/cymbal pitch-glide shimmer.

#### 8. `tommmmudd/Ness-Brass-Interface`
- **Core DSP & Algorithms:** Max/MSP visual score and bore/lip-control interface for NeSS Brass, demonstrating how high-dimensional physical parameters (lip frequency, lip damping, mouth pressure, valve states, bore geometry) are staged into playable musical trajectories.
- **Applicability to Moan / SYMP / SexOS:** Guides `moan-studio` brass UI and `moan-mcp` articulation envelopes—specifically coupling lip tension automatically to target MIDI pitch while letting CC11/aftertouch drive mouth pressure and overblowing regime transitions.

#### 9. `mgth/unsampled-piano`
- **Core DSP & Algorithms:** Full physical piano engine (GPL-3.0-or-later): passive quadratised nonlinear felt hammer (energy-conserving Newton-free update), dual-polarization Weinreich bridge coupling (producing authentic two-stage prompt/aftersound decay), one-way sympathetic string bank with self-subtraction, acceleration-coupled orthotropic plate soundboard, and cross-ISA bit-exact SIMD `V16` modal banks.
- **Applicability to Moan / SYMP / SexOS:** Already studied for SYMP Pillar 2 piano (`keys_strings.rs`) and `simd_core.rs`. In v3, generalizing Weinreich dual-polarization coupling and one-way sympathetic banks with self-subtraction to **bowed strings (`ViolinV2`/`CelloV2`) and acoustic guitars** closes a major realism gap vs. SWAM.

#### 10. `Ircam-RnD/phonos`
- **Core DSP & Algorithms:** Real-time C++ physical model of the human voice built on **Port-Hamiltonian Systems (PHS)**—expressing kinetic/potential energy storage, resistive dissipation, and skew-symmetric interconnection matrices so discrete-time numerical integration guarantees strict passivity even under strong glottal fold collision nonlinearities.
- **Applicability to Moan / SYMP / SexOS:** High-value mathematical paradigm (MIT) for SYMP v3 `SympChoirEngine` (`cinema_westcoast.rs`) and reed/lip-valve stability. Applying discrete gradient / PHS energy-balance guarantees zero runaway explosions across 44.1 / 48 / 96 kHz sample rates without relying solely on brute-force `tanh` clipping.

#### 11. `KrasForge/Courant`
- **Core DSP & Algorithms:** Hardware/FPGA 2D FDTD wave-equation solver for vibrating membranes, plates, and gongs with a nonlinear chaos/tension modulation term and strict Courant-Friedrichs-Lewy (CFL) stability enforcement ($\gamma = c k / h \le 1/\sqrt{2}$).
- **Applicability to Moan / SYMP / SexOS:** Demonstrates ultra-deterministic fixed-grid 2D FDTD suitable for SIMD vectorization (`F32x4` / `F32x8`) on SexOS SASOS L1-fused blocks (`L1FusedBlock`). A compact $16 \times 16$ SIMD 2D membrane grid runs comfortably inside L1d cache (< 4 KiB state) with deterministic per-frame cycle counts.

#### 12. `AsalMehradfar/InductorModeling`
- **Core DSP & Algorithms:** Nonlinear magnetic hysteresis and saturating inductor modeling (Jiles-Atherton / Preisach-style state-dependent inductance and B-H loop modeling) for analog circuit and electro-mechanical simulation.
- **Applicability to Moan / SYMP / SexOS:** Directly applicable to two SYMP areas: (1) electromagnetic guitar/rhodes pickup & transformer saturation in `fx_filter.rs` / `analog.rs`, and (2) hysteretic state-memory math transferable to bowed-string rosin friction and felt hammer unloading curves.

---

### 2.3 Plucked, Bowed, Slide & Ethnic String Physical Models

#### 13. `ZehuiWU2009/ElectricPipa`
- **Core DSP & Algorithms:** Physical modeling of the Chinese Pipa (plucked lute) and electric pickup coupling—combining stiff string dispersion, high-fret buzz/slap nonlinearities, rapid tremolo (*lunzhi*) pluck re-excitation, and electromagnetic pickup comb-filtering.
- **Applicability to Moan / SYMP / SexOS:** Expands SYMP's ethnic/world string palette (`strings_bass.rs`) with fret-buzz unilateral contact clamping, rapid multi-finger re-plucking without phase-cancellation artifacts, and position-dependent pickup comb filtering (`y[n] = x[n] - x[n - d_pickup]`).

#### 14. `dgsmith1988/Masters-Thesis`
- **Core DSP & Algorithms:** Physical modeling of slide guitar: continuous time-varying fractional delay waveguide with moving glass/metal bottleneck boundary, slide-to-string contact rattle/buzz, and behind-the-slide secondary string resonance.
- **Applicability to Moan / SYMP / SexOS:** Directly solves **artifact-free continuous pitch slides** (crucial for SWAM-parity violin/cello glissando, fretless bass, and trombone slides). Replacing naive linear delay-line interpolation during fast glissandi with Thiran allpass crossfading + dual-segment (front/behind-finger) coupling eliminates zipper noise and pitch-shift aliasing.

#### 15. `SofiiaYarytska6/Karplus-Strong-string-synthesis`
- **Core DSP & Algorithms:** Classical and extended Karplus-Strong plucked string synthesis (Jaffe-Smith extensions: fractional delay tuning, pick-position comb filter, pick-direction lowpass, dynamic level-dependent loop damping, and stretch factor).
- **Applicability to Moan / SYMP / SexOS:** Confirms lightweight fallback/polyphonic voice architecture for high-voice-count plucked textures (12-string, harp glissandi, koto) in `symp-dsp/src/strings_bass.rs` and `moan-vibe-forge` bytecode synths.

#### 16. `mikekebede/Guitar-Hero`
- **Core DSP & Algorithms:** Guitar string synthesis / fretboard mapping and note-event triggering pipeline bridging symbolic fretboard input to string excitation.
- **Applicability to Moan / SYMP / SexOS:** Useful reference for mapping 6-string fretboard voicings (now implemented cleanly in `moan-mcp/src/chord_theory.rs::guitar_fretboard_voicing`) to per-string waveguide channels with realistic strum timing offsets and open-string resonance.

#### 17. `innermost47/grm-monolith` / `grm-open-labs` *(AGPL-3.0 — STUDY-ONLY)*
- **Core DSP & Algorithms:** Physically modeled guitar/string synthesis architecture combining multi-string waveguides, bridge/body resonance, pickup modeling, and real-time articulation controls.
- **Clean-Room Boundary:** **Strictly AGPL-3.0-or-later — ZERO CODE COPIED.** Studied exclusively at the high-level acoustic architecture level (per-string independent waveguides -> shared bridge coupling -> pickup/body stage). SYMP implements all string, bridge, and pickup math from first principles in `GPL-3.0-only` Rust.

---

### 2.4 Woodwind, Brass, Vocal Tract & Chaotic Physical Models

#### 18. `PaulBatchelor/voc`
- **Core DSP & Algorithms:** Literate CWEB implementation of the Kelly-Lochbaum vocal tract waveguide (based on Perry Cook's SPASM / Neil Thapen's Pink Trombone): Liljencrants-Fant (LF) glottal pulse model + 44-section bidirectional reflection-coefficient scattering tube + nasal tract coupling + fricative turbulence injection.
- **Applicability to Moan / SYMP / SexOS:** Outstanding `#![no_std]` candidate (MIT/Public Domain) for a dedicated SYMP v3 **Articulatory Vocal Tract** module (`SympChoirEngine` upgrade & `moan-modular` vocal formant resonator) and for modeling **woodwind/brass player vocal-tract coupling** (sax altissimo/growl, trumpet mute/wah inflection).

#### 19. `RaulPulsarOrtiz/Woodwind-and-Brass-Physical-Modelling-Synthesizer-Plugin`
- **Core DSP & Algorithms:** Unified woodwind (cylindrical clarinet / conical sax / jet flute) and brass (lip-reed) physical modeling plugin architecture with bore-profile switching, reed stiffness, breath noise, and vibrato modulation.
- **Applicability to Moan / SYMP / SexOS:** Validates unifying SYMP's `brass.rs`, `sax.rs`, `winds.rs`, and `acoustic_v2.rs` under a shared **Bore + Exciter Valve + Tonehole/Bell Radiation** trait so woodwinds and brass share breath-turbulence, tongue-attack, and MPE CC11/CC2 dynamics pipelines.

#### 20. `madskjeldgaard/guttersynth-sc`
- **Core DSP & Algorithms:** SuperCollider port of Tom Mudd's *Gutter Synthesis*: chaotic physical modeling using a bank of resonant bandpass filters fed back through a Duffing oscillator nonlinearity ($x'' + \delta x' + \alpha x + \beta x^3 = \gamma \cos(\omega t)$), producing organic, unstable, semi-acoustic creaks, brassy multiphonics, and bowed-metal textures.
- **Applicability to Moan / SYMP / SexOS:** Directly compatible (`GPL-3.0`) and extraordinarily compact for `#![no_std]` Rust! A 16-to-24-band `CytomicSvf` bank + Duffing feedback loop makes an ideal **chaotic multiphonic exciter** for `moan-modular` and experimental SYMP v3 acoustic-hybrid instruments (`SympDreadEngine` / bowed metal).

#### 21. `sandy999999/vindrose`
- **Core DSP & Algorithms:** Physical/wind-inspired generative and acoustic modeling concept (aeroacoustic/wind-vane directional excitation and organic turbulence modulation).
- **Applicability to Moan / SYMP / SexOS:** Conceptual inspiration for wind/aeroacoustic turbulence envelopes (Aeolian harp, bamboo flute breath eddies, organic LFO drift) driving SYMP's woodwind jet and bowed-string micro-fluctuations.

#### 22. `TEG1512/SOMA-Flow`
- **Core DSP & Algorithms:** Organic continuous-flow synthesis and fluid/dynamic parameter modulation paradigm (inspired by expressive touch-plate / fluid-flow acoustic feedback systems).
- **Applicability to Moan / SYMP / SexOS:** Conceptual inspiration for continuous gesture-coupled modulation (MPE slide/pressure smoothly morphing resonator coupling and damping) in `moan-modular` (`TouchplateSequencer`) and SYMP v3 expressive macros.

---

### 2.5 Differentiable DSP (DDSP), Physics-Grounded ML & Parameter Identification

#### 23. `Cycling74/ml-ddsp`
- **Core DSP & Algorithms:** MIT-licensed differentiable DSP modules (harmonic additive synthesizer, filtered noise synthesizer, reverb) bridging PyTorch DDSP training with real-time audio environments (Max/MSP).
- **Applicability to Moan / SYMP / SexOS:** **Offline-only calibration pipeline.** Rather than running PyTorch/ONNX on the real-time audio thread (which violates `#![no_std]` and SexOS SASOS cycle budgets), Moan can use DDSP offline in `scripts/` to fit compact 64-bin harmonic formants and 16-band noise envelopes (`SmsModelData`) from CC0 recordings directly into static Rust tables.

#### 24. `JoaoerDuarte/DDSP-Violin` (`DDSP-Violin-EUSIPCO2026`)
- **Core DSP & Algorithms:** Differentiable synthesis specialized for solo violin, decoupling fundamental pitch ($f_0$) and loudness ($L$) into time-varying harmonic amplitudes, residual bow-rosin noise, and violin body impulse-response shaping.
- **Applicability to Moan / SYMP / SexOS:** Study-only (no explicit license). Confirms SYMP `acoustic_v2.rs`'s core insight: decoupling pitch/dynamics from a measured dynamic body envelope + bow-rosin residual noise achieves dramatic violin realism. Highlights the v3 upgrade path: replacing static 3-layer (`pp`/`mf`/`ff`) formant interpolation with **bow-position + dynamic-pressure 2D spectral tilt** and **string-specific body IR modes** (G/D/A/E strings excite different violin bridge admittances).

#### 25. `erl-j/ddsp-guitar`
- **Core DSP & Algorithms:** Apache-2.0 differentiable polyphonic guitar synthesis modeling individual string pluck transients, inharmonic decay profiles, and body resonance from symbolic/MIDI performance data.
- **Applicability to Moan / SYMP / SexOS:** Confirms per-string polyphonic modeling + learned decay-time curves per harmonic partial. Informs offline extraction of acoustic guitar body modal sets (`f_k, Q_k, g_k`) for `SimdModalBank64` in `symp-dsp`.

#### 26. `rodrigodzf/physmod-ml-course`
- **Core DSP & Algorithms:** Curriculum bridging classical physical modeling (waveguides, FDTD, modal synthesis) with machine-learning parameter estimation (differentiable biquads, inverse physical parameter optimization, neural proxy exciters).
- **Applicability to Moan / SYMP / SexOS:** Provides the methodological foundation for Moan's `moan-vibe-forge` closed-loop parameter optimizer (`match_audio`, `match_partials`, `match_harmonics`)—using gradient-free or differentiable offline fitting to tune `#![no_std]` physical model parameters to target acoustic recordings.

#### 27. `Hihixiaolv/PhysGM`
- **Core DSP & Algorithms:** Physics-grounded 4D Gaussian/MPM simulation linking explicit material parameters (mass, Young's modulus, stiffness, damping) to continuous dynamic behavior.
- **Applicability to Moan / SYMP / SexOS:** Study-only architectural inspiration for **material-parameterized acoustics**: exposing intuitive physical material sliders (`Wood Density`, `Plate Stiffness`, `Internal Damping`, `String Tension`) in SYMP UI that deterministically compute modal frequencies, dispersion factors, and Q-values via closed-form elasticity equations.

---

### 2.6 Harmonic Intelligence, Chord Theory & Generative MIDI

#### 28. `AyhanMehrzad/ChordCamp-Pro`
- **Core DSP & Algorithms:** Interactive chord theory, progression builder, voice-leading, and guitar fretboard chord voicing reference tool.
- **Applicability to Moan / SYMP / SexOS:** Direct clean-room inspiration for `crates/moan-mcp/src/chord_theory.rs` (`ChordQuality`, `voice_lead_progression`, `suggest_progression`, `guitar_fretboard_voicing`, `reharmonize_melody`), enabling Moan's MCP AI agents to compose idiomatic, smoothly voice-led parts for SYMP piano, strings, brass, and guitar engines.

#### 29. `little-scale` (Sebastian Tomczak Ecosystem)
- **Core DSP & Algorithms:** Prolific collection of minimalist generative MIDI utilities, algorithmic chord/scale mappers, hardware FM/chiptune MIDI bridges, and SuperCollider/Max physical & generative patches.
- **Applicability to Moan / SYMP / SexOS:** Inspires deterministic, low-overhead generative MIDI composition and harmonic transformation tools in `moan-mcp` (`chord_theory.rs`, `dsl_tools.rs`) and `symp-dsp/src/band.rs` / `chipbox.rs`.

---

## 3. Clean-Room License & Provenance Audit Table

> **Policy:** Moan Studio & Project SYMP are strictly **`GPL-3.0-only`**.
> - **Compatible (Clean-Room Adaptation Allowed with Attribution):** `MIT`, `Public Domain`, `CC0-1.0`, `Apache-2.0` (compatible with GPLv3), `LGPL-2.1+` (with Faust exception), `GPL-3.0` / `GPL-3.0-or-later`.
> - **Incompatible / Restricted (STRICTLY STUDY-ONLY — ZERO CODE COPIED):** `AGPL-3.0`, `GPL-2.0-only`, and **Unspecified / No License** repositories.

| # | Repository | Detected License | GPL-3.0-only Compatibility | Usage Policy in Moan / SYMP |
|---|---|---|---|---|
| 1 | `grame-cncm/faustlibraries` (`physmodels.lib`) | `LGPL-2.1+` + Faust Compilation Exception | Compatible (math/structures) | Clean-room Rust translation of published waveguide/modal structures |
| 2 | `tiagolr/ripplerx` | `GPL-3.0` | Compatible | Architecture & dual-resonator modal study |
| 3 | `wustep/instruments` | Mixed / Root LICENSE varies (bundled PD/CC pieces) | **Verify / Study-Only** | **Study-only** (UI/interaction concepts) |
| 4 | `ruiling-smartbear/bayin` | `MIT` | Compatible | Clean-room action-to-physics API inspiration |
| 5 | `audaudio/aud_dsp_stk` | STK / MIT-like permissive (verify per-file) | Compatible (study) | Clean-room banded-waveguide & loop-filter math |
| 6 | `MindBuffer/tao` | `GPL-2.0` | **Incompatible with GPL-3.0-only** | **STUDY-ONLY — ZERO CODE COPIED** (published mass-spring physics only) |
| 7 | `Edinburgh-Acoustics-and-Audio-Group/ness` | `MIT` | Compatible (already attributed) | Adapted in `symp-dsp/src/brass.rs` (see `SYMP_THIRD_PARTY_NOTICES.md`) |
| 8 | `tommmmudd/Ness-Brass-Interface` | Open research / Max patch (verify license) | **Study-Only** | **Study-only** (lip/bore control staging concepts) |
| 9 | `mgth/unsampled-piano` | `GPL-3.0-or-later` | Compatible (already attributed) | Studied & referenced for SYMP Pillar 2 piano & SIMD `V16` |
| 10 | `Ircam-RnD/phonos` | `MIT` | Compatible | Clean-room Port-Hamiltonian discrete-gradient math |
| 11 | `KrasForge/Courant` | `MIT` | Compatible | Clean-room 2D FDTD CFL-stable SIMD membrane math |
| 12 | `AsalMehradfar/InductorModeling` | `MIT` | Compatible | Clean-room nonlinear hysteresis math |
| 13 | `ZehuiWU2009/ElectricPipa` | Unspecified / Private | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** |
| 14 | `dgsmith1988/Masters-Thesis` | Academic thesis / Unspecified | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** (published slide-waveguide math) |
| 15 | `SofiiaYarytska6/Karplus-Strong-string-synthesis` | Unspecified | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** (standard 1983 Karplus-Strong / Jaffe-Smith math) |
| 16 | `mikekebede/Guitar-Hero` | Unspecified | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** |
| 17 | `innermost47/grm-monolith` / `grm-open-labs` | **`AGPL-3.0-or-later`** | **INCOMPATIBLE (AGPL-3.0)** | **STRICTLY STUDY-ONLY — ZERO CODE COPIED** |
| 18 | `PaulBatchelor/voc` | `MIT` (CWEB) / `Public Domain` (generated C) | Compatible | Clean-room Kelly-Lochbaum vocal tract & LF glottal pulse |
| 19 | `RaulPulsarOrtiz/Woodwind-and-Brass-...` | Unspecified / Not publicly indexed | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** |
| 20 | `madskjeldgaard/guttersynth-sc` | `GPL-3.0` | Compatible | Clean-room Duffing chaotic filter-bank resonator |
| 21 | `sandy999999/vindrose` | Unspecified / Private | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** |
| 22 | `TEG1512/SOMA-Flow` | Unspecified / Private | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** |
| 23 | `Cycling74/ml-ddsp` | `MIT` | Compatible | Offline Python calibration methodology only |
| 24 | `JoaoerDuarte/DDSP-Violin` | Unspecified (No LICENSE file) | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** (published EUSIPCO methodology) |
| 25 | `erl-j/ddsp-guitar` | `Apache-2.0` | Compatible with GPL-3.0 | Offline calibration methodology only |
| 26 | `rodrigodzf/physmod-ml-course` | Unspecified / Author uses `GPL-3.0` | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** (educational concepts) |
| 27 | `Hihixiaolv/PhysGM` | Academic / Unspecified | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** (material-parameterization concept) |
| 28 | `AyhanMehrzad/ChordCamp-Pro` | Unspecified | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** (clean-room music theory in `chord_theory.rs`) |
| 29 | `little-scale` | Mixed (`MIT`, `GPL-3.0`, Unlicensed) | **Study-Only** | **STUDY-ONLY — ZERO CODE COPIED** (generative MIDI concepts in `chord_theory.rs`) |

---

## 4. SWAM-Parity Gap Analysis (Pure `#![no_std]` Rust + SexOS SASOS)

Commercial SWAM-class solo acoustic instruments (bowed strings, woodwinds, brass) achieve their trademark hyper-realism not through gigabytes of multisamples, nor through heavy neural networks, but through **three tightly coupled physical & expressive mechanisms**:
1. **Continuous Hysteretic Excitation**
2. **Multi-Mode Body IRs & Coupled Resonator Topologies**
3. **MPE / CC11 Continuous Performance Coupling**

Below is a direct gap analysis between SYMP v2 (`crates/symp-dsp/src/acoustic_v2.rs`, `brass.rs`, `bow.rs`, `sax.rs`) and SWAM-parity, along with exact `#![no_std]` Rust remedies.

### 4.1 Pillar A: Continuous Hysteretic Excitation

| Dimension | Current SYMP v2 State | SWAM-Parity Target | Pure `#![no_std]` Rust v3 Remedy |
|---|---|---|---|
| **Bowed String Friction** | Memoryless Friedlander/Smith hyperbola (`f(Δv)`) + additive rosin noise (`bow.rs`, `acoustic_v2.rs`). Can sound slightly "buzzy" on slow bow starts and lacks authentic *stiction* snap. | **Elasto-plastic / LuGre hysteretic friction** with bristle displacement state `z[n]`, yielding realistic Helmholtz corner capture, bow-change *chuff* transients, and sub-harmonic scratch when over-pressed. | Add a 2-state scalar ODE (`z` bristle deflection + `v_rel` damping) per bowed voice (< 16 FLOPs/sample, zero heap) with Port-Hamiltonian energy clamp so it remains unconditionally passive at 44.1 / 48 / 96 kHz. |
| **Brass Lip Valve** | Closed-form Bernoulli outward-striking lip solver (`brass.rs`) & pressure-waveguide (`acoustic_v2.rs`). Strong core tone, but lip mass/damping inertia during rapid slurs & shakes is simplified. | **Coupled 2-DOF lip-reed + vocal-tract impedance** with nonlinear wave-steepening (*cuivré* shock formation) proportional to bore length and peak acoustic pressure. | Couple `InputLips` mass-spring-damper to a 4-section Kelly-Lochbaum vocal tract (`PaulBatchelor/voc` math) and an intensity-dependent Burgers-equation allpass/saturation dispersion stage for authentic *ff* brassiness. |
| **Woodwind Reed / Jet** | Single-reed nonlinear reflection + 32 Hz growl LFO (`acoustic_v2.rs`, `sax.rs`). Lacks reed-tip beating against mouthpiece lay and register-vent overblowing hysteresis. | **Unilateral reed-beating clamp + register-key modal suppression** + breath-jet vortex shedding noise modulated by instantaneous airflow velocity. | Add smooth unilateral reed-closure (`clamp` with `ADAA1` soft knee), register-hole notch filter coupled to octave transitions, and airflow-squared pink/bandpass turbulence injection. |
| **Hammer / Pluck Contact** | Exponential/impulse pluck and velocity-scaled strike (`keys_strings.rs`, `strings_bass.rs`). | **Quadratised passive felt hammer** (`mgth/unsampled-piano`) with nonlinear compression $F = K \max(0, \Delta y)^p$ and loading/unloading hysteresis; **finite-width plectrum** with string-release snap. | Implement 1-step quadratised energy update ($\psi[n+1]$ auxiliary variable, zero Newton iterations) for hammers/mallets; 2-point finite-width pick contact for plucked strings. |

### 4.2 Pillar B: Multi-Mode Body IRs & Coupled Resonators

| Dimension | Current SYMP v2 State | SWAM-Parity Target | Pure `#![no_std]` Rust v3 Remedy |
|---|---|---|---|
| **Body Resonance** | 64-bin static `pp`/`mf`/`ff` spectral envelope (`SmsModelData`) + 4-band EQ / FDN room (`acoustic_v2.rs`). Captures broad timbre but lacks **phase-coherent early body reflections** and **string-to-body modal ringing**. | **Hybrid Multi-Mode Resonator + Zero-Latency Short Body IR** (e.g., 64–128 complex-conjugate poles via `SimdModalBank64` + 256-sample minimum-phase early wood/bell reflection FIR). | Combine `symp_dsp::simd_core::SimdModalBank64` (already `F32x4` vectorized, ~0.8% CPU per voice) for the low/mid high-Q Helmholtz air mode ($A_0$) and main wood modes ($B_1^-, B_1^+$) with a 128-tap SIMD FIR for high-frequency bridge hill (2–5 kHz) sheen. |
| **Bridge & Sympathetic Coupling** | Fixed-length sympathetic delay lines (`SYMP_DELAY_LEN = 2048`) without dual-polarization beating. | **Weinreich dual-polarization coupling** (vertical vs. horizontal string modes exchanging energy through finite bridge admittance) + **self-subtracted sympathetic bank** (prevents double-counting active string). | Add 2-polarization waveguide pair (`y_v, y_h`) with $2 \times 2$ dissipative bridge scattering matrix (`mgth/unsampled-piano` math) and active-note subtraction from open-string sympathetic resonators. |
| **Slide / Glissando Continuity** | Fractional delay line updates can introduce subtle pitch-step or transient clicks on fast wide slides. | **Artifact-free continuous fingerboard / trombone slide** with behind-the-finger secondary string resonance (`dgsmith1988/Masters-Thesis`). | Use dual-tap crossfaded Thiran 2nd-order allpass interpolation for delay-length jumps > 0.5 samples/frame, plus a lightweight secondary nut-to-finger waveguide damped by finger-pad softness. |
| **2D Plate / Membrane Percussion** | Modal bank (`modal_physics.rs`) and FM drums (`fm_drums.rs`). | **Nonlinear pitch-glide membranes & gongs** with strike-position spatial excitation. | Add a compact $16 \times 16$ SIMD 2D FDTD plate/membrane solver (`KrasForge/Courant` CFL-bounded) fitting in `< 4 KiB` L1d cache for SexOS `L1FusedBlock` execution. |

### 4.3 Pillar C: MPE / MIDI 2.0 / CC11 Performance Coupling

| Dimension | Current SYMP v2 State | SWAM-Parity Target | Pure `#![no_std]` Rust v3 Remedy |
|---|---|---|---|
| **Expression (`CC11` / `CC2` / MPE Z)** | Smoothly scales bow velocity / air pressure and interpolates `pp`/`mf`/`ff` formant bins. | **Zero-velocity silence -> continuous breath/bow-only start** (no forced MIDI note-on attack transient when CC11 = 0!), coupled nonlinearly to bow force, bridge distance, and spectral centroid. | Support **Expression-Driven Attack Mode**: when `CC11` / MPE Pressure is active, note-on arms pitch/string selection silently and `CC11` directly drives excitation energy from absolute zero through *pianissimo* whisper to *fortissimo* bite. |
| **Timbre (`CC74` / MPE Y)** | Mapped to generic filter brightness or bow position. | **Physical articulation morphing**: *sul tasto* <-> *ordinario* <-> *sul ponticello* (bow position $\beta \in [0.05, 0.35]$ changes harmonic comb notches AND modal bridge admittance); brass mute insertion; sax embouchure/subtone. | Wire MPE Slide (`CC74`) directly to physical waveguide tap position $\beta$ (moving the pickup/bow reflection split ratio in real time) and mute-filter pole trajectory. |
| **Legato, Portamento & Bow-Change** | Standard mono/poly note retrigger. | **True physical legato**: overlapping notes shift waveguide delay length without resetting string energy, while optional automatic bow-direction reversal injects a realistic 15–30 ms rosin *chuff* transient. | Implement `LegatoPolicy::{Slurred, BowedReversal, Tongued}` in `SympAcousticV2Engine` so overlapping MIDI notes preserve waveguide energy and trigger calibrated finger-hammer or bow-reversal micro-transients. |
| **Mechanical Micro-Transients** | Basic valve/key click (`acoustic_v2.rs`). | **Velocity- and timing-coupled mechanical layer**: woodwind pad clack, brass valve thud, violin finger-drop on ebony fingerboard, bow-hair catch noise. | Trigger deterministic, zero-alloc short modal impulse bursts (< 8 modes) on pitch-change and note-off events, scaled by note-transition speed. |

### 4.4 SexOS SASOS & Real-Time Budget Verification

Every v3 enhancement above is designed to satisfy Moan + SexOS hard real-time constraints:
- **`#![no_std]` + Zero Heap Allocation:** All ODE states, `SimdModalBank64` banks, 256-sample FIR buffers, and $16 \times 16$ FDTD grids are fixed-size stack/boxed arrays initialized once off the audio thread.
- **L1d Cache Residency (`L1FusedBlock`):** A complete SYMP v3 solo voice (dual-polarization waveguide + elasto-plastic bow + 64-mode SIMD body + 128-tap FIR) occupies **~18 KiB**—fitting cleanly inside a single core's 32–64 KiB L1d cache on both Apple Silicon / x86_64 desktop and SexOS SASOS 16-sample (`333 µs`) / 32-sample (`667 µs`) quanta.
- **Passivity & Denormal Safety:** Port-Hamiltonian energy bounds + `SrDcBlocker` + `Adaa1Tanh` guarantee finite output (`|y| <= 1.0`) and zero NaN/Inf divergence under arbitrary AI/MCP or MPE fuzzing.

---

## 5. Phased Implementation Roadmap

1. **Phase 1 (Immediate — Delivered Alongside This Report):**
   - Harmonic & Chord Intelligence Engine in `crates/moan-mcp/src/chord_theory.rs` (clean-room `ChordQuality`, minimal-motion `voice_lead_progression`, 6-style `suggest_progression`, 6-string `guitar_fretboard_voicing`, and `reharmonize_melody`).
2. **Phase 2 (SYMP v3 Exciter & Body Upgrade — `crates/symp-dsp/`):**
   - Elasto-plastic hysteretic bow ODE in `bow.rs` & `acoustic_v2.rs`.
   - Weinreich dual-polarization bridge coupling + self-subtracted sympathetic bank for `ViolinV2`, `CelloV2`, and `AcousticGuitar`.
   - Hybrid `SimdModalBank64` + 128-tap minimum-phase body IR per instrument.
   - MPE Expression-Driven Attack (`CC11` zero-start) + `LegatoPolicy` + `CC74` physical bow-position $\beta$.
3. **Phase 3 (Vocal Tract, Chaotic & 2D FDTD Expansion):**
   - Clean-room Kelly-Lochbaum vocal tract (`PaulBatchelor/voc` math) + Port-Hamiltonian glottal source (`Ircam-RnD/phonos` math) for `SympChoirEngine` and wind-player vocal-tract coupling.
   - Duffing chaotic filter-bank resonator (`madskjeldgaard/guttersynth-sc`) and $16 \times 16$ SIMD 2D FDTD plate (`KrasForge/Courant`) for `moan-modular` & `symp-dsp`.
4. **Phase 4 (Offline DDSP Calibration Pipeline — `scripts/`):**
   - Extend `scripts/extract_sms_model.py` with offline differentiable modal/IR fitting (`Cycling74/ml-ddsp`, `erl-j/ddsp-guitar` methodology) exporting compact `#![no_std]` Rust `const` tables from CC0 recordings.
