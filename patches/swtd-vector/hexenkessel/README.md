# SYMP Banana · HEXENKESSEL 0.7.5 vector renderer

[Upstream d26274d](https://github.com/swtdr34mz-afk/HEXENKESSEL/tree/d26274d38dcdde639ec9ee830be31a80f852d12e) draws the instrument procedurally. The bundled Fira Sans Bold and SemiBold fonts remain in use. The repository's docs/panel.png shows a different panel revision and is never loaded into the instrument.

The faceplate now reads **SYMP Banana**. The original maker mark was removed from the panel. Upstream attribution remains below. The factory program 01 HEXENKESSEL, KESSEL voice, plug-in IDs, bundle identity and host-facing parameter names remain unchanged. The local app bundle is labeled SYMP Banana.app in Finder.

The artwork uses JUCE paths, gradients, type and geometry. The editor rasterizes these into its density and zoom caches. No PNG or JPEG is loaded, and there are no per-pixel artwork loops. The only embedded assets are fonts. Render.cpp draws the new surfaces. Panel.cpp removes an ink wear filter from the background pass. Layout, labels, controls, hit tests, parameter mappings, processor and DSP remain upstream. Studio uses its original vector renderer.

## Verified control inventory

The captures show the actual editor, kit 01 HEXENKESSEL, at 1496 × 771. The desktop constrained a 2× size request to this viewport. The test probe used that exact viewport. Every before/after TSV pair in audit/ matched byte for byte. Each view has 145 runtime records including the root, hidden components and overlays. Panel includes 60 visible parameter knobs, 11 switches, a Data encoder, 22 function and bar buttons, 19 keys and nine headers. SHIFT rebinds ten Level knobs to Pan. Studio has 66 custom-drawn parameter slots across ten tracks, including 58 on the main strips and eight accessible via MORE. The audit lists these model records separately, along with ten custom toolbar regions. Testing covered those views and bindings. It did not exhaustively test every kit or gesture.

The catalog image in audit/catalog-0.1.0.png is the original 1400 × 656 docs/panel.png from commit 64d0814cb7eefb3f9c11550bee0f724ebaa871e8. In that version there were 57 table knobs and a separate Volume knob. The newer upstream layout moves Level controls into their own lower strip, moves Volume into Master and adds Hi-hat Pitch and DJ Filter. The panel-model.tsv file lists all symbols side by side.

## Reproduction on Apple Silicon

Run from the directory containing the patch with Git, CMake, Ninja and the macOS developer tools available.

```sh
set -eu
patch_dir="$PWD"
git clone https://github.com/swtdr34mz-afk/HEXENKESSEL.git source
git clone --branch 8.0.9 --depth 1 https://github.com/juce-framework/JUCE.git JUCE
test "$(git -C JUCE rev-parse HEAD)" = f72bad64d29715216226685810c5196bd0d79d77
cd source
git checkout --detach d26274d38dcdde639ec9ee830be31a80f852d12e
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release -DHEXENKESSEL_JUCE_DIR="$patch_dir/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64 -DHEXENKESSEL_SNAPSHOT=ON
cmake --build build --target HexenkesselShot -j 4
build/HexenkesselShot_artefacts/Release/HexenkesselShot "$patch_dir/before.png" 2
git apply --check "$patch_dir/symp-banana.patch"
git apply "$patch_dir/symp-banana.patch"
git diff --check
git diff --exit-code -- . ':!src/ui/Render.cpp' ':!src/ui/Panel.cpp'
cmake --build build --target HexenkesselShot Hexenkessel_Standalone -j 4
build/HexenkesselShot_artefacts/Release/HexenkesselShot "$patch_dir/after.png" 2
cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release
cmake --build build-tests --target engine_tests -j 2
build-tests/engine_tests
app=build/Hexenkessel_artefacts/Release/Standalone/HEXENKESSEL.app
codesign --force --sign - "$app"
ditto "$app" "$patch_dir/SYMP Banana.app"
codesign --verify --deep --strict --verbose=2 "$patch_dir/SYMP Banana.app"
```

The app is generated at build/Hexenkessel_artefacts/Release/Standalone/HEXENKESSEL.app. No plugin installation is needed. This arm64 build is ad hoc signed for local testing and has not been notarized. The upstream deployment target of macOS 10.13 generated libc++ support warnings on this SDK. Older macOS versions were not tested.

## Repeating the test-only audit

In a separate checkout at the same revision, append an include of the absolute path to audit/inventory.cmake to the end of CMakeLists.txt. Configure as above. Build the HexInventory target before applying the patch and save build/HexInventory_artefacts/Release/HexInventory as the baseline binary. Rebuild this target after applying the patch. Run `sh /absolute/path/to/audit/compare.sh /absolute/path/to/baseline /absolute/path/to/rebuilt`, followed by `python3 /absolute/path/to/audit/model.py` from the checkout. Use a desktop with sufficient room for 1496 × 771. The probe renders offscreen before walking the tree. The supplied captures and audits used compiled JUCE 8.0.9 modules and the instrument’s shared code to avoid compiling the framework twice.

## Source notices

* HEXENKESSEL source and modified Render.cpp and Panel.cpp — MPL-2.0, copyright 2026 swtdr34mz. See LICENSE.
* Fira Sans — SIL OFL 1.1. See OFL-FiraSans.txt.
* Project Nayuki QR code generator — MIT. See QR-NOTICE.md.
* JUCE 8.0.9 — AGPLv3 or commercial terms. See JUCE-LICENSE.md. This local build is for evaluation. Distribution rights have not been assessed.
