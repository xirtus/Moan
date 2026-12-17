from pathlib import Path
import re
src=''.join(p.read_text() for p in Path('src').glob('*') if p.suffix in ['.cpp','.h'])
assert not re.search(r'ImageCache|ImageFileFormat|Image::BitmapData|setPixelAt|\.(png|jpg|jpeg|gif|bmp)',src,re.I)
hdr=Path('build/juce_binarydata_MZData/JuceLibraryCode/BinaryData.h').read_text()
assert 'namedResourceListSize = 5' in hdr and hdr.count('_ttf;')==5
for name in ['Standalone/MATRATZE.app','VST3/MATRATZE.vst3']:
    bundle=Path('build/Matratze_artefacts/Release') / name
    data=(bundle/'Contents/MacOS/MATRATZE').read_bytes()
    for p in Path('assets').glob('*'):
        assert p.read_bytes() not in data,p
    assert not any(p.suffix.lower() in ['.png','.jpg','.jpeg','.bmp','.gif'] for p in bundle.rglob('*'))
    print(name, '5 fonts, no upstream image payload or bitmap resource, no image decoders in editor sources')
