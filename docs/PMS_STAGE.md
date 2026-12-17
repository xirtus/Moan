# PMS Studio in Moan

Scan the 100-program PMS Suite CLAP and select an internal instrument track. In the inspector choose **Hosted Instrument → PMS instruments**, then a family and instrument. Reopen the panel with **PMS Studio · Acoustic space**.

- Click or slide across the instrument to play its range. Vertical position sets velocity.
- Drag the source left or right to pan the track. Depth adjusts the model's distance or room control, falling back to Suite Room. The labels show which parameters are active.
- Drag the microphone to adjust the available model mic control. **Mic gain** denotes a track fader adjustment for models without a matching control.
- Choose Easy, All or a group to edit model controls. Program changes clear the previous model's overrides. Project files save the selected instrument, normalized overrides, track pan and fader.

This panel renders one source for the selected track. It uses the Klank perspective projection and original Studio SVG paths. It does not implement the web ensemble hall, animated playing mechanics or SVG filter effects. The room uses the instrument's existing audio controls.

## Refresh the checked-in artwork and controls

Run from Moan with a sibling pms-education checkout. The controls tool checks two input levels against direct engine readback for each NRPN. The import checks instrument order, names, playable ranges, parameter IDs and NRPN indexes against the Studio schema. The compressed SVG files contain vector paths.

```sh
cargo build --manifest-path ../pms-education/Cargo.toml --lib
rustc --edition=2021 scripts/pms-stage-controls.rs --extern pms_education=../pms-education/target/debug/libpms_education.rlib -o /tmp/pms-stage-model
/tmp/pms-stage-model >/tmp/pms-stage-model.tsv
python3 scripts/pms-stage-art.py ../pms-education /tmp/pms-stage-model.tsv
```

The source files live in `pms-education/docs/pms-studio/` under `svg_plates/`, `schema.json` and `klank-room.js`. The native adapter sends model controls as MIDI CC 99, 98, 6 and 38. Suite macros use the CLAP parameters directly. Initializing an instrument includes one silent block on the setup thread so that model construction, especially for drum kits, stays off the CoreAudio callback stack.

## Verify locally on macOS

```sh
export PMS_CLAP_PATH="$HOME/Library/Audio/Plug-Ins/CLAP/PMS.clap"
cargo test -p moan-studio --bin moan -- pms_routing::stage symp_faceplates::svg_art::clip --include-ignored --test-threads=1 --nocapture
cargo build -p moan-studio --bin moan
MOAN_PMS_STAGE='Solo Violin' target/debug/moan --screenshot /tmp/pms-violin.png
MOAN_PMS_STAGE='Studio Maple Kit' target/debug/moan --screenshot /tmp/pms-kit.png
```

The capture helper needs the installed instrument in Moan's scanned catalog. It adds a temporary instrument track only when both the environment variable and screenshot option are present.
