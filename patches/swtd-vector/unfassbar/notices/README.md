# UNFASSBAR M

A wavetable synthesizer by **swtdr34mz**, after a German desktop wavetable synth of 2021 and the one of 1989 it
brought back: two wavetable oscillators that run the old way (**CLASSIC**: 8-bit waves, no anti-aliasing, the table
stepped wave by wave, the **ASIC bug**) or the new one (**MODERN**: band-limited, smoothly interpolated, hard sync
and ring modulation), an analogue-style 24 dB ladder low-pass with saturation, four envelopes (VCF and VCA ADSR, the
8-point loopable WAVE envelope, the 4-point loopable FREE envelope), two LFOs, glide, poly / mono / unison and an
arpeggiator with 16 patterns and a chord mode. 8 or 16 voices.
VST3 for Windows, VST3 / AU for the Mac, VST3 / LV2 / Standalone for Linux.

![UNFASSBAR M](docs/panel.jpg)

The 96 wavetables are this plugin's own (twelve families: RESO, PULSE, SYNC, VOX, ORGAN, METAL, FM, PD, FOLD,
DIGITAL, STACK, COMB), 61 waves each, plus triangle, square and sawtooth on waves 61, 62, 63.

## Download

[Releases](https://github.com/swtdr34mz-afk/UNFASSBAR-M/releases) → the newest → **UNFASSBAR-M-x.y.z-Windows.zip**,
**UNFASSBAR-M-x.y.z-macOS.zip** or **UNFASSBAR-M-x.y.z-Linux.tar.gz**.

## Installieren

- **Windows:** Zip entpacken, den Ordner `UNFASSBAR-M.vst3` nach `C:\Program Files\Common Files\VST3\` kopieren, in
  der DAW die Plugins neu einlesen. Hersteller: swtdr34mz.
- **Mac:** Zip entpacken. `UNFASSBAR-M.vst3` nach `~/Library/Audio/Plug-Ins/VST3/`, `UNFASSBAR-M.component` nach
  `~/Library/Audio/Plug-Ins/Components/` (Logic, Ableton als AU). Beim ersten Start meldet macOS ggf., dass der
  Entwickler nicht verifiziert ist: Systemeinstellungen → Datenschutz & Sicherheit → *Trotzdem öffnen*.
- **Linux:** `tar xzf UNFASSBAR-M-x.y.z-Linux.tar.gz`; `UNFASSBAR-M.vst3` nach `~/.vst3/`, `UNFASSBAR-M.lv2` nach
  `~/.lv2/` (Bitwig, Reaper, Ardour). `UNFASSBAR-M` ist die Standalone-App (JACK oder ALSA).

## Bedienung

Wie an der Hardware:

- **Wavetable-Knopf:** der schwarze Ring wählt die Wavetable, der rote Knopf darin die Startwelle (61–63: Dreieck,
  Rechteck, Sägezahn). **MODE** (Oszillator 1) schaltet CLASSIC / MODERN, **SYNC** (Oszillator 2) wirkt im MODERN-Modus.
- **Display:** die acht Mode-Tasten (ARP, LFO, ENV, OSC, WAVE, MIX, VCF, VCA) holen ihre Seiten ins Display, nochmal
  drücken: die nächste Seite; **PAGE** blättert, **EXIT** zurück zum Sound. Die vier Encoder darunter ändern die vier
  angezeigten Werte. Im Display sieht man die Wavetable mit der gerade gespielten Welle, die Hüllkurven, LFOs, die
  Filterkurve, das Arp-Pattern. Klick aufs Display: alle Sounds als Liste.
- **ENVELOPES:** SELECT (oder ein Klick auf eine LED) wählt, was die zwei Viererreihen steuern: VCF / VCA (ADSR),
  WAVE 1–4 bzw. 5–8 (Zeiten / Pegel der Wave-Hüllkurve) oder FREE.
- **Knöpfe:** ziehen (Shift: fein), Doppelklick: Grundwert, Mausrad. **Rechtsklick** auf Knopf, Encoder oder Taste:
  das Menü der DAW (MIDI Learn, Automation …). MIDI CC 74 verschiebt den Cutoff um die Knopfstellung herum.
- **Tooltips:** mit der Maus über einem Regler stehen bleiben: sein Name und eine Zeile, was er tut. Das **?** öffnet das Handbuch und schaltet die Tooltips aus und wieder an (für alle swtdr34mz-Plugins).
- **Section-Zoom:** Klick auf den Namen einer Sektion – sie wird so groß wie das Fenster erlaubt, scharf; X, ESC oder
  ein Klick daneben: zurück.
- **FADERS:** tauscht das Panel gegen eine Fader-Seite mit allen Parametern auf einmal (gleich groß), PANEL zurück.
- **SOUND:** der Encoder blättert die Sounds, STORE speichert eigene (Dokumente/UNFASSBAR M/Sounds), COMPARE
  vergleicht mit dem gespeicherten Sound, PANIC: alle Noten aus.
- Die Fenstergröße bleibt erhalten (mit dem Projekt und für das nächste Öffnen).

![Fader-Seite](docs/panel-faders.jpg)

## Phone remote

**PHONE** (in the header, left of the swtdr34mz plaque): switch it on and scan the QR code with your phone (same Wi-Fi). The phone gets both wavetables' start, envelope and modulation amounts, the analog and the digital filter, both envelopes, the mix as faders, the arpeggiator, glide, detune, LFO 1, ALL OFF and the programs (< >).
Nothing to install; *New link* makes old codes stop working. Windows may ask once about network access: allow it for
private networks.
**EDIT** on the phone makes it your own page: hide controls, add any other control of the plugin, move and rename them, pick knob / fader / list and make your own tabs (saved on this computer; **DEFAULT** brings the original back).

## Bauen

```
cmake -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build --config Release
```

JUCE 8 kommt von GitHub. Tests der Klangerzeugung: `cd tests && cc -O2 -o demo demo.c ../dsp/*.c -lm && ./demo`.
