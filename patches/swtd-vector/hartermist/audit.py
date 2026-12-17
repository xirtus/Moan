from pathlib import Path
import re
src=''.join(p.read_text() for p in Path('src').rglob('*') if p.suffix in ['.cpp','.h'])
assert not re.search(r'ImageCache|ImageFileFormat|Image::BitmapData|setPixelAt|\.(png|jpg|jpeg|gif|bmp)',src,re.I)
hdr=Path('build/juce_binarydata_HartermistData/JuceLibraryCode/BinaryData.h').read_text()
assert 'namedResourceListSize = 4' in hdr and hdr.count('_ttf;')==4
for name in ['Standalone/HARTERMIST.app','VST3/HARTERMIST.vst3']:
    bundle=Path('build/Hartermist_artefacts/Release') / name
    data=(bundle/'Contents/MacOS/HARTERMIST').read_bytes()
    for p in Path('res').glob('*'):
        assert p.read_bytes() not in data,p
    assert not any(p.suffix.lower() in ['.png','.jpg','.jpeg','.bmp','.gif'] for p in bundle.rglob('*'))
    print(name, '4 fonts, no upstream image payload or bitmap resource, no image decoders in editor sources')
