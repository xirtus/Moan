from pathlib import Path
import re
src=''.join(p.read_text() for p in Path('src').rglob('*') if p.suffix in ['.cpp','.h'])
assert not re.search(r'ImageCache|ImageFileFormat|Image::BitmapData|setPixelAt|\.(png|jpg|jpeg|gif|bmp)',src,re.I)
hdr=Path('build/juce_binarydata_TreegoneData/JuceLibraryCode/BinaryData.h').read_text()
assert 'namedResourceListSize = 5' in hdr and hdr.count('_ttf;')==4
for name in ['Standalone/TREEGONE.app','VST3/TREEGONE.vst3']:
    bundle=Path('build/Treegone_artefacts/Release') / name
    data=(bundle/'Contents/MacOS/TREEGONE').read_bytes()
    for p in Path('res').glob('*'):
        assert p.read_bytes() not in data,p
    assert not any(p.suffix.lower() in ['.png','.jpg','.jpeg','.bmp','.gif'] for p in bundle.rglob('*'))
    print(name, '4 fonts and hardware mapping JSON, no upstream image payload or bitmap resource, no image decoders in editor sources')
