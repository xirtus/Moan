# Moan Studio AI/MCP, Vibe Forge & West Coast GPU Modular Architecture Report

> **Document Scope:** Milestone M1 Audit, Clean-Room Synthesis & Integration Blueprint  
> **Primary Workspace:** `/Users/xmacbookm5/Projects/Moan` (build & verify first)  
> **Secondary Target:** `/Users/xmacbookm5/Projects/Sex` (SexOS non-POSIX SASOS integration)  
> **License:** Strictly `GPL-3.0-only` across all new and modified workspace crates  
> **Clean-Room & Trademark Policy:** Zero AGPL-3.0 or proprietary code copied; zero third-party trademarked brand names in public Rust identifiers, module titles, preset names, tags, or UI strings.

---

## 1. Repository Currency Verification & Mandatory Integration Order

### 1.1 Git & Workspace Currency Audit

Inspection of commit history and working trees across `/Users/xmacbookm5/Projects/Moan` and `/Users/xmacbookm5/Projects/Sex` confirms that **`Moan` is strictly newer** and serves as the authoritative upstream for audio DSP, Project SYMP, and SexOS RT/PKU primitives:

| Repository | Verified HEAD Commit | Commit Timestamp | Audio / SYMP / RT State | Local Uncommitted Work to Preserve |
|---|---|---|---|---|
| **`/Users/xmacbookm5/Projects/Moan`** | `ec270a57eb7d599370ec460e30bf1b71289619f9` | `2026-12-09 07:15:58 -0600` | `symp-dsp` (55 instruments, 11 FX, `simd_core.rs`, `cinema_westcoast.rs`, `no_std_math.rs`), `symp-model`, `moan-symp`, `moan-core/src/{sexos_rt.rs, sasos_sandbox.rs}`, `prowave-engine/src/dag.rs` (multi-core wave DAG + `SilenceTracker`), `moan-studio/src/symp_gpu.rs` | `crates/moan-studio/src/main.rs` (`--export-canvas` CLI flag), `crates/moan-studio/src/canvas_export.rs` |
| **`/Users/xmacbookm5/Projects/Sex`** | `71f20a827767147cf11c4dc2b617390bd80f0c79` | `2026-12-06 12:13:28 +0000` | Older `crates/moan-core` (pre-`sexos_rt.rs` / `sasos_sandbox.rs`), older `crates/moan-modular` (2026-12-07 snapshot), `apps/moan` (`#![no_std]` SexOS guest), `apps/moan-studio` (`sex-egui`), `crates/sex-pdx/{sched.rs, sound_ring.rs, uiir.rs, dma_pool.rs}`, `kernel/src/pku.rs`, `servers/sexbell` | `apps/polyamour -> apps/polymour`, `crates/sex-moss-engine`, `servers/sexbell/src/{audio_pipeline.rs, moss_stream_bridge.rs}`, `crates/sex-pdx/src/{spotlight.rs, virtio.rs, vm.rs}` |

### 1.2 Mandatory Integration Order

1. **Phase A — `/Users/xmacbookm5/Projects/Moan` (M1–M6):** Implement, harden, and verify all pure-DSP `#![no_std]` crates (`symp-model`, `symp-dsp`, `moan-modular`, `moan-vibe-forge` VM core), host/bridge crates (`moan-mcp`, `moan-modular-bridge`), and desktop studio integration (`moan-studio`, `prowave-project`, root `Cargo.toml`) first.
2. **Phase B — `/Users/xmacbookm5/Projects/Sex` (M7):** After M2, M3, and M6 pass all workspace, `#![no_std]`, zero-allocation, and trademark gates in `Moan`, sync the verified `#![no_std]` crates into `Sex/crates/` and wire `Sex/apps/moan` and `Sex/apps/moan-studio` without disturbing unrelated SexOS working-tree changes (`polymour`, `sex-moss-engine`, unrelated `sexbell`/`sex-pdx` edits).

### 1.3 Baseline Findings & Remediations Applied

- **Stack Usage in Debug Tests:** Constructing large SYMP engines inline before boxing in `moan-symp` can overflow the default 2 MiB debug test-thread stack. All release verification runs under `cargo test --workspace --release`, and new crates (`moan-modular`, `moan-vibe-forge`) box large voice/delay pools on setup off the audio thread.
- **`#![no_std]` Enablement Gap (`symp-model` & `symp-dsp`):** Prior to M2, `moan-core` and `moan-modular` declared `#![no_std]`, whereas `symp-model` and `symp-dsp` relied on `std` float intrinsics and `std::sync::OnceLock` (in `band.rs` and `chip_fm4.rs`). M2 adds `#![cfg_attr(not(feature = "std"), no_std)]` with `default = ["std"]`, crate-local `no_std_math` minimax/fast-math shims (`no_std_math::{FloatExt, F64Ext}`), and `std`-gated/atomic table initialization so `symp-model`, `symp-dsp`, `moan-modular`, and `moan-vibe-forge` pass `--no-default-features` checks cleanly.
- **Trademark Hygiene Cleanup:** Legacy identifiers and catalog strings in `moan-modular` (such as `"Moog Ladder VCF"`, `"Buchla Wavefolder"`, `"VCV Host"`/`"VCV Dark Room"`, `"Plogue Bidule"`, `BidulePluginHost`, `BiduleParallelFxSplitter`) are scrubbed and replaced with trademark-free Moan/EuropaRack names (`"Transistor Ladder VCF"`, `"West Coast Wavefolder"`, `"Dark Room"`, `"Modular Plugin Host"`, `ModularPluginHost`, `ParallelFxSplitter`, preserving binary tag `u8 = 18` in `serialize.rs`).
- **License Hygiene:** Root `Cargo.toml` enforces `[workspace.package] license = "GPL-3.0-only"`. All new crates (`moan-vibe-forge`, `moan-mcp`, `moan-modular-bridge`) carry `license = "GPL-3.0-only"` and `// SPDX-License-Identifier: GPL-3.0-only`. (`crates/prowave-engine/Cargo.toml` retains upstream `GPL-3.0-or-later`, which is compatible with `GPL-3.0-only`.)

---

## 2. Current Moan & SexOS Architecture Audit

### 2.1 `crates/moan-studio/src/` Core Subsystems

- **`undo.rs` (`History`):** Records up to `LIMIT = 100` `Project` snapshots by comparing `crate::file_commands::content(p)` (`prowave_project::ProjectDoc`). Playhead/transport state (`position_beats`, `playing`, `recording`) is preserved across `undo()`/`redo()`, while `song_rev` increments on `restore()` so `engine_sync.rs` rebuilds audio state deterministically. Previously, `project_io::to_doc` hardcoded `symp: None` and `symp_fx: None`; M6 extends `ProjectDoc`, `TrackDoc`, and `InsertDoc` with `#[serde(default)]` fields (`symp`, `symp_fx`, `vibe_forge`, `modular_rack`) so all AI/MCP, Vibe Forge, and Modular Rack mutations survive Undo/Redo and `.prowave` persistence.
- **`model.rs` (`Project`, `Track`, `Insert`, `SympTrackUse`):** `Insert` stores `plugin: Option<PluginId>`, `hosted: u32`, `symp_fx: Option<&'static str>`, and `params: [f32; 32]` (matching `prowave_engine::MAX_FX_PARAMS = 32`). Because `VibeForgeEffect` and `VibeForgeInstrument` expose **64 parameters** (`NUM_PARAMS = 64`), M6 adds dedicated 64-parameter `vibe_forge` state on `Insert` and `Track` rather than truncating to 32 parameters.
- **`engine_sync.rs`:** Translates `Project` diffs into lock-free `rtrb` `prowave_engine::Command` messages for the real-time thread, instantiates `SympTrackUse` and `symp_fx` engines via `moan-symp`, and wires `VibeForgeInstrument`/`VibeForgeEffect` (`BlockInstrument`/`BlockEffect`) while syncing all 64 parameters directly on creation and parameter changes.
- **`symp_gpu.rs` (`SympGpuResources`, `SympCallback`):** Uses `egui_wgpu::CallbackTrait` (`prepare` + `paint`) registered once at startup via `init(Option<&RenderState>)`. Pre-allocates a single uniform buffer (`MAX_DRAWS_PER_FRAME = 64`, `UNIFORM_STRIDE = 256` bytes dynamic offset = 16 KiB total) and a single `wgpu::RenderPipeline` with zero per-frame GPU buffer/texture allocations, automatically falling back to 2D `egui::Painter` when headless. `modular_gpu.rs` follows this exact pattern.
- **Idle Redraw Discipline:** Unconditional `ctx.request_repaint_after(...)` in UI panels causes unnecessary 60 Hz CPU/GPU wakeups when audio is silent. Both `modular_rack_ui.rs` and `symp_ui.rs` gate continuous repaints on active audio RMS, transport playback, active cable/control drag, or live MIDI/OSC telemetry deltas.

### 2.2 `crates/prowave-engine/src/` Real-Time & DAG Engine

- **`plugin.rs` (`PLUGIN_BLOCK = 128`):** Defines `BlockInstrument: Send` (`note_on`, `note_off`, `control`, `set_param`, `load_preset`, `all_notes_off`, `reset`, `render_block`) and `BlockEffect: Send` (`set_param`, `process`, `latency_samples`, `reset`, `takes_settings`, `boxed_clone`, `set_offline`). `moan-vibe-forge` implements both traits directly instead of inventing parallel host interfaces.
- **`dag.rs` (`DagPlan`, `DagScheduler`, `StereoBlock`, `SilenceTracker`):**
  - Pre-compiles topological waves offline (`Wave 0` independent source tracks -> `Waves 1..K` buses/auxes/summing stacks -> `Final Wave` master summing + master inserts).
  - Uses 64-byte cache-line-aligned `StereoBlock` (`MAX_BLOCK = 128`) and canonical pull lists so `render_serial` and `render_parallel` produce bit-identical IEEE-754 output (`max_abs_diff == 0.0`).
  - Synchronizes pre-spawned workers with cache-line-padded atomic generation counters and `std::hint::spin_loop()` (`WORKER_SPIN_LIMIT = 2048`), with zero mutexes or allocations on the audio thread.
  - `SilenceTracker` sleeps silent nodes below `-110 dBFS` (`SILENCE_THRESHOLD = 3.16e-6`) after `DEFAULT_SILENCE_HOLD_FRAMES = 2048` frames and wakes instantaneously on MIDI events or input transients.
- **`core.rs`:** Lock-free SPSC `rtrb` `Command` ring (`MAX_TRACKS = 1024`, `MASTER_TRACK = u16::MAX`) paired with triple-buffered `StateReader` telemetry.

### 2.3 `crates/moan-modular/` (EuropaRack `#![no_std]` Modular Engine)

- **Core Signal & Graph Model:** `#![no_std]` + `extern crate alloc`, `BLOCK_FRAMES = 64`, `MAX_POLY = 16`, `RATE = 48_000`, `PortKind::{Audio, Cv, Gate}` (`+/-5V` audio, `+/-10V` CV, `0..10V` gate, 1V/oct pitch with `0.0V = C4`).
- **Lock-Free RT Guarantees (`src/rt.rs` & `src/graph.rs`):**
  - `PatchGraph::process_block()` and `process_quantum(frames)` (`1..=64`) **never** invoke `compile()` or allocate on the audio thread.
  - `CompiledPlanSlot` / `CompiledPatchSwap` (`PatchGraphHandle`) compiles topology edits off-thread and swaps plans atomically (`Acquire`/`Release`), pushing retired plans into `GarbageQueue<T, CAP>` for off-thread deallocation.
  - `ModularCommandRing<CAP>` (`SetParam`, `NoteEvent`) and `ScopeTelemetrySnapshot` (`waveform: [f32; 128]`, `vactrol_led: [f32; 8]`, `peak_l`, `peak_r`, `write_cursor`) operate with zero allocations.
- **33 Built-In Modules (`ModuleKind = 0..=32`) & 16 Factory Patches:** Includes classic East Coast, 5 new West Coast modules (`ComplexDualOsc`, `DualVactrolLpg`, `DualSlopeGen`, `SourceOfUncertainty`, `TouchplateSequencer`), 3 utility/spatial modules (`AttenuverterOffset`, `BooleanLogic`, `StereoGranularReverb`), and 6 clean-room Eurorack DSP engines (`MacroOscillatorI`, `MacroOscillatorII`, `SympatheticModalResonator`, `PhysicalVoiceExciter`, `TextureGranularI`, `TextureGranularII`), accelerated via `symp_dsp::simd_core` (`F32x4`, `SimdCytomicSvf4`, `SimdPolyBlep4`, `AdaptiveOversampler2x`, `SimdModalBank64`).

### 2.4 `crates/moan-core/src/{sexos_rt.rs, sasos_sandbox.rs}` & `docs/SEXOS_SASOS_AUDIO_ARCHITECTURE.md`

- **`sexos_rt.rs` (`#![no_std]`):**
  - `SasosDmaRing<const FRAMES: usize>` (`FRAMES >= 16`, power of two, e.g. `64` for 16-sample / 333 us quanta, `128` for 32-sample / 667 us quanta): cache-line-aligned (`CacheAlignedCursor`) lock-free SPSC ring with `SeqCst` Dekker `wake_armed` fence so steady-state live playback makes zero syscalls.
  - `Doorbell` trait (`NoopDoorbell`, `AtomicDoorbell`, `FnDoorbell<F>`) binding to `sex_pdx::pdx_call(SLOT_BELL, OP_PLAY, 0, 0, 0)`.
  - `L1FusedBlock<const N: usize>` (`L1Block32` = 256 B = 4 cache lines) executing `Instrument -> FX -> BusAccum` in-place in L1d cache.
  - `SasosBusSlice<'a>` for zero-copy, capability-scoped multitrack/sidechain bus sharing across `GLOBAL_VAS`.
- **`sasos_sandbox.rs` (`#![no_std]`):**
  - `PkuKey` (`KERNEL = 0`, `SHARED_AUDIO = 14`, `UNTRUSTED_PLUGIN = 15`), `pkru_mask_only_self_and_shared`, `pkru_mask_with_ro_bus`, and `read_pkru`/`write_pkru` (gated behind `feature = "sexos-pku"` so SexOS ring-3 binaries statically verified against raw `WRPKRU` use the simulated/kernel-trampoline path).
  - `CycleCounter`, `HwCycleCounter` (`RDTSC`/`CNTVCT_EL0`), `CycleBudgetGuard`, `FaultPolicy::{DryPass, Silence, Quarantine}`, `DomainFault`, `SasosPluginArena<FRAMES, EVENTS>`, and `SasosPluginDomain::invoke`.
- **`loudness.rs` (`#![no_std]` + `alloc`):** Provides ITU-R BS.1770-4 K-weighted integrated/momentary/short-term LUFS, LRA, and 4x oversampled true peak (`LoudnessMeter`), reused directly by `moan-mcp`'s Mix Doctor.

### 2.5 SexOS Kernel & Server Seams (`/Users/xmacbookm5/Projects/Sex`)

- `crates/sex-pdx/src/sched.rs`: EDF `deadline(period_us)` (syscall 104, clamped `500 us ..= 100 ms` — lowering floor to `250 us` admits 16-sample 333 us quanta).
- `crates/sex-pdx/src/sound_ring.rs`: `Ring`, `OP_PLAY = 0xC9`, `OP_LISTEN = 0xCB`, `RATE = 48_000`.
- `crates/sex-pdx/src/uiir.rs`: Page-separated lock-free `Producer`/`Consumer` (`RING_BYTES = 4096`, `RECORD_BYTES = 32`) for zero-copy telemetry to `sexdisplay`.
- `crates/sex-pdx/src/dma_pool.rs`: `DmaRegionPool::reserve` and `DmaLease` lifecycle (`Available -> Prepared -> InFlight -> Quarantined`).
- `kernel/src/pku.rs` & `servers/sexbell/`: 16 PKU keys in `GLOBAL_VAS` and ring-3 HDA MSI-X DMA (`OP_PLAY`).

---

## 3. Clean-Room Reference Synthesis (Patterns & Published DSP Math Only)

All external reference repositories were studied strictly at the level of **publicly documented architectural patterns, protocol schemas, and published DSP mathematics**. Zero AGPL-3.0, proprietary, or unlicensed source code was copied, and all Moan/SYMP modules use `GPL-3.0-only` clean-room Rust with trademark-free naming.

### 3.1 DAW MCP & AI Production Agents

- **Repositories Studied:** `devicedaw/device` *(AGPL-3.0 — studied architecturally, zero code copied)*, `rosasynthesiz/flstudio-mcp`, `bonfire-systems/reaper-mcp`, `shiehn/total-reaper-mcp` *(MIT)*, `dschuler36/reaper-mcp-server`, `ahujasid/ableton-mcp` *(MIT)*, `ptaczek/daw-mcp`, `karl-andres/fl-studio-mcp`, `alextrzyna/mcp-muse`.
- **Architectural Patterns Synthesized for `moan-mcp`:**
  1. **Native In-Process Stdio JSON-RPC 2.0 Server:** Rather than a two-process Python-to-TCP/file-polling bridge (as in external DAW adapters), `moan-mcp` embeds directly inside `moan-studio --mcp` over newline-delimited stdio JSON-RPC 2.0 (`PROTOCOL_VERSION = "2024-11-05"`), backed directly by `prowave-project` and `prowave-engine`.
  2. **Transactional Command Safety (`snapshot -> validate -> apply -> readback -> rollback`):** Derived from production-agent safety requirements (`SessionTransaction`), ensuring malformed indices, out-of-range gains (`[-96.0, +6.0]` dB), invalid BPM (`[20.0, 300.0]`), or non-finite parameters atomically roll back `ProjectDoc` and `song_rev`.
  3. **Musical DSL & Human-Unit Translation:** Converts natural-language musical intents (`create_euclidean_pattern` via Bjorklund's algorithm, `compose_in_scale` across 9 modal/diatonic scales, `apply_eq_intent`, `apply_compression_intent`, `gain_stage_mix`, `symp_load_instrument`, `symp_tweak_params`) into validated engine parameters.
  4. **Audio-Aware Mix Doctor (Solving LLM "Audio Blindness"):** Combines ITU-R BS.1770-4 LUFS + 4x oversampled true peak (reusing `moan_core::loudness::LoudnessMeter`), crest factor, 6-band spectral PSD + OLS tilt (`20 Hz – 20 kHz`), Pearson stereo phase correlation + M/S ratio, high-frequency spectral-flux transient density, and pre-FX vs post-FX delta reporting.

### 3.2 Runtime AI Plugin & Synth Compilation

- **Repositories Studied:** `k1ln/VibePlugin` *(AGPL-3.0 — studied architecturally, zero code copied)*, `MomoPewpew/McpSynth`, `mard4/vital-mcp`.
- **Architectural Patterns Synthesized & Upgraded for `moan-vibe-forge`:**
  1. **Deterministic `#![no_std]` Register/DAG Bytecode VM (vs. WASM/WebView):** Instead of AssemblyScript + Wasmtime + JUCE WebView, Moan uses a custom `#![no_std]` 32-register, 64-parameter DSP bytecode VM (`VibeForgeVm`, `ForgeOp`) with pre-allocated state pools (`16` oscillators, `16` filters, `8` envelopes, `4` fixed delay lines), static verification (`validate_program` forbidding backward jumps, OOB indices, NaN/Inf constants, and `> 512` ops), per-frame fuel caps (`DEFAULT_FUEL_LIMIT = 1024`), denormal flushing (`|x| < 1e-24 -> 0`), and SexOS PKU arena + `CycleBudgetGuard` execution (`VibeForgePkuHost`).
  2. **Closed-Loop Acoustic Refinement:** Implements offline RIFF WAV rendering (`render_preview_wav`), 32-band log spectrogram + `TimbreMetrics` (centroid, flatness, flux, harmonicity, odd/even ratio, attack/decay, RMS/peak, ZCR), target matching (`match_audio`, `match_partials`, `match_harmonics`), and derivative-free parameter refinement (`refine_params`).
  3. **Live 8-Slot A/B Test Bin & Portable `.moanforge` Bundles:** Pre-allocated 8-slot `TestBin` with atomic slot selection and 10 ms equal-power (`sin`/`cos` $\pi/2$) crossfades, plus FNV-1a-64-checksummed, size-bounded (`<= 1 MiB`) `.moanforge` JSON bundles.

### 3.3 Eurorack, West Coast & Modular Synthesis

- **Repositories & Curated Surveys Studied:** `DISTRHO/cardinal` *(GPLv3+)*, `vcvrack` *(GPLv3+)*, `the-seekers-project/vBuchla-700`, `s1thlord/7MU009-Idon`, `stevelittlefish/unracked-vst`, `saustin2010/mpc-vst-denis`, `newdigate/eurorack-awesome`, `psykon/awesome-synth`, `landscape82/awesome-eurorack-modular-resources`.
- **Published DSP Mathematics Extracted (Clean-Room Rust in `moan-modular`):**
  1. **Voltage & Polyphony Standard:** `1V/oct` pitch (`f = 261.6256 * 2^V`), `+/-5V` audio, `+/-10V` CV, `0..10V` gates, 16-channel polyphonic `SignalBuffer` (`64` frames @ `48 kHz`).
  2. **Thru-Zero Linear FM & Multi-Stage Wavefolding:** Complex Dual Oscillator (`ComplexDualOsc`) with carrier/modulator phase reversal on negative linear FM excursions; wavefolder (`Wavefolder`) using first-order antiderivative anti-aliasing (`ADAA1`: $(F_1(x_n) - F_1(x_{n-1})) / (x_n - x_{n-1})$) paired with `symp_dsp::simd_core::AdaptiveOversampler2x`.
  3. **Nonlinear Vactrol Optocoupler ODE (`DualVactrolLpg`):** Models asymmetric fast photo-emitter charge vs. slow power-law/multi-exponential dark recovery (`80 ms .. 1500 ms` memory tail) modulating coupled TPT lowpass cutoff and VCA gain (`Lowpass` / `Vca` / `Both`).
  4. **Dual Universal Slope Generator (`DualSlopeGen`):** Asymmetric `Rise`/`Fall` integrator with continuous log/linear/exponential curve shaping, cycle mode, and `EndOfRise`/`EndOfFall` triggers (supporting envelopes, slew limiting, LFOs, and sub-harmonic division).
  5. **Uncertainty & Kinesthetic Sequencing:** `SourceOfUncertainty` (fluctuating smooth noise, quantized `N+1` distribution, stored S&H with skew, white/pink noise) and `TouchplateSequencer` (CV-addressable multi-stage pitch/pulse/glide).
  6. **TPT ZDF Ladder & 6 Clean-Room Eurorack Engines:** Zero-delay-feedback 4-pole `LadderVcf` with per-stage `tanh` saturation; `MacroOscillatorI` & `MacroOscillatorII` (16 synthesis algorithms + percussion/noise models); `SympatheticModalResonator` (`SimdModalBank64`, 64 modes, 4-voice polyphony); `PhysicalVoiceExciter` (coupled bow/blow/strike waveguide + modal body); `TextureGranularI` & `TextureGranularII` (up to 4s @ 48 kHz circular stereo buffer, 32 Hann-windowed grains, freeze, dual-tap delay).

---

## 4. Subagent File-Ownership Matrix, Trait/IPC Contracts & SexOS Resource Budget

### 4.1 Non-Overlapping Milestone & File-Ownership Matrix (M1–M7)

| Milestone | Scope | Exclusive Owned Files | Dependencies | Primary Verification Gate |
|---|---|---|---|---|
| **M1** | Docs, Audit & Notices | `docs/AI_MODULAR_ARCHITECTURE_REPORT.md`, `SYMP_THIRD_PARTY_NOTICES.md`, `README.md` | Reads codebase & M2–M6 contracts | Report complete, notices accurate, zero trademarks, `GPL-3.0-only` |
| **M2** | West Coast/Eurorack DSP & `#![no_std]` `symp-dsp`/`symp-model` | `crates/moan-modular/**`, `crates/symp-dsp/**`, `crates/symp-model/**` | None | `cargo check -p symp-model -p symp-dsp -p moan-modular --no-default-features`; `cargo test -p moan-modular --release` (`CountingAlloc`, Krell WAV, trademark scan) |
| **M3** | Runtime AI Plugin & Synth Forge | `crates/moan-vibe-forge/**` | `moan-core`, `symp-dsp`, `prowave-engine` (`std`) | `cargo check -p moan-vibe-forge --no-default-features`; `cargo test -p moan-vibe-forge --release` |
| **M4** | Native MCP Server & Mix Doctor | `crates/moan-mcp/**` | `moan-core`, `prowave-project`, `prowave-engine`, `moan-symp` | `cargo test -p moan-mcp --release` |
| **M5** | Modular MIDI/MPE/MIDI 2.0 + UDP OSC + Modular MCP | `crates/moan-modular-bridge/**` | M2 (`moan-modular`), `moan-core` | `cargo test -p moan-modular-bridge --release` |
| **M6** | Resource-Frugal GPU/2D Modular UI & Workspace Wiring | `Cargo.toml`, `crates/prowave-project/src/lib.rs`, `crates/moan-studio/Cargo.toml`, `crates/moan-studio/src/{modular_gpu.rs, modular_rack_ui.rs, mcp_wiring.rs, moan_suite.rs, menus.rs, model.rs, project_io.rs, undo.rs, engine_sync.rs, main.rs, symp_ui.rs}` | M2, M3, M4, M5 | `cargo check --workspace` (0 warnings); `cargo test --workspace --release`; `--mcp` smoke test; `--screenshot` 2D fallback |
| **M7** | SexOS SASOS Integration | `/Users/xmacbookm5/Projects/Sex/Cargo.toml`, `Sex/crates/{moan-core, moan-modular, symp-model, symp-dsp, moan-vibe-forge}/**`, `Sex/apps/moan/**`, `Sex/apps/moan-studio/**` | M2, M3, M6 | Host `cargo test` in `Sex`; `cargo check --manifest-path apps/moan/Cargo.toml --target x86_64-sex-app.json -Z build-std=core,compiler_builtins,alloc -Z build-std-features=compiler-builtins-mem` |

### 4.2 Exact Trait & IPC Contracts

1. **Prowave Engine Plugin Boundary (`prowave_engine::plugin`):**
   - `BlockInstrument` (`note_on`, `note_off`, `control`, `set_param`, `load_preset`, `all_notes_off`, `reset`, `render_block`) implemented by `moan_vibe_forge::VibeForgeInstrument` (16-voice polyphonic, 64 params).
   - `BlockEffect` (`set_param`, `process`, `latency_samples`, `reset`, `takes_settings() -> false`, `boxed_clone`, `set_offline`) implemented by `moan_vibe_forge::VibeForgeEffect` (`PLUGIN_BLOCK = 128`, 64 params).
2. **Modular Patch & Lock-Free Swap Boundary (`moan_modular`):**
   - `Module` trait (`kind`, `inputs`, `outputs`, `param_count`, `get_param`, `set_param`, `reset`, `process_block`, `process_quantum`, `telemetry_led`, `master_frame`).
   - `PatchGraph` (offline `compile()`, `encode_patch()` / `decode_patch()`, zero-alloc RT `process_block()` / `process_quantum(1..=64)`).
   - `CompiledPatchSwap` / `PatchGraphHandle` + `CompiledPlanSlot` + `GarbageQueue<T, CAP>`: off-thread compile and `Acquire`/`Release` atomic live swap.
   - `ModularCommandRing<CAP>`: `#![no_std]` lock-free SPSC ring carrying `ModularCommand::{SetParam { node, param, value }, NoteEvent(ModularMidiEvent)}`.
   - `ScopeTelemetrySnapshot`: `#[repr(C)]` fixed 128-sample waveform + 8 vactrol LEDs + `peak_l`/`peak_r` updated in-place on the RT thread.
3. **Vibe Forge VM & SASOS Sandbox Boundary (`moan_vibe_forge` + `moan_core`):**
   - `VibeForgeVm` + `ForgeOp` + `ForgeProgram` + `validate_program` (100% `#![no_std]`, zero-alloc `process_quantum`, `DEFAULT_FUEL_LIMIT = 1024`).
   - `VibeForgePkuHost`: wraps `moan_core::sasos_sandbox::{SasosPluginDomain, SasosPluginArena<128, 64>}` (`PkuKey::KERNEL = 0`, `SHARED_AUDIO = 14`, `UNTRUSTED_PLUGIN = 15`), `CycleBudgetGuard`, `FaultPolicy::{DryPass, Silence, Quarantine}`, and `arena.output_is_finite()`.
   - `TestBin`: 8 pre-allocated `VibeForgeSlot` instances (`TEST_BIN_SLOTS = 8`) with atomic active-slot switching and 10 ms equal-power crossfade.
   - `MoanForgeBundle`: versioned (`MOANFORGE_FORMAT_VERSION = 1`), FNV-1a-64 checksummed (`fnv1a_64`), size-bounded (`MAX_BUNDLE_BYTES = 1 MiB`) `.moanforge` bundle.
4. **MCP Server & Transaction Boundary (`moan_mcp`):**
   - `McpServer` (newline-delimited stdio JSON-RPC 2.0, `PROTOCOL_VERSION = "2024-11-05"`) dispatching to `ToolProvider` (`tools()`, `call(name, args)`) and `ResourceProvider` (`resources()`, `read(uri)`).
   - `SessionTransaction`: `snapshot -> validate -> apply -> readback -> rollback` over `McpDawSession` (`DawSessionSnapshot`, `verify_session_invariants`).
   - `DawToolProvider`: `daw_*`, `symp_*`, 7 musical DSL tools, `mix_doctor_analyze`, `mix_doctor_compare_fx` (`MixDoctorReport`, `PrePostDeltaReport`).
   - External extensions (`moan_modular_bridge::ModularToolRegistry` 9 `modular_*` tools + M6 `VibeForge` tools) plug into `McpServer` via `ToolProvider` in `moan-studio/src/mcp_wiring.rs` without creating cyclic crate dependencies.
5. **Hardware & Protocol Bridge Boundary (`moan_modular_bridge`):**
   - `MidiCvBridge` + `MidiLearnRouter` (`MAX_MIDI_LEARN_MAPPINGS = 64`): parses MIDI 1.0, MPE (`MpeConfig`), and MIDI 2.0 UMP into 16-channel `PolyCvFrame` (`pitch_cv`, `gate_cv`, `velocity_cv`, `slide_cv`, `pressure_cv`, `mod_wheel_cv`) and emits `ModularCommand::SetParam` / `NoteEvent`.
   - `OscBridge` (`OSC_RING_CAPACITY = 256`, `MAX_OSC_BUNDLE_DEPTH = 8`, `MAX_OSC_PACKET_BYTES = 16_384`): non-blocking UDP OSC 1.0/1.1 encoder/decoder (`decode_packet`, `encode_packet`) communicating with the audio thread exclusively over bounded `rtrb` SPSC rings (`OscToAudioEvent`, `AudioToOscEvent`), dropping newest events on overflow and incrementing `OscStats::dropped_events`.

### 4.3 `#![no_std]` Shared DSP Boundary & SexOS Ring-3 Safety

- **Pure `#![no_std]` Crates:** `moan-core`, `symp-model` (`--no-default-features`), `symp-dsp` (`--no-default-features`), `moan-modular`, and `moan-vibe-forge` (`--no-default-features` VM core + `VibeForgePkuHost`). Desktop Moan and SexOS SASOS compile and execute the exact same pure-Rust DSP math.
- **SexOS Ring-3 `WRPKRU` Prohibition:** SexOS statically audits ring-3 ELFs (`ARCHITECTURE.md` §1.8) to forbid raw `WRPKRU`/`RDPKRU` opcodes outside the kernel-blessed trampoline. Therefore, SexOS userland guests (`apps/moan`, `apps/moan-studio`) **must not** enable `moan-core/sexos-pku`; they invoke `SasosPluginDomain` through the simulated/kernel-trampoline path, bind `FnDoorbell` to `sex_pdx::pdx_call(SLOT_BELL, OP_PLAY, 0, 0, 0)`, stream telemetry over `sex_pdx::uiir::Producer`, and render modular UI in `Sex/apps/moan-studio` via the 2D `sex-egui` `egui::Painter` path.

### 4.4 SexOS SASOS Performance & Resource Budget

Target baseline: **3.5 GHz `x86_64` SASOS core, 48 kHz sample rate, 32-sample quantum (`666.7 us` = 2,333,333 cycles/core)** (and **16-sample quantum = `333.3 us` = 1,166,667 cycles/core**):

| Subsystem / Operation | Budget per 32-Sample Quantum | Memory & Execution Discipline |
|---|---:|---|
| **`sexbell` HDA MSI-X + `SasosDmaRing<128>`** | ~1,200 cyc (0.05%) | Cache-line padded `written`/`taken` cursors; steady-state zero syscalls via Dekker `wake_armed` |
| **Native `moan-modular` West Coast Graph (16 voices, SIMD)** | ~45,000–95,000 cyc (2.0–4.1%) | Pre-allocated `SignalBuffer`s, `symp_dsp::simd_core` (`F32x4`/`F32x8`), `L1FusedBlock<32>` (256 B) |
| **`moan-vibe-forge` VM + `CycleBudgetGuard` + PKU Arena** | <= 40,000 cyc (1.7%) / synth | Fixed 32-reg VM, bounded fuel (`<= 1024` ops/frame), zero `CR3` switch / zero TLB flush (`~40 cyc` callgate or `<1,000 cyc` `PDX_CALL`) |
| **`moan-modular-bridge` SPSC Drain (MIDI / OSC -> CV)** | <= 800 cyc (0.03%) | Bounded `rtrb` / `Acquire`-`Release` ring pop; zero syscalls or allocations on audio thread |
| **`UiIR` Lock-Free Scope & Meter Telemetry** | ~250 cyc (0.01%) | Single `Release` store to 4 KiB page-separated `UiIR` ring |
| **Desktop GPU Modular Rack (`modular_gpu.rs`)** | < 0.4 ms GPU frame | Single dynamic-offset uniform buffer (`128 * 256 B = 32 KiB`), analytical SDF catenary cables, 0 per-frame GPU allocs, **0% idle CPU/GPU when silent** |
