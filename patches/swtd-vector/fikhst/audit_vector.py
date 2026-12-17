"""Run from the patched FIKH-ST checkout after building the plugin and renderer."""
import re
from pathlib import Path

def check(ok, label):
    if not ok:
        raise SystemExit('FAIL ' + label)
    print('PASS ' + label)

for build, target in [('build','FkStData'),('build-render','FkStRenderData')]:
    manifest = (Path(build) / ('juce_binarydata_' + target) / 'JuceLibraryCode/BinaryData.h').read_text()
    keys = re.findall(r'extern const char\*\s+(\w+);', manifest)
    check(keys == ['FiraSansSemiBold_ttf','FiraSansBold_ttf','AnonymousProBold_ttf']
          and 'namedResourceListSize = 3;' in manifest, target + ' has exactly three font resources')

editor = Path('src/PluginEditor.cpp').read_text()
surface = Path('src/VectorSurface.h').read_text()
art = Path('src/Art.cpp').read_text()
hardware = Path('src/Render3D.cpp').read_text()
active = '\n'.join(p.read_text() for folder in ['src','swtd-remote'] for p in Path(folder).glob('*')
                   if p.suffix in ('.h','.cpp') and p.name not in ('Art.cpp','Render3D.cpp'))
check(not re.search(r'\.(?:png|jpe?g)\b|ImageCache|ImageFileFormat|setPixel(?:At|Colour)', active + Path('CMakeLists.txt').read_text(), re.I), 'editor and controls do not load raster artwork or write individual pixels')
check('fk_3d::toggle(' not in active and 'fk_3d::button(' not in active and 'fk_art::dent(' not in active, 'legacy part-demo painters and dent function are outside the active editor')
check('parseSVGPath' in editor and 'fillPath(mark' in editor, 'wordmark drawn as an SVG path')
check('vector_surface::panel(w, h, SCALE, true)' in art and 'vector_surface::panel(w, h, SCALE, false)' in art, 'both panel caches generated from gradients and vector lines')
check('roomReflection()' not in art and 'g.setGradientFill(room)' in art, 'glass reflections are vector gradients')
check('BitmapData' not in art.split('Image knobWear(')[1], 'wear, grain, reflections and button cap painters have no direct pixel operations')
check('vector_surface::dial' in hardware and 'vector_surface::lamp' in hardware and 'BitmapData' not in hardware.split('Image knob(')[1] + surface, 'knobs and LED lamps are vector draws into caches')
check(editor.count('BitmapData bd(') == 1 and 'BitmapData::readOnly' in editor and 'content(mg);' in editor, 'dot matrix only reads coverage generated from live glyphs and waveform paths')
zoom = Path('src/SectionZoom.h').read_text()
check('paintPart(zg, zd)' in zoom and 'g.drawImage(cache,' in zoom, 'zoom cache uses the component drawing callback')
