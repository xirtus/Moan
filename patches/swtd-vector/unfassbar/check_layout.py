from pathlib import Path
from struct import unpack
def require(ok, label):
    if not ok: raise SystemExit('FAIL '+label)
for suffix in ('','-faders','-wave','-env','-zoom'):
    names = ('original' + suffix, 'vector' + suffix)
    old,new = [Path(name+'.tsv').read_bytes() for name in names]
    require(old and old == new, 'layout mismatch for '+names[1])
    rows = [line.split('\t') for line in old.decode().splitlines()]
    components = [row for row in rows if row[0].startswith('/')]
    zoom = [row for row in rows if row[0]=='zoom']
    npages=len(rows)-len(components)-len(zoom)
    require(all(len(row)==6 for row in components),'invalid component row')
    params = [row for row in components if int(row[3])>=0]
    require(params and zoom,'missing control or zoom data')
    if suffix=='-zoom': require(any('Shade' in row[1] and row[-1]=='1' for row in components),'zoom not active')
    frames = [Path(name+'.png').read_bytes() for name in names]
    dimensions = [unpack('>II', frame[16:24]) for frame in frames]
    require(frames[0]!=frames[1] and dimensions[0]==dimensions[1]==(2600,1240),'capture mismatch')
    print(f'PASS {names[1]}  {len(components)} components  {len(params)} parameter controls  {len(zoom)} zoom regions  {npages} pages  {dimensions[0]}')
