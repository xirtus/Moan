"""Run from the patched SCHULTZ checkout after building the plugin and renderer."""
import re
from pathlib import Path

def check(ok, label):
    if not ok:
        raise SystemExit('FAIL ' + label)
    print('PASS ' + label)

for build, target in [('build','SZData'),('build-render','SZRenderData')]:
    manifest = (Path(build) / ('juce_binarydata_' + target) / 'JuceLibraryCode/BinaryData.h').read_text()
    keys = re.findall(r'extern const char\*\s+(\w+);', manifest)
    check(keys == ['FiraSansSemiBold_ttf','FiraSansBold_ttf','AnonymousProBold_ttf']
          and 'namedResourceListSize = 3;' in manifest, target + ' has exactly three font resources')
panel = Path('src/PluginEditor.cpp').read_text()
art = Path('src/Art.cpp').read_text()
active = '\n'.join(p.read_text() for folder in ['src','swtd-remote'] for p in Path(folder).glob('*')
                   if p.suffix in ('.h','.cpp'))
check(not re.search(r'\.(?:png|jpe?g)\b|ImageCache|ImageFileFormat', active + Path('CMakeLists.txt').read_text() + Path('tools/render/CMakeLists.txt').read_text(), re.I), 'editor and controls do not load raster artwork')
check(not re.search(r'BitmapData|(?:get|set)Pixel(?:At|Colour)', active), 'no direct pixel reads or writes in editor or material painters')
check('parseSVGPath' in panel and 'fillPath(mark' in panel, 'wordmark drawn as an SVG path')
check('sz_art::front(W, RACK_H)' in panel and 'sz_art::front(W, H - RACK_H)' in panel and 'g.setGradientFill(slate)' in art, 'both panel caches use the vector coat')
check('g.fillRoundedRectangle(top,3.f)' in art and 'g.setGradientFill(line)' in art and 'sz_art::cap(' in panel, 'fader caps and reference lines drawn by vectors')
check(all('sz_art::'+name+'(' in panel for name in ('grime','rubberKey','encoder')), 'finish, key and encoder caches populated by JUCE drawing functions')
