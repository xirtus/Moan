"""Compare complete component trees and both mappings of the six-by-six SCHULTZ matrix."""
from pathlib import Path
from struct import unpack
def require(ok, label):
    if not ok: raise SystemExit('FAIL '+label)
for suffix in ('-welcome','','-rack','-faders','-panel','-shift'):
    names = ('original' + suffix, 'vector' + suffix)
    old,new = [Path(name+'.tsv').read_bytes() for name in names]
    require(old and old == new, 'layout mismatch for '+names[1])
    rows = [line.split('\t') for line in old.decode().splitlines()]
    mapping = {(int(row[1]),int(row[2])) for row in rows if row[0]=='matrix'}
    require(mapping=={(r,c) for r in range(6) for c in range(6)},'missing matrix cell')
    components = [row for row in rows if row[0].startswith('/')]
    require(all(len(row)==6 for row in components),'invalid component row')
    params = [row for row in components if int(row[3])>=0]
    require(params and sum('Encoder' in row[1] for row in components)==6,'missing palette controls or encoders')
    frames = [Path(name+'.png').read_bytes() for name in names]
    dimensions = [unpack('>II', frame[16:24]) for frame in frames]
    require(frames[0]!=frames[1] and dimensions[0]==dimensions[1] and dimensions[0][0]==2000,'capture mismatch')
    print(f'PASS {names[1]}  {len(components)} components  {len(params)} parameter controls  36 matrix mappings  {dimensions[0]}')
