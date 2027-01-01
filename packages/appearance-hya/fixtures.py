"""Generate synthetic local update candidates from the two reviewed test ZIPs."""
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import json
import struct
import sys

root = Path(sys.argv[1])
source = root / 'index.json'


def write(path, obj):
    path.write_bytes(json.dumps(obj, ensure_ascii=False, indent=2).encode('utf-8'))


def snapshot(data):
    digest = sha256()
    for name in ['avatar.json'] + sorted(set(data) - {'avatar.json'}):
        blob = data[name]
        digest.update(struct.pack('<I', len(blob)))
        digest.update(blob)
    return digest.hexdigest()


def candidate(label):
    catalog = json.loads(source.read_text(encoding='utf-8-sig'))
    if label.startswith('parent'):
        item = catalog['provider']
        obj = json.loads((root / item['file']).read_text('utf-8'))
        obj['version'] = item['version'] = '2.0.0' if label == 'parent-major' else '1.1.1'
        obj['rates']['run'] = 0.81
        path = root / (item['id'] + '-' + item['version'] + '.json')
        write(path, obj)
    else:
        item = next(o for o in catalog['assets'] if o['id'] == 'haiyue.whale')
        binding = item['binding']
        with ZipFile(root / item['file']) as z:
            data = {m.split('/')[1]:z.read(m) for m in z.namelist()}
        avatar = json.loads(data['avatar.json'])
        new = {'child':'1.0.1','corrupt':'1.0.2','mismatch':'1.0.3','injected':'1.0.4',
               'tampered':'1.0.5','path':'1.0.6','missing':'1.0.7','rebound':'1.0.8','optional':'1.0.9'}[label]
        item['version'] = binding['version'] = avatar['version'] = new
        binding['rates']['think'] = 0.9
        if label == 'injected':
            binding['scope'] = 'maple'
        if label == 'corrupt':
            data[avatar['clips']['think']['file']] = b'invalid HYA'
        if label == 'optional':
            removed = avatar['clips'].pop('pat')
            if removed['file'] not in {c['file'] for c in avatar['clips'].values()}:
                data.pop(removed['file'])
        if label == 'missing':
            removed = avatar['clips'].pop('think')
            data.pop(removed['file'])
        if label == 'rebound':
            binding['provider_major'] = 3
        data['avatar.json'] = json.dumps(avatar,ensure_ascii=False,indent=2).encode('utf-8')
        binding['digest'] = '0'*64 if label == 'mismatch' else snapshot(data)
        path = root / ('haiyue.whale-' + new + '.zip')
        with ZipFile(path, 'w', ZIP_DEFLATED, compresslevel=1) as out:
            for name, blob in data.items():
                out.writestr('haiyue.whale/'+name, blob)
            if label == 'path':
                out.writestr('haiyue.whale/../escape.png',b'test')
    item['file'] = path.name
    item['sha256'] = '0'*64 if label=='tampered' else sha256(path.read_bytes()).hexdigest()
    write(root / (label+'.json'),catalog)


for case in ('parent','parent-major','child','corrupt','mismatch','injected','tampered','path','missing','rebound','optional'):
    candidate(case)
