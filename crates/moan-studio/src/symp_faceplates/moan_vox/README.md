# MoanVox native 3D editor

The desktop editor renders the Moan-Vox studio mesh in Rust and WGSL through the host's wgpu device. The model data is compiled into the executable. Normal builds need no web server, JavaScript runtime, external assets or network access.

## Source data

The web reference is `pms-education/docs/pms-studio/moan-vox`. The source for the head and neck is MakeHuman hm08, released under CC0. See [MakeHuman.txt](MakeHuman.txt). The relief, quad topology, vertex normals, hair patches, lips, palate, throat, teeth, iris and eyes use the studio's original geometry. `head.wgsl` ports the orthographic camera transform, facial deformation, strand lighting, skin grid and internal materials from `head.js` and `identities.js`.

The embedded mesh file contains 30 independent gzip members with little-endian length prefixes. Each member contains a vertex count and index count followed by packed 40-byte vertices and 32-bit indices. The first four members are the tract, translucent anatomy, head and eyes. The remaining 26 members contain the hair cuts. Only the current cut and the four shared members are uploaded. A headless egui context uses a projected point cloud from the same data.

The studio's rig is sampled into a rest pose and five displacement fields for lip closure, rounding, tongue front, height and velum. Native controls drive those fields and the external jaw. This is an approximation of the browser's continuously recomputed 16-section articulation. The model reflects control targets, without audio analysis or recorded phrase animation.

## Voice and controls

The 37 designs comprise the eight bank portraits, twelve physical archetypes and seventeen ensemble singers. The eight portraits map to existing archetypes as in `legato.js`. The voice data comes from `vox/src/vocal.rs`. Selecting a singer applies breath, nasality, vibrato rate and depth and estimates the body mix and tension from tract length and Rd. The audio engine remains native Chimera. Its five vowel buttons use calibrated physical targets. The parameter IDs and ranges remain unchanged. Normalized oral controls now span their physical ranges, so previously saved patches can sound different. The project stores the sound parameters. The selected portrait and camera are editor state.

This editor does not include the Connected recording banks, lyric entry, browser style modes, phrase sequencing or recording. Audition and MIDI remain host functions.

## Reproduction

With Moan, pms-education and vox as sibling checkouts, run from the Moan root. Use a recent Node release with native ES modules for the optional asset compiler. The first export used Node v26.3.0. The exporter binds the hair script's otherwise unscoped curtain style to the current hairstyle.

```sh
root="$PWD"
(
  cd crates/moan-studio/src/symp_faceplates/moan_vox
  node export.mjs "$root/../pms-education/docs/pms-studio/moan-vox" "$root/../vox/src/vocal.rs"
)
cargo check -p moan-studio --bin moan
cargo test -p moan-symp --lib moan_vox_tests
MOAN_VOX_CAPTURE=/tmp cargo test -p moan-studio --bin moan moan_vox -- --include-ignored --nocapture
```

The last command needs a graphics adapter. It writes one PNG capture per design plus an isolated tract and the complete editor when the capture directory is set. Those files are test outputs only.
