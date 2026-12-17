# DAMPF

A percussion synthesizer by **swtdr34mz**, in the spirit of the Moog DFAM and the Behringer EDGE – and a monster
sleeping in it. Without the green **FRANKENSTEIN** button it is the classic: two VCOs, a ladder filter, a VCA, the
8-step sequencer with PITCH and VELOCITY per step, and a patchbay. Press it, and the monster wakes: four layers,
32 steps, locks, a body resonator, the BOLT and cables that do more than carry a voltage.
VST3 for Windows, VST3 / AU for the Mac, VST3 / LV2 for Linux.

![DAMPF](docs/panel.png)

## Download

[Releases](https://github.com/swtdr34mz-afk/DAMPF/releases) → the newest → **DAMPF-…-Windows.zip**,
**DAMPF-…-macOS.zip** or **DAMPF-…-Linux.tar.gz**.

## Installieren

- **Windows:** Zip entpacken, den Ordner `DAMPF.vst3` nach `C:\Program Files\Common Files\VST3\` kopieren, in der DAW
  die Plugins neu einlesen. Hersteller: swtdr34mz.
- **Mac:** Zip entpacken. `DAMPF.vst3` nach `~/Library/Audio/Plug-Ins/VST3/`, `DAMPF.component` nach
  `~/Library/Audio/Plug-Ins/Components/`. Meldet macOS beim ersten Start einen nicht verifizierten Entwickler:
  Systemeinstellungen → Datenschutz & Sicherheit → *Trotzdem öffnen*.
- **Linux:** `tar xzf DAMPF-…-Linux.tar.gz`; `DAMPF.vst3` nach `~/.vst3/`, `DAMPF.lv2` nach `~/.lv2/`. `DAMPF` ist die
  Standalone-App (JACK oder ALSA).

## Der Klassiker (das Monster schläft)

- **VCO:** VCO DECAY (die Tonhöhen-Hüllkurve), VCO 1/2 EG AMOUNT (wie weit sie die Tonhöhe schiebt, auch negativ),
  FREQUENCY, 1-2 FM AMOUNT, die Schalter WAVE (Dreieck/Rechteck), HARD SYNC und SEQ PITCH MOD (die PITCH-Regler der
  Steps auf VCO 1&2, aus oder nur VCO 2).
- **MIXER:** VCO 1, VCO 2, NOISE / EXT. Der Schalter NOISE / EXT nimmt statt des Rauschens den Audio-Eingang des
  Plugins (in der DAW ein Signal in DAMPFs Eingang/Sidechain schicken).
- **FILTER:** CUTOFF, RESONANCE, VCF EG AMOUNT, VCF DECAY, NOISE / VCF MOD, VCF MODE (Tief- oder Hochpass).
- **VCA:** VCA DECAY, VCA EG ATTACK (schnell/langsam), VOLUME.
- **CLOCK:** TEMPO, TRIGGER (spielt den aktuellen Step), RUN / STOP, ADVANCE (ein Step weiter). SYNC: **DAW SYNC**
  läuft mit der DAW (steht sie, mit RUN auf eigenem Takt), **FREE RUN** nur mit RUN, **TRIGGER** nur über MIDI-Noten.
  STEP: die Länge eines Steps (1/4 … 1/32, Triolen).
- **SEQUENCER:** pro Step PITCH und VELOCITY. Velocity 0 ist eine Pause.
- **PATCHBAY:** von einer Buchse zur anderen ziehen. Ein Kabel aus einem Eingang ziehen und ins Leere loslassen
  entfernt es; Doppelklick auf eine Buchse zieht ihre Kabel; Rechtsklick zeigt das Menü (Farbe, herausziehen …).
  Ein Kabel in ADV/CLOCK taktet den Sequencer statt der Clock (z. B. VCO 2 sehr langsam).

## FRANKENSTEIN (das Monster wach)

- **LAYERS I–IV:** vier komplette Stimmen. Die Taste wählt, welche das Panel zeigt (Regler, Steps, Kabel). LEVEL, PAN,
  LENGTH (1–32 Steps, jede Spur ihre eigene: Polymetrik), SCALE (der Quantizer).
- **STEP / PAGE:** die STEP-Tasten wählen einen Step, PAGE die Steps 1–8 … 25–32. **CHANCE**, **RATCHET**, **TIMING**
  gelten für den gewählten Step (Rechtsklick: für alle). **LOCK** an: was du jetzt an der Stimme drehst, gilt nur für
  diesen Step (grüner Ring um den Regler, bis zu 4 Locks pro Step). Shift-Klick auf eine STEP-Taste löscht ihre Locks.
- **VOICE +:** FOLD (Wavefolder), FM TZ/EXP (Through-Zero-FM), LP-BP-HP (das Filter stufenlos), DRIVE.
- **BODY:** ein Resonator nach dem VCA – TYPE (Fell, Platte, Glocke, Röhre), MIX, TUNE, DECAY.
- **ENVELOPES:** EG 3 (eigene Hüllkurve, Buchse in der Patchbay), CURVE (punchy … exponentiell … linear, für alle),
  LOOP (eine Hüllkurve wird zum LFO).
- **PERFORM:** MORPH blendet die Steps von A (den Reglern) nach B; STORE B speichert die aktuellen Steps als B.
  MUTATE lässt die Tonhöhen wandern, CLEAR holt sie zurück. AGE: von sauber bis Dachbodenfund. MIDI OUT: jeder Schlag
  als Note (Kanal = Layer).
- **BOLT:** gedrückt halten – FM-Burst, Ratchets, kreischendes Filter, Tonhöhen-Chaos. Loslassen: sofort vorbei.
- **Lebendige Kabel:** Rechtsklick auf eine Buchse → Amount (auch negativ), Slew, Function (Thru, Rectify, Sample &
  Hold, Comparator). Mausrad auf einem Eingang ändert den Amount. Dazu die grün umrandeten Buchsen.

## Allgemein

- **Regler:** ziehen (Shift: fein), Doppelklick: Grundwert, Mausrad. **Rechtsklick:** das Menü der DAW (MIDI Learn,
  Automation …). CC 74 verschiebt den Cutoff um die Reglerstellung herum.
- **Tooltips:** mit der Maus über einem Regler stehen bleiben: sein Name und eine Zeile, was er tut. Das **?** öffnet das Handbuch und schaltet die Tooltips aus und wieder an (für alle swtdr34mz-Plugins).
- **Display:** ein Klick öffnet die Presets (Classic, Monster, deine eigenen) und *Save as …*
  (`Dokumente/DAMPF/Presets`).
- **MIDI:** Noten 36–39 (C1–D#1) spielen die Layer I–IV (im TRIGGER-Modus: ein Step weiter und spielen), alle anderen
  Noten spielen Layer I in der Tonhöhe (C3 = Step-Tonhöhe 0).
- **Ausgänge:** Main plus vier Layer-Ausgänge; in der DAW einschalten, dann geht der Layer dorthin statt auf Main.
- **Fenster:** an der Ecke ziehen (bleibt gespeichert); ein Klick auf einen Sektionsnamen zoomt die Sektion heran.

## Sequenz in die DAW ziehen (WAV / MIDI)

Neben PHONE sitzen zwei Tasten, **WAV** und **MIDI**. Anfassen und auf eine Spur ziehen (oder auf den Schreibtisch):
WAV ist die Sequenz, wie sie gerade klingt (Regler, Patch, Tempo; mit wachem Monster alle vier Layer, ein ganzer
Durchlauf ihrer Längen zusammen), nahtlos loopbar; MIDI sind ihre Schläge als Noten in ihrer Tonhöhe, jeder Layer auf
seinem Kanal. Jeder Drag ist eine neue Datei im Musik-Ordner unter DAMPF/Drags.

## Handy-Fernbedienung (PHONE)

**PHONE** (neben dem DAMPF-Schriftzug): einschalten, QR-Code mit der Handy-Kamera scannen – Handy und Computer im
selben WLAN. Das Handy zeigt RUN / STOP, TRIGGER, ADVANCE, PANIC, Tempo und Volume, das Monster (FRANKENSTEIN, BOLT
gehalten, MORPH als großer Fader, MUTATE, AGE), für jeden der vier Layer die wichtigsten Regler und die Presets (< >).
Nichts zu installieren; „New link" macht alte Codes ungültig.
Mit EDIT auf dem Handy stellst du dir die Seite selbst zusammen: Regler ausblenden, jeden anderen Regler des Plugins dazuholen, verschieben, umbenennen, Knopf/Fader/Liste wählen und eigene Tabs anlegen. DEFAULT holt die ursprüngliche Seite zurück.

## The engine

- `dsp/dampf.h` — the interface: one `dp_t` per instance (no globals).
- `dsp/dampf.c` — the layers, the clock, the patchbay, the monster.
- `dsp/params_data.c`, `dsp/params.c` — the parameters; `dsp/presets.c` — the presets.

Test it: `cd tests && mkdir -p out && cc -O2 -o demo demo.c ../dsp/*.c -lm && ./demo`

Unofficial and independent: DAMPF is its own instrument, not made, endorsed or supported by Moog, Behringer or any
other maker. Fonts: DejaVu Sans Condensed (see `fonts/LICENSE-DejaVu.txt`).

License: MPL-2.0.
