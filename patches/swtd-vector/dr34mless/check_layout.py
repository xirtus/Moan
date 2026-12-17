"""Verify native DR34MLESS component inventories and the six matching pairs of captures."""
from pathlib import Path
from struct import unpack

def require(condition, failure):
    if not condition:
        raise SystemExit('FAIL ' + failure)

for view in ('panel', 'studio'):
    for layer in (0, 1, 2):
        suffix = '' if (view,layer)==('panel',0) else f'-{view}-{layer}'
        original, vector = ('original'+suffix, 'vector'+suffix)
        old = Path(original+'.tsv').read_bytes()
        new = Path(vector+'.tsv').read_bytes()
        require(old and old == new, 'layout mismatch for ' + vector)
        rows = [line.split('\t') for line in old.decode().splitlines()]
        require(all(len(row)==7 for row in rows), 'missing inventory fields')
        ids = [row[0] for row in rows]
        require(len(set(ids))==len(rows), 'duplicate path')
        params = [int(row[3]) for row in rows if int(row[3])>=0]
        links = [(int(row[3]),int(row[4])) for row in rows if int(row[4])>=0]
        require(params and bool(links)==(layer==2), 'unexpected layer links')
        require(all(0<=left<right for left,right in links), 'invalid linked parameter')
        require(len(set(right-left for left,right in links))<=1, 'unexpected layer offset')
        frames = [Path(name+'.png').read_bytes() for name in (original,vector)]
        for frame in frames:
            require(frame.startswith(b'\x89PNG') and unpack('>II', frame[16:24])==(2400,1240), 'unrecognized capture')
        require(frames[0]!=frames[1], 'no surface changes')
        print(f'PASS {view} {layer}  {len(rows)} components  {len(params)} parameter controls  {len(links)} linked pairs  2400 x 1240')
