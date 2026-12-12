# Halcyon Studio

Open `index.html` in a browser (double-click works). Click or press a key to start audio.

- Drag knobs up/down (Shift = fine), mouse wheel, double-click = default. Click/drag faders.
- Play: mouse on the keys, computer keys A W S E D F T G Y H U J K O L P (Z/X = octave), or any MIDI keyboard (Web MIDI).
- Presets: click the display (left part = previous, right = next), mouse wheel on it, or arrow keys.
- LOAD: pick one or more `.syx` files with 59-byte tone dumps; they're added after the factory tones.

Rebuild after engine or UI changes: `crates/symp-halcyon/studio/build.sh` (needs the `wasm32-unknown-unknown` target).
Geist font: SIL Open Font License 1.1 (Vercel).
