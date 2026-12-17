# FIKH-ST

An experimental drone, bass and texture synthesizer by **swtdr34mz**: the FM-1 mod
[FIKH-S](https://github.com/swtdr34mz-afk/FIKH-S) as a plugin, with the very same sound core. 22 algorithms in three
banks (cluster scanning, wavetables, partials, combs, grains, a 0 Hz carrier, a dispersor, a shortwave radio,
weather, a morphing resonant body, fold bass, supersaw) run through FIELD (filter and shaper) and a VCA into a
stereo delay with a frequency shifter in its feedback, metallic (DUNGEON), diffuse (REFLEKTA) or chirping
(DISPERSOR), and then an ambient reverb with five modes (DREAM, DARK, RISE, LIGHT, RAIN). Eight snapshots, DICE,
HOLD, FREEZE. The concept follows the Forge TME VHIKK X; the panel, with its own layout, is an 80s night-drive
dashboard.
VST3 for Windows, VST3 / AU / Standalone for the Mac, VST3 / LV2 / Standalone for Linux.

![FIKH-ST](docs/panel.png)

Unofficial: not by Forge TME or Walrus Audio. No code, sound or artwork of theirs is in it.

## Download

[Releases](https://github.com/swtdr34mz-afk/FIKH-ST/releases) → the newest → **FIKHST-<version>-Windows.zip**,
**FIKHST-<version>-macOS.zip** or **FIKHST-<version>-Linux.tar.gz**.

## Installieren

- **Windows:** Zip entpacken, den Ordner `FIKH-ST.vst3` nach `C:\Program Files\Common Files\VST3\` kopieren, in der
  DAW die Plugins neu einlesen. Hersteller: swtdr34mz.
- **Mac:** Zip entpacken. `FIKH-ST.vst3` nach `~/Library/Audio/Plug-Ins/VST3/`, `FIKH-ST.component` nach
  `~/Library/Audio/Plug-Ins/Components/` (Logic, Ableton als AU). Beim ersten Start meldet macOS ggf., dass der
  Entwickler nicht verifiziert ist: Systemeinstellungen → Datenschutz & Sicherheit → *Trotzdem öffnen*.
- **Linux:** `tar xzf FIKHST-Linux.tar.gz`; `FIKH-ST.vst3` nach `~/.vst3/`, `FIKH-ST.lv2` nach `~/.lv2/` (Bitwig,
  Reaper, Ardour). `FIKH-ST` ist die Standalone-App (JACK oder ALSA).

## Bedienung

- **Regler:** ziehen (Shift: fein), Doppelklick: der Startwert des Algorithmus, Mausrad. **Rechtsklick:** das Menü der
  DAW für diesen Parameter (MIDI Learn, Automation …). Das gilt auch für die Kippschalter, HOLD, FREEZE und die
  Hall-Modi.
- **Tooltips:** mit der Maus über einem Regler stehen bleiben: sein Name und eine Zeile, was er tut. Das **?** öffnet das Handbuch und schaltet die Tooltips aus und wieder an (für alle swtdr34mz-Plugins).
- **Algorithmus:** die zwei Kippschalter wie am Modul (oben/oben = 1 … unten/unten = 9), die drei Lampen dazwischen
  sind die Bank (anklicken wechselt). BANK 3 liegt auf den Plätzen 5, 6, 8, 9. Oder: aufs Display klicken (Liste),
  am Display scrollen, oder in der DAW die Programme 01–22. Jeder Algorithmus behält seine eigenen Reglerstellungen
  (wie am FM-1); **TIME GLOBAL**: ein TIME für alle.
- **SEED** (links, das rote Fenster zeigt den Wurf #000–#127) und **SCAN** (rechts, die Streifen) wie am Modul.
- **HOLD:** der VCA bleibt offen, ein Drone; die Tasten ändern nur noch die Tonhöhe. **FREEZE:** Prozessor und Hall
  halten, was sie haben, endlos. **DICE:** neuer SEED und SCAN; mit Shift (oder Rechtsklick) dazu MORPH, FUSE, FORM,
  TIME. **INIT:** der Algorithmus zurück, wie er anfängt.
- **Snapshots:** STORE, dann eine Nummer (oder Shift + Nummer) legt den ganzen Klang ab; eine Nummer holt ihn. Sie
  werden mit dem Projekt gespeichert.
- **LFOs** (unten, LFO 1–4): jeder auf jeden Regler. Aufs kleine Display klicken (oder darauf scrollen) wählt das
  Ziel, Rechtsklick: MIDI Learn. RATE 0,02–20 Hz oder mit SYNC im Takt der DAW (16 Takte bis 1/32, auch Triolen),
  DEPTH in beide Richtungen, SHAPE: SINE, TRIANGLE, SAW, RAMP, SQUARE, S&H, DRIFT (Shift-Klick: zurück). Ein
  modulierter Regler zeigt mit einer orangen Lampe auf seinem Ring, wo der Wert gerade steht.
- **MIDI:** Noten auf allen Kanälen (mono, die letzte gewinnt), Pitch Bend ±2, Mod-Rad schiebt MORPH von der
  Reglerstellung nach oben, CC 74 schiebt FIELD um die Reglerstellung herum (der Regler bleibt frei).
- Das Fenster lässt sich an der Ecke größer und kleiner ziehen; die Größe bleibt mit dem Projekt.

## Phone remote

**PHONE** (in the header, between the scanner bar and the plaque): switch it on and scan the QR code with your phone (same Wi-Fi). The phone gets the sixteen knobs of HOME, FX, FIELD and EDIT, the reverb (mix, decay, X, filter), HOLD, FREEZE, ALL OFF and the algorithms (< >).
Nothing to install; *New link* makes old codes stop working. Windows may ask once about network access: allow it for
private networks.
**EDIT** on the phone makes it your own page: hide controls, add any other control of the plugin, move and rename them, pick knob / fader / list and make your own tabs (saved on this computer; **DEFAULT** brings the original back).

## Bauen

```
cmake -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build --config Release
```

JUCE 8 kommt dabei von GitHub. Die Klang-Engine ist der C-Code der FM-1-Mod (`dsp/`), unverändert bis auf das, was ein
Plugin braucht: stufenlose Parameter und einen eigenen Zustand je Instanz (`src/Engine.cpp`). Sie rechnet mit
44,1 kHz wie das FM-1; bei anderen Abtastraten wird umgerechnet. Tests: `tests/engine_test.cpp`, `tools/render/`.

## Licence

MPL-2.0. See [CREDITS.md](CREDITS.md).
