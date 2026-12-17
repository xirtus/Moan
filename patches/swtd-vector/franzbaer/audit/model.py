"""Run from patched MF FRANZBÄR checkout."""
from pathlib import Path
import csv, re, subprocess, collections
audit=Path(__file__).resolve().parent
base='ace9b0de2b1c57521cd1d56b085e8d7451684365'
for view in ['panel','mode1','mode2','sound','mode4','mode5','mode6','mode7','shift']:
    data=(audit/f'before-{view}.tsv').read_bytes()
    assert data==(audit/f'after-{view}.tsv').read_bytes(),view
    rows=list(csv.DictReader((audit/f'after-{view}.tsv').open(),delimiter='\t'))
    assert len(rows)==152
    counts=collections.Counter(row['class'].split('::')[-1] for row in rows)
    for key,n in dict(Knob=59,Fader=14,LedSwitch=3,HwButton=50,Tab=15).items():
        assert counts[key]==n,(key,counts[key])
    ids={row['parameter_id']:row for row in rows if row['parameter_id']}
    assert len(ids)==76
    cv=[ids[f'p{i}'] for i in range(34,44)]
    assert all(c['visible_in_tree']=='1' and c['enabled']=='1' for c in cv)
    print(view,len(rows),'matched, 76 IDs and all ten enabled CV3 controls')
with (audit/'cv3.tsv').open('w') as f:
    writer=csv.DictWriter(f,fieldnames=list(cv[0]),delimiter='\t')
    writer.writeheader()
    writer.writerows(cv)
subprocess.run(['git','diff','--exit-code',base,'--','src','dsp','swtd-remote','swtd-drag',':!src/Art.cpp'],check=True)
for f in Path('src').rglob('*'):
    if f.suffix in ('.cpp','.h','.hpp'):
        assert not re.search(r'BitmapData|ImageCache|setPixelColour|getPixelColour|ImageFileFormat|PNGImageFormat|JPEGImageFormat|\.png\b|\.jpe?g\b',f.read_text()),f
assert 'all ok' in (audit.parent/'engine.log').read_text()
for side in ('before','after'):
    failures=[line for line in (audit.parent/f'{side}.log').read_text().splitlines() if '[FAIL]' in line]
    assert not failures or (len(failures)==2 and '100 %' in failures[0] and '90 %' in failures[1])
    print(side,len(failures),'large-window assertions failed')
