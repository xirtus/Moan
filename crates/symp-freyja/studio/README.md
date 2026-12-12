# SYMP Freyja studio

Browser studio for SYMP Freyja (FJ-3), the faithful Rust port of Odin 2. The engine runs as
WebAssembly (`freyja_rt.wasm`, built from `../web`) inside an AudioWorklet (`worklet.js`); a second
instance on the main thread only answers the panel's questions (patch contents, wavetable shapes).

- `./build.sh` rebuilds the wasm; then serve this folder (`python3 -m http.server -d .`) and open it.
- Play with the on-screen keys, the computer keyboard (Z row and Q row), or any Web MIDI keyboard
  (mod wheel, sustain, bend, aftertouch). Click the display to browse the 260 factory patches; drop
  or load any `.odin` file.
- Pages: PLAY is the overview; OSC, FILTER, MOD, ENV, ARP and FX below it hold every Odin control.
  Scroll over empty panel, swipe, press Up/Down, or click the names on the left walnut cheek.
- Knobs: drag, scroll, arrow keys; double-click resets; Shift for fine control. Drag a mod cable up or
  down to change its amount, double-click it to unplug.

GPL-3.0-or-later. Odin 2 (c) TheWaveWarden; factory patches from the Odin 2 soundbank.
Geist font (c) Vercel, SIL Open Font License.
