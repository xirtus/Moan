# SCHULTZ 0.7.12 native verification

The native comparison covers the first-run welcome card, Full, Rack, Faders, the bare panel and its shifted state. The capture utility creates an isolated temporary profile. After recording the welcome card, it marks that profile's welcome as seen to expose the instrument. Both binaries preserve normal first-run behavior.

All six inventory pairs matched byte for byte. The first launch has 90 components, each other capture has 87. Each includes 69 parameter-bound palette controls, six encoders and the unshifted and shifted IDs for 36 matrix cells. The inventory records hierarchy, types, labels, palette parameter IDs, bounds and visibility. In total it checks 525 component records and 216 matrix mappings across the six views. All captures use program 0 at 2000 pixels wide.

The upstream C engine harness passed 85 checks, including 36 held-note preset transitions. The seven upstream window-size and view tests passed in SWTD_NO_FIT=1 headless mode. The production plugin retains screen fitting. The processor, DSP, parameter data, remote and control event code are unchanged.

The VST3 and standalone targets use the same artwork. The plugin and renderer binary resource lists contain only the three fonts. The SVG maker's outline uses the source logo's original position and proportions. JUCE draws the slate coating, fader caps, encoders, keys and finish with paths and gradients. Four object checks cover the two rendering sources in both builds. Only runtime render caches remain in the editor.

Local builds reuse JUCE 8.0.9 module objects when the compiler options and SHA-256 of the preprocessed source agree, and recompile other units. The UI test uses the upstream test entry point linked to the identical shared renderer objects after comparing compilation commands. VERIFY.md gives the clean CMake build and test commands. This verification does not cover every zoom level or external host.
