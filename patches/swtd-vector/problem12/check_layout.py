from pathlib import Path
from struct import unpack
import re

def require(ok, label):
    if not ok:
        raise SystemExit('FAIL '+label)

for suffix in ('','-layer-b','-osc','-filter','-matrix','-daylight','-evening','-stage','-night'):
    names = ('original' + suffix, 'vector' + suffix)
    old,new = [Path(name+'.tsv').read_bytes() for name in names]
    require(old and old == new, 'layout mismatch for '+names[1])
    rows = [line.split('\t') for line in old.decode().splitlines()]
    components = [row for row in rows if row[0].startswith('/')]
    zoom = [row for row in rows if row[0]=='zoom']
    fields = [row for row in rows if row[0]=='field']
    require(components and all(len(row)==5 for row in components),'invalid component row')
    require(zoom,'missing zoom data')
    frames = [Path(name+'.png').read_bytes() for name in names]
    dimensions = [unpack('>II', frame[16:24]) for frame in frames]
    require(frames[0]!=frames[1] and dimensions[0]==dimensions[1]==(1720,760),'capture mismatch')
    logs = [Path(name+'.log').read_text().splitlines()[0] for name in names]
    require(logs[0]==logs[1] and re.fullmatch('processed: peak [0-9.]+, state [0-9]+ bytes',logs[0]), 'audio and state diagnostics changed')
    print(f'PASS {names[1]}  {len(components)} components  {len(zoom)} zoom regions  {len(fields)} fields  {logs[0]}')
for version in ('original','vector'):
    lights = [Path(version+suffix+'.png').read_bytes() for suffix in ('','-daylight','-evening','-stage','-night')]
    require(len(set(lights))==5, 'five scene captures must be distinct')
    require('a_pgm_vol' in Path(version+'.tsv').read_text() and 'b_pgm_vol' in Path(version+'-layer-b.tsv').read_text(), 'layer assignment')
    print('PASS '+version+' scenes distinct, Layer A/B volume targets verified')
