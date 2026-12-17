"""Inspect the patched PROBLEM 12 sources and shared plugin/snapshot manifest."""
from pathlib import Path
import re

def check(ok, label):
    if not ok:
        raise SystemExit('FAIL ' + label)
    print('PASS ' + label)

manifest = Path('build/juce_binarydata_Problem12Data/JuceLibraryCode/BinaryData.h').read_text()
keys = re.findall(r'extern const char\*\s+(\w+);', manifest)
check(keys == ['FiraSansSemiBold_ttf','FiraSansBold_ttf','FiraSansExtraBold_ttf','AnonymousProBold_ttf']
      and 'namedResourceListSize = 4;' in manifest, 'Problem12Data has exactly four fonts')
active = '\n'.join(p.read_text() for folder in ['src','swtd-remote'] for p in Path(folder).rglob('*')
                   if p.suffix in ('.inc','.h','.cpp'))
check(not re.search(r'\.(?:png|jpe?g)\b|ImageCache|ImageFileFormat', active + Path('CMakeLists.txt').read_text(), re.I), 'editor and controls do not load raster artwork')
check(not re.search(r'BitmapData|PixelARGB|PixelRGB|(?:get|set)Pixel(?:At|Pointer|Colour)', active), 'no direct pixel reads or writes')
look=Path('src/ui/Look.cpp').read_text()
render=Path('src/ui/Render.cpp').read_text()
overview=Path('src/Overview.inc').read_text()
check('parseSVGPath' in look and 'g.fillPath(mark' in look, 'maker outline drawn as an SVG path')
check('g.fillRoundedRectangle(face,corner)' in look and 'drawFaderCapRendered(cg' in overview, 'vector fader drawing populates the fader cache')
check('gleam.addPieSegment' in render and 'g.fillEllipse(disk(radius,top))' in render, 'knob cap and reflections drawn with paths')
check('g.setGradientFill(cut)' in render and 'g.fillRoundedRectangle(top,2.4f)' in render, 'button caps drawn as vectors')
check('rvart::knobBody(' in overview and 'rvart::buttonBody(' in overview and 'rvart::lampFalloff(' in overview and 'paintOverview(' in active, 'background uses the live material painters')
check('paintPart(zg, zd)' in active and 'g.drawImage(cache,' in active, 'zoom cache populated by the component drawing callback')
