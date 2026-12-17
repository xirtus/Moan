"""Run from a patched checkout with the native audit files alongside this script."""
import re,sys,subprocess,csv
from pathlib import Path
base='11acf90113c932f78695e46637794fd8508d9778'
root=Path(__file__).resolve().parent
for k in 'panel model palette modes slots bank0 bank3 bank0-model bank3-model'.split():
    a,b=[(root/(p+'-'+k+'.tsv')).read_bytes() for p in ['before','after']]
    assert a==b and a, k
    print(k,len(a.splitlines()),'lines identical')
for k in ['panel','bank0','bank3','modes']:
    rows=list(csv.DictReader((root/('after-'+k+'.tsv')).open(),delimiter='\t'))
    parts=set(r['path'].split('/')[0] for r in rows)
    assert len(parts)==(45 if k=='modes' else 1)
    if k=='modes': assert len(set(i.split('=')[0] for i in parts))==12
    for part in parts:
        records=[r for r in rows if r['path'].split('/')[0]==part]
        knobs=[r for r in records if r['class'].endswith('::Knob')]
        assert len(records)==169 and len(knobs)==81
        print(k,part,len(records),'components',sum(int(r['visible_in_tree']) for r in knobs),'visible knobs')
assert len((root/'after-slots.tsv').read_text().splitlines())==45*16
def git(*args): return subprocess.check_output(['git',*args],text=True)
assert not git('diff',base,'--','dsp','src',':!src/PluginEditor.cpp',':!src/ui/Look.cpp',':!src/ui/DonorArt.cpp',':!src/ui/Render.cpp')
def stripped(s):
    s=s[:s.index('static Image labLampLayer')]+s[s.index('    return out;',s.index('static Image labLampLayer')):]
    return s[:s.index('    void build()',s.index('class Grille :'))]+s[s.index('    Panel &pn;\n    Image red, hot;'):]
assert stripped(git('show',base+':src/PluginEditor.cpp'))==stripped(Path('src/PluginEditor.cpp').read_text())
for p in Path('src').rglob('*'):
    if p.suffix in ['.h','.cpp','.hpp','.mm','.c']:
        assert not re.search(r'BitmapData|ImageCache|setPixelColour|getPixelColour|ImageFileFormat|PNGImageFormat|JPEGImageFormat|\.png\b|\.jpe?g\b',p.read_text(),re.I), p
assert not re.search(r'res/|\.png|\.jpg',Path('CMakeLists.txt').read_text(),re.I)
print('DSP, parameter and interaction sources preserved. No raster dependencies found in editor source or resource list.')
