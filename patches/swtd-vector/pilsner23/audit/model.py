"""Run from the patched PILSNER-23 checkout."""
from pathlib import Path
import csv, re, subprocess, collections
base='08e30759d70ecf8ad5b86a28b849b7c3b79b0e07'
audit=Path(__file__).resolve().parent
def upstream(path):
    return subprocess.check_output(['git','show',base+':'+path],text=True)
def toolbar(load):
    header,source=[load('src/PluginEditor.'+ext) for ext in ('h','cpp')]
    height=int(re.search(r'constexpr int H = (\d+)',header)[1])
    names=re.search(r'enum \{ (B_PREV.*?), NB \}',header)[1].split(', ')
    pairs=re.findall(r'\{(\d+), (\d+)\}', re.search(r'X\[NB\]\[2\] = (.*?);',source)[1])
    assert 'return {X[b][0], 7.0f, X[b][1], (float)H - 14.0f};' in source
    assert len(names)==len(pairs)==7
    return 'id\tx\ty\twidth\theight\n'+''.join(f'{n}\t{x}\t7\t{w}\t{height-14}\n' for n,(x,w) in zip(names,pairs))
for side,loader in [('before',upstream),('after',lambda path:Path(path).read_text())]:
    (audit/f'{side}-toolbar.tsv').write_text(toolbar(loader))
for view,count in [('toolbar',7),('posts',39),('panel',152)]:
    data=(audit/f'before-{view}.tsv').read_bytes()
    assert data==(audit/f'after-{view}.tsv').read_bytes()
    assert len(data.splitlines())==count+1
    print(view,count,'matched')
rows=list(csv.DictReader((audit/'after-panel.tsv').open(),delimiter='\t'))
counts=collections.Counter(row['class'].split('::')[-1] for row in rows)
for key,n in dict(Knob=50,Switch=8,Key=1,Btn=9,Led=13,Pad=4,Strip=4,Jack=39,Cables=1,Display=1).items():
    assert counts[key]==n,(key,counts[key])
assert len({row['parameter_id'] for row in rows if row['parameter_id']})==58
subprocess.run(['git','diff','--exit-code',base,'--','src','dsp',*[':!src/ui/'+file+'.cpp' for file in ('Panel','Render')]],check=True)
def non_paint(source):
    start=source.index('juce::Image Panel::makeBackground')
    end=source.index('void Panel::paint(',start)
    return source[:start]+source[end:]
panel='src/ui/Panel.cpp'
assert non_paint(upstream(panel))==non_paint(Path(panel).read_text())
posts=list(csv.DictReader((audit/'after-posts.tsv').open(),delimiter='\t'))
assert len({(p['direction'],p['index']) for p in posts})==39
assert sum(p['direction']=='out' for p in posts)==24
for folder in ('src',):
    for f in Path(folder).rglob('*'):
        if f.suffix in ('.cpp','.h','.hpp'):
            assert not re.search(r'BitmapData|ImageCache|setPixelColour|getPixelColour|ImageFileFormat|PNGImageFormat|JPEGImageFormat|\.png\b|\.jpe?g\b',f.read_text()),f
for side in ('before','after'):
    assert 'overlap check: passed (0)' in (audit.parent/f'{side}.log').read_text()
print('58 distinct parameters and 7 toolbar targets and 39 patch posts. Source checks and native tests passed.')
