# DR34MLESS

An 8-voice dual-layer synthesizer by **swtdr34mz**, in a night-city chassis of its own: every voice two complete
synths, LAYER I and LAYER II - a VCO (pulse with its own PWM, saw, noise, a sine past the filters), a 12 dB high-pass
and low-pass in series, the IL/AL filter envelope (IL, AL, A, D, R), a VCA with its ADSR, velocity and pressure on
brilliance and level for each layer - then the master section (PITCH, DETUNE II, FEET, the SUB OSCILLATOR, BALANCE,
TOUCH RESPONSE, KEYBOARD CONTROL, GLIDE & SUSTAIN), the effects (ring modulator, chorus, tremolo) and SPACE, a long
dark hall.
VST3 for Windows, VST3 / AU for the Mac, VST3 / LV2 for Linux.

![DR34MLESS - the panel](docs/panel.png)

![DR34MLESS - STUDIO](docs/studio.png)

## Download

[Releases](https://github.com/swtdr34mz-afk/DR34MLESS/releases) → the newest → **DR34MLESS-Windows.zip**,
**DR34MLESS-macOS.zip** or **DR34MLESS-Linux.tar.gz**.

## Installieren

- **Windows:** Zip entpacken, den Ordner `DR34MLESS.vst3` nach `C:\Program Files\Common Files\VST3\` kopieren, in der
  DAW die Plugins neu einlesen. Hersteller: swtdr34mz.
- **Mac:** Zip entpacken. `DR34MLESS.vst3` nach `~/Library/Audio/Plug-Ins/VST3/`, `DR34MLESS.component` nach
  `~/Library/Audio/Plug-Ins/Components/` (Logic, Ableton als AU). Beim ersten Start meldet macOS ggf., dass der
  Entwickler nicht verifiziert ist: Systemeinstellungen → Datenschutz & Sicherheit → *Trotzdem öffnen*.
- **Linux:** `tar xzf DR34MLESS-Linux.tar.gz`; `DR34MLESS.vst3` nach `~/.vst3/`, `DR34MLESS.lv2` nach `~/.lv2/`
  (Bitwig, Reaper, Ardour). `DR34MLESS` ist die Standalone-App (JACK oder ALSA).

## Bedienung

Zwei Ansichten im selben Fenster:

- **PANEL** – das Instrument: oben die beiden Layer (VCO, VCF, VCA, TOUCH; Layer I bernstein, Layer II cyan),
  darunter links PROGRAM mit dem Display, VOLUME, PHONES, POWER und die Master-Reihe, ganz unten die Effekte
  (Ring-Modulator, Chorus, Tremolo, SPACE, die Druck-Quelle, Ribbon). Die Tasten unter dem Display: **NEXT / PREV**
  nächster / voriger Patch, **LIST** die Patch-Liste, **MENU** das Menü (Stimmen, Zeiten, Mod-Rad, Bend …),
  **WRITE** speichert, **INIT** lädt INIT. Ein Klick aufs Display: die Liste; Mausrad drüber: blättern.
  **STUDIO VIEW** (rechts unten) schaltet um.
- **STUDIO** – für die Maus: oben **LAYER I / LAYER II / I + II** (bei I + II bewegt jeder Regler beide Layer, ihr
  Abstand bleibt), die Filter als Kurve (Punkt H / L seitlich ziehen: Cutoff, hoch / runter: Resonanz; das gelbe Band
  zeigt, wohin die Hüllkurve den Filter nimmt), die Filter-Hüllkurve und die VCA-Hüllkurve zum Ziehen, die
  **Touch-Matrix** (Anschlag und Druck gegen Helligkeit, Lautstärke, Bend, LFO-Tempo, Vibrato, Wah), Sub-Oszillator,
  Glide; rechts die fünf großen Regler und die Effekte; unten das **RIBBON** (irgendwo anfassen und ziehen). **PANEL** schaltet zurück.
- **Druck (Aftertouch):** PRESSURE FROM: **CHANNEL** (Kanal-Aftertouch auf alle gehaltenen Noten), **LAST** (nur die
  neueste Note), **SWELL** (für Keyboards ohne Aftertouch: der Druck baut sich auf, je länger man die Taste hält –
  TIME und DEPTH einstellbar) oder **MPE**. Polyphoner Aftertouch wird immer erkannt.
- **Regler:** ziehen (Shift: fein), Doppelklick: Grundwert, Mausrad. **Rechtsklick:** das Menü der DAW für diesen
  Parameter (MIDI Learn, Automation …). **CC 74** verschiebt die Helligkeit um die Reglerstellung herum, ohne sie
  festzuhalten. Mod-Rad (Ziel im Menü), Pitchbend, Sustain (CC 64, mit der SUSTAIN-Zeit).
- **Tooltips:** mit der Maus über einem Regler stehen bleiben: sein Name und eine Zeile, was er tut. Das **?** öffnet das Handbuch und schaltet die Tooltips aus und wieder an (für alle swtdr34mz-Plugins).
- **Patches:** die Werks-Patches (die NIGHT-CITY-Klänge zuerst), eigene über WRITE nach Dokumente/DR34MLESS/Patches.

## Die NIGHT-CITY-Patches

NEON DUSK, HIGHRISE BRASS, RAIN BLUES, AFTERGLOW & Co. sind eigene Klänge, gebaut um das, wofür die großen
Zwei-Layer-Polysynths geliebt werden: die zwei Layer, der Bandpass aus HPF und LPF, die IL/AL-Hüllkurve, Anschlag und
vor allem Druck auf Helligkeit und Lautstärke, das Vibrato über den Druck, die Ribbon-Slides, ein langer dunkler Hall.
Am besten mit Aftertouch spielen (oder PRESSURE FROM: SWELL).

## Phone remote

**PHONE** (in the effects row, beside STUDIO VIEW; in the studio view: MENU > PHONE REMOTE): switch it on and scan the QR code with your phone (same Wi-Fi). The phone gets both layers' filters, envelopes and levels, the master section (mix I / II, brilliance, resonance, detune, LFO, portamento, volume), ring mod, chorus, tremolo, SPACE, ALL OFF and the presets (< >).
Nothing to install; *New link* makes old codes stop working. Windows may ask once about network access: allow it for
private networks.
**EDIT** on the phone makes it your own page: hide controls, add any other control of the plugin, move and rename them, pick knob / fader / list and make your own tabs (saved on this computer; **DEFAULT** brings the original back).

## Building

    cmake -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build --config Release

JUCE 8 comes from GitHub (or `-DDD_JUCE_DIR=/path/to/JUCE`). The engine (`dsp/`) is plain C; its tests:

    cd tests && mkdir -p out && cc -O2 -o demo demo.c ../dsp/[a-z]*.c -lm && ./demo

The factory patches are written in `tools/make_presets.py` (`python3 tools/make_presets.py > dsp/presets.c`;
`tools/calibrate.sh` evens out their levels).

Fonts: Barlow Condensed, Anonymous Pro (SIL Open Font License).
