"""Run from the patched HD-0815 checkout."""
from pathlib import Path
import csv, re, subprocess, collections
base='139a586bb1ac7032b91d6ff8b9d12e8ed214db40'
audit=Path(__file__).resolve().parent
def upstream(path):
    return subprocess.check_output(['git','show',base+':'+path],text=True)
def toolbar(load):
    header,source=[load('src/PluginEditor.'+ext) for ext in ('h','cpp')]
    height=int(re.search(r'constexpr int H = (\d+)',header)[1])
    names=re.search(r'enum \{ (B_PREV.*?), NB \}',header)[1].split(', ')
    pairs=re.findall(r'\{(\d+), (\d+)\}', re.search(r'X\[NB\]\[2\] = (.*?);',source)[1])
    assert 'return {X[b][0], 7.0f, X[b][1], (float)H - 14.0f};' in source
    assert len(names)==len(pairs)==12
    return 'id\tx\ty\twidth\theight\n'+''.join(f'{n}\t{x}\t7\t{w}\t{height-14}\n' for n,(x,w) in zip(names,pairs))
for side,loader in [('before',upstream),('after',lambda path:Path(path).read_text())]:
    (audit/f'{side}-toolbar.tsv').write_text(toolbar(loader))
for view,count in [('toolbar',12),('panel',171)]:
    data=(audit/f'before-{view}.tsv').read_bytes()
    assert data==(audit/f'after-{view}.tsv').read_bytes()
    assert len(data.splitlines())==count+1
    print(view,count,'matched')
rows=list(csv.DictReader((audit/'after-panel.tsv').open(),delimiter='\t'))
counts=collections.Counter(row['class'].split('::')[-1] for row in rows)
for key,n in dict(Knob=43,Switch=14,Key=74,Btn=12,Led=6,Readout=4,Display=1).items():
    assert counts[key]==n,(key,counts[key])
assert len({row['parameter_id'] for row in rows if row['parameter_id']})==57
subprocess.run(['git','diff','--exit-code',base,'--','src','dsp','swtd-drag',*[':!src/ui/'+file+'.cpp' for file in ('ArtRender','Toggle','Render')]],check=True)
for folder in ('src','swtd-drag'):
    for f in Path(folder).rglob('*'):
        if f.suffix in ('.cpp','.h','.hpp'):
            assert not re.search(r'BitmapData|ImageCache|setPixelColour|getPixelColour|ImageFileFormat|PNGImageFormat|JPEGImageFormat|\.png\b|\.jpe?g\b',f.read_text()),f
for side in ('before','after'):
    assert '0 UI fails' in (audit.parent/f'{side}.log').read_text()
print('57 distinct parameters and 12 toolbar targets. Source checks and native tests passed.')
