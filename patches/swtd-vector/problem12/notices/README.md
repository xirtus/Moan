# PROBLEM 12

A 12-voice bi-timbral hybrid polysynth in the spirit of the **Prophet 12**, with a panel of its own, as a **VST3** for Windows,
the Mac and Linux, an **AU** for the Mac, an **LV2** and a standalone app for Linux and the Mac, and a plugin for
**Akai MPC** hardware. By **swtdr34mz**.

Unofficial: not made, endorsed or supported by Sequential. "Prophet" is Sequential's trademark; it is named here only
to say what this plugin is inspired by.

## Download

[Releases](https://github.com/swtdr34mz-afk/PROBLEM-12/releases): `PROBLEM12-Windows.zip`, `PROBLEM12-macOS.tar.gz`
(or `.zip`), `PROBLEM12-Linux.tar.gz`, `PROBLEM12-MPC.zip`.

## Installieren (kurz auf Deutsch)

**Windows (Cubase, FL Studio, ...):**
1. Zip entpacken.
2. Den Ordner `PROBLEM 12.vst3` nach `C:\Program Files\Common Files\VST3\` kopieren.
3. DAW starten (Cubase: *Studio → VST-PlugIn-Manager → Aktualisieren*). PROBLEM 12 steht unter den Instrumenten,
   Hersteller swtdr34mz.

**Mac (Ableton, Logic, ...):** Am besten die `.tar.gz` nehmen (Doppelklick entpackt sie). `PROBLEM 12.vst3` nach
`~/Library/Audio/Plug-Ins/VST3/`, `PROBLEM 12.component` nach `~/Library/Audio/Plug-Ins/Components/`. Dann einmal im
Terminal:
```
xattr -cr ~/Library/Audio/Plug-Ins/VST3/"PROBLEM 12.vst3" ~/Library/Audio/Plug-Ins/Components/"PROBLEM 12.component"
```
Die Plugins laufen auf Apple Silicon und Intel-Macs (eine Datei für beide).

**Linux (Bitwig, Reaper, Ardour, ...):** Die `.tar.gz` entpacken. `PROBLEM 12.vst3` nach `~/.vst3/` kopieren,
`PROBLEM 12.lv2` nach `~/.lv2/`. Die App `PROBLEM 12` startet auch ohne DAW. 64 Bit, gebaut auf Ubuntu 22.04.

**MPC:** siehe [mpc/plugin/README.md](mpc/plugin/README.md).

## Bedienung (kurz auf Deutsch)

Ein Panel, alles mit eigenem Poti oder Fader: alle vier Oszillatoren und alle vier Delays als Reihen, die drei
Hüllkurven als Fader, Master, Arpeggiator, Character, Filter, Feedback. LFO 1-4, Envelope 3/4 und der Mod-Slot werden
per Taster (bzw. SLOT-Knopf) gewählt. Das Display zeigt das Programm und, was du zuletzt angefasst hast, mit Wert;
Klick auf den Programmnamen öffnet die Programme. Ziehen hoch/runter (SHIFT: fein), Mausrad, Doppelklick setzt zurück;
Klick auf einen Knopf mit Auswahl (Shape, Destination, Source …) öffnet die Liste. Klick auf einen Sektionsnamen zoomt
die Sektion. **Rechtsklick** auf jeden Regler: das Menü der DAW (MIDI Learn, Automation).

WRITE speichert eigene Sounds (`Dokumente/PROBLEM 12/Programs/`). Im WRITE-Fenster: **Import...** holt Programme
(`.problem12` oder ein ZIP davon).

- **Tooltips:** mit der Maus über einem Regler stehen bleiben: sein Name und eine Zeile, was er tut. Das **?** öffnet das Handbuch und schaltet die Tooltips aus und wieder an (für alle swtdr34mz-Plugins).

**PHONE** (oben rechts): Handy-Fernbedienung über WLAN. Einschalten, QR-Code mit der Handy-Kamera scannen – das Handy
zeigt große Regler für Filter, Hüllkurven und Character, Arp / Unison / Glide, Hold, Panic und die Programme. Nichts zu
installieren, Handy und Computer nur im selben WLAN. Jede PROBLEM-12-Instanz hat ihren eigenen Code; „New link" macht
alte Codes ungültig. Windows fragt beim ersten Einschalten evtl. nach Netzwerkzugriff – für private Netzwerke erlauben.
Mit EDIT auf dem Handy stellst du dir die Seite selbst zusammen: Regler ausblenden, jeden anderen Regler des Plugins dazuholen, verschieben, umbenennen, Knopf/Fader/Liste wählen und eigene Tabs anlegen. DEFAULT holt die ursprüngliche Seite zurück.

MIDI: CC 1 Modwheel, CC 2 Breath, CC 4 Fuß, CC 11 Expression, CC 16/17 Touch-Slider 1/2 Position, CC 18/19 Slider-Druck,
CC 64 Sustain, **CC 74 verschiebt den Cutoff um die Knopfstellung** (64 = genau die Knopfstellung), Aftertouch,
Pitchbend (Bereich je Layer auf der GLIDE-Seite).

## What it has

- **12 voices** (or 6 to save CPU), shared by the two layers: SINGLE gives all to A, **STACK A+B** and **SPLIT A|B**
  six to each.
- Per voice, as the Prophet 12's signal runs:
  - **four oscillators**: SAWTOOTH (SHAPE MOD: its symmetry, or a second fall), PULSE (width), TRIANGLE (its width),
    SINE (an octave added, or clipped), twelve **wavetables** (Tines, Mellow, Church, Muted, Nasal, Boing, Gothic, Ahhh,
    Shrill, Ohhhh, Buzzzz, Meh: PROBLEM 12's own) morphing toward WAVE LEFT / WAVE RIGHT, RED / WHITE / VIOLET noise.
    Band-limited tables at every pitch; a synced saw, pulse or triangle runs as straight pieces with every corner
    smoothed (no aliasing from the sync). In the ring (2 modulates 1, 3 → 2, 4 → 3, 1 → 4): **FM** (exponential, or
    linear as a DX's), **AM**, hard **SYNC**. A sine **sub octave** under oscillator 1, **SLOP**, glide per oscillator,
    KEY FOLLOW and WAVE RESET each.
  - **CHARACTER**: GIRTH (a low shelf that thickens), AIR (a high shelf with sheen), HACK (fewer bits), DECIMATION (a
    lower rate), DRIVE (tape saturation).
  - **FEEDBACK**: the voice's output back into the character section through a delay tuned to the key (TUNING C 0 to
    C 4), -127 to 127.
  - a **Curtis-style low-pass** (4-pole, self-oscillating, or 2-pole), a 2-pole resonant **high-pass**, the VCA.
  - **four delays** per voice: time (0.96 ms to 1 s, or a note value), amount, feedback, a low- or high-pass in the
    feedback, a place in the stereo field: echoes, chorus, flanger, small rooms.
  - The oscillators, character, feedback loop and filters run at twice the rate (QUALITY HIGH) or at it (ECO).
- **Four envelopes** (LPF, VCA, 3, 4; DADSR, each with REPEAT), **four LFOs** (eight shapes, phase, slew, sync, wave
  reset), **sixteen mod slots** of 27 sources and 98 destinations; an oscillator as a source modulates pitch, level,
  shape, the filters and the VCA at audio rate.
- Per layer: **DISTORTION**, unison (one voice or all, detune, key assign), glide (four modes), bend ranges, the
  **arpeggiator** (up, down, up+down, assign, random; 1-3 octaves, repeats, swing, auto latch), layer volume.
- **20 factory programs**, and your own (WRITE; share them with Folder and Import in the WRITE window).

## Build

```
cmake -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build --config Release
```
JUCE 8 comes from GitHub (or `-DP12_JUCE_DIR=/path/to/JUCE`). The engine's tests: `cmake -S tests -B build-tests &&
cmake --build build-tests && build-tests/engine_tests`. The MPC plugin: `python3 mpc/build.py --sdk <mpc-plugin-builder-sdk>`.

## Licence

MPL-2.0. Fonts: Fira Sans and Anonymous Pro, SIL Open Font License.
