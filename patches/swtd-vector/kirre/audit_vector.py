"""Run from the patched KIRRE checkout after building the plugin and renderer."""
import re
from pathlib import Path

def check(ok, label):
    if not ok:
        raise SystemExit('FAIL ' + label)
    print('PASS ' + label)

for build, target in [('build','KRData'),('build-render','KRRenderData')]:
    manifest = (Path(build) / ('juce_binarydata_' + target) / 'JuceLibraryCode/BinaryData.h').read_text()
    keys = re.findall(r'extern const char\*\s+(\w+);', manifest)
    check(keys == ['PoppinsMedium_ttf','PoppinsBold_ttf','BarlowCondensedSemiBold_ttf','AnonymousProBold_ttf']
          and 'namedResourceListSize = 4;' in manifest, target + ' has exactly four font resources')
panel = Path('src/PanelView.cpp').read_text()
art = Path('src/Art.cpp').read_text()
active = '\n'.join(p.read_text() for folder in ['src','swtd-remote'] for p in Path(folder).glob('*')
                   if p.suffix in ('.h','.cpp'))
check(not re.search(r'\.(?:png|jpe?g)\b|ImageCache|ImageFileFormat', active + Path('CMakeLists.txt').read_text() + Path('tools/render/CMakeLists.txt').read_text(), re.I), 'editor and controls do not load raster artwork')
check(not re.search(r'BitmapData|(?:get|set)Pixel(?:At|Colour)', active), 'no direct pixel reads or writes in editor or material painters')
check('parseSVGPath' in panel and 'fillPath(mark' in panel, 'wordmark drawn as an SVG path')
palette = Path('src/Palette.cpp').read_text()
check('kr_art::paint(' in panel and 'kr_art::paint(' in palette and 'g.setGradientFill(face)' in art, 'panel and fader coats drawn by vector painters')
check('g.fillRoundedRectangle(top,3.f)' in art and 'g.setGradientFill(line)' in art and 'kr_art::cap(' in palette, 'fader caps and reference lines drawn by vectors')
check('g.fillEllipse(face.reduced(ch*.68f))' in art and 'g.fillRoundedRectangle(z.r,z.radius)' in art and 'kr_art::krKnob(' in active, 'vector knob tops, sidewalls and inked sections')
check('paintPart(zg, zd)' in active and 'g.drawImage(cache,' in active, 'zoom cache populated by the component drawing callback')
