"""Run in the patched BA-55 root after building the plugin and ba_render."""
from pathlib import Path
import re

def require(ok, what):
    if not ok:
        raise SystemExit('FAIL ' + what)
    print('PASS ' + what)

for name in ('BAData', 'BAToolData'):
    data = (Path('build') / ('juce_binarydata_' + name) / 'JuceLibraryCode/BinaryData.h').read_text()
    keys = re.findall(r'extern const char\*\s+(\w+);', data)
    require(keys == ['MichromaRegular_ttf', 'FiraSansSemiBold_ttf', 'MonotonRegular_ttf']
            and 'namedResourceListSize = 3;' in data, name + ' has exactly three font resources')

files = {p.name: p.read_text() for p in Path('src').glob('*') if p.suffix in ('.h', '.cpp')}
active = '\n'.join(v for k,v in files.items() if k not in ('Art.cpp','Art.h','Toggle.cpp','Toggle.h'))
require(not re.search(r'\.(?:png|jpe?g)\b|ImageCache|ImageFileFormat|BitmapData|setPixel(?:At|Colour)', active + Path('CMakeLists.txt').read_text(), re.I),
        'no imported raster artwork or direct pixel writes in editor, studio or controls')
require(not re.search(r'\b(?:groundMetal|powderCoat|woodCheek|buttonCap|faderCap|brushedFace|powderFace|renderToggle|makeCoatTile)\s*\(|fb_art::knob\s*\(', active),
        'no legacy bitmap painter calls')
art = files['Art.cpp']
for fn in ('scratches', 'screw', 'toggleMount', 'toggleBat'):
    code = art.split('void '+fn+'(', 1)[1].split('\n}',1)[0]
    require(not re.search(r'Image|BitmapData|setPixel',code), fn + ' uses drawing primitives')
editor = files['PluginEditor.cpp']
require('parseSVGPath' in editor and 'g.fillPath(mark' in editor, 'wordmark drawn from SVG vector path')
require(re.findall(r'\.drawImage\(([^,]+),',editor)==['im','*backgroundCache']
        and 'gg.fillPath(p,' in editor and 'paintBackground(bg, *data)' in editor,
        'editor image draws limited to glyph path blur and generated panel cache')
require('drawImage' not in files['Studio.cpp'] and 'juce::Image' not in files['Studio.cpp'],
        'Studio has no imported image or image draw')
require('paintPart(zg, zd)' in files['SectionZoom.h'] and 'g.drawImage(cache,' in files['SectionZoom.h'],
        'section zoom helper cache is populated by the drawing callback')
