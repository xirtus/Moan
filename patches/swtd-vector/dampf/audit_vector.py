"""Run in the patched DAMPF checkout after compiling both targets."""
import re
from pathlib import Path

def check(value, label):
    if not value:
        raise SystemExit('FAIL ' + label)
    print('PASS ' + label)

for build,name in [('build','DPData'),('build-render','DPRenderData')]:
    manifest = (Path(build) / ('juce_binarydata_' + name) / 'JuceLibraryCode/BinaryData.h').read_text()
    keys = re.findall(r'extern const char\*\s+(\w+);', manifest)
    check(keys == ['DejaVuSansCondensed_ttf','DejaVuSansCondensedBold_ttf']
          and 'namedResourceListSize = 2;' in manifest, name + ' has exactly two font resources')
editor = Path('src/PluginEditor.cpp').read_text()
surface = Path('src/VectorSurface.h').read_text()
active = '\n'.join(p.read_text() for folder in ['src','swtd-drag','swtd-remote'] for p in Path(folder).glob('*')
       if p.suffix in ('.h','.cpp') and p.stem not in ('Art','Metal'))
check(not re.search(r'\.(?:png|jpe?g)\b|ImageCache|ImageFileFormat|BitmapData|setPixel(?:At|Colour)', active + Path('CMakeLists.txt').read_text(), re.I), 'no imported raster art or direct pixel writes in editor or controls')
check(not re.search(r'\b(?:groundMetal|powderCoat|woodCheek|buttonCap|faderCap)\s*\(|dp_art::knob\s*\(|dp_metal::', active),
      'no legacy bitmap painter calls')
art = Path('src/Art.cpp').read_text()
for fn in ('scratches', 'screw', 'staple', 'led', 'jack', 'plug'):
    code = art.split('void '+fn+'(',1)[1].split('\n}',1)[0]
    check(not re.search(r'Image|BitmapData|setPixel',code),fn + ' uses drawing primitives')
check('Image' not in surface and 'paintBackground(bg);' in editor and re.findall(r'\.drawImage\(([^,]+),',editor) == ['*backgroundCache'],
      'the sole image draw in PluginEditor.cpp is the generated panel cache')
zoom = Path('src/SectionZoom.h').read_text()
check('paintPart(zg, zd)' in zoom and 'g.drawImage(cache,' in zoom, 'zoom cache populated by drawing callback')
check('letters.addLineOfText(F.heavy(46.0f), "DFEM"' in editor and 'SYMP DFEM' not in editor and '114, 1034, 157, 39' in editor, 'DFEM appears alone on the original name plate with PHONE clearance')
