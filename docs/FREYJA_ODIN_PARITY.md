# Freyja and Odin 2 control map

Freyja uses a Rust port of TheWaveWarden's Odin 2 engine. The approved Freyja and EuropaRack concepts define the panel's materials, colors, module layout, scopes and patch cables. Odin 2 defines the baseline behavior. The parameter comparison used upstream source revision `265e9e227581357efb87ed7217381f8a40c5e2bf`. See the [official Odin 2 panel](https://github.com/TheWaveWarden/odin2/blob/265e9e227581357efb87ed7217381f8a40c5e2bf/screenshot.png) and [annotated panel overview](https://dl.dropboxusercontent.com/s/hvfewfykddmunrd/Odin2_manual_v2.3.0.pdf#page=6).

| Odin 2 position | Controls to preserve | Freyja Studio location and status |
| --- | --- | --- |
| Top strip | Unison count, detune and width, poly/legato/retrigger, master, tuning, reset and settings | Play and Env / LFO cover play mode, unison, and master. The preset strip resets to Odin's Init Patch and imports Scala scales and keyboard mappings. Tuning export, separate resets, and plug-in settings remain open. |
| Three oscillator bays across the top | Type and off, octave/semitone/fine, gain, reset, sync, and type-dependent controls. The 11 engines include analog, wavetable, multi, vector, chiptune, FM, PM, noise, WaveDraw, ChipDraw, and SpecDraw. | PLAY has three oscillator cards. OSC provides the full-size editors. The draw tools need action-by-action comparison with Odin's editor menus. |
| Filter 1 left, filter 2 right, amp/distortion center, filter 3 below center | Oscillator inputs per filter, filter 1 → filter 2, each filter → amp, then stereo filter 3 in its original signal path. Type/off, cutoff, resonance, velocity, envelope, keyboard tracking, drive, gain and type-specific options. Amp velocity/gain/pan and distortion type/on/boost/mix. | FILTER contains three filter cards with routing toggles, amp and distortion. The PLAY view highlights the first two filters. |
| Bottom left | Amp, filter, mod and global ADSRs, including loop controls. LFO 1–3 and global LFO, with wave, reset, free rate and sync. XY, mod wheel, pitch bend and range, glide. | ENV and the performance strip expose these controls. Retain their individual values and mode choices when adding patch cables. |
| Right effects bay | Delay, Phaser, Chorus, Flanger and Reverb control pages. Independent enable states and effect ordering. | FX shows all five effects and supports order changes for the four movable effects. |
| Bottom-right tabs | Nine modulation rows with source, two destinations, two signed depths, scale source/depth, and clear. Arpeggiator/step sequencer with pattern, rate, gate, octaves and 16 steps with on/off, transpose and two modulation lanes. | MOD and ARP expose these sections. MOD has all nine clear buttons. Preserve both matrix editing and graphical routing. |
| Presets tab | Factory and user banks, categories, load, save, save-as, import/export, and patch reset. | The native rack loads 260 factory patches plus Init Patch, opens and saves `.odin` patches, and manages `.osb` soundbanks. Cross-application round-trip testing with upstream Odin remains open. |

Freyja's adapter and the upstream automation definitions match across all 258 rows, including IDs, ranges, defaults, and stepped flags. Mod wheel and pitch bend use separate transient performance controls. End-to-end parity also requires checking editable ranges, menus in every mode, preset and tuning round-trips, routing behavior, and saved-session restoration.

## Native Moan rack

Select Freyja in Project SYMP. The Play page uses the approved Freyja concept. The Oscillators, Filters, Env / LFO, Mod Matrix, Arp / Steps, and FX pages expose the detailed controls. The native patch strip loads and saves individual Odin patches, reads and writes Odin soundbanks, and applies Scala scales with optional keyboard mappings.

The original 258 automation positions remain stable. Moan stores 158 numeric Odin patch properties after those positions, followed by 822 drawable-oscillator points and up to 128 keyboard tuning frequencies. Projects with older parameter lists inherit their selected patch's defaults for the new tail. Transport-synchronized Freyja controls follow the host tempo at audio-block boundaries.

The oscillator displays preview the analog shapes and editable draw curves. The filter preview illustrates the selected model and cutoff. Patch cables on Play visualize active modulation routes. Full editing takes place in the matrix. The browser Studio and the native rack remain separate entry points.

The native implementation still needs the original tuning-file export and independent tuning reset actions, Odin's plug-in/global settings, and an end-to-end audit of every mode-dependent menu and routing choice. The five audition clips compare the original SYMP and PMS sounds with WaveDraw versions of one cycle from each. This transfers a waveform and leaves the source patch's resonators, envelopes, modulation, and effects specific to its original engine.
