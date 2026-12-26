import hashlib,json,tomllib,zipfile,xml.etree.ElementTree as ET
from pathlib import Path
q=Path('/workspace/scratch/rt11-qualification-58a180fd')
receipt=q/'qualification.json'
r=json.loads(receipt.read_bytes())
assert r['revision']=='230e2443a8d6fa95bc68cd61f0f6f06743dffae1' and r['qualified'] is True
assert 0<r['elapsed_ns']<=120_000_000_000
assert len(r['commands'])==176 and all(c['exit']==0 for c in r['commands'])
assert r['commands'][-1]['argv'][:4]==['cargo','metadata','--locked','--offline']
for name,expected in r['digests'].items():
    with open(name,'rb') as f:
        assert hashlib.file_digest(f,'sha512' if name.endswith('sdk.tar.gz') else 'sha256').hexdigest()==expected,name
locked=tomllib.loads(Path('draft/build/server/Cargo.lock').read_text())['package']
checksums={x['name']+'-'+x['version']+'.crate':x['checksum'] for x in locked if 'checksum' in x}
assert len(checksums)==140 and checksums=={Path(k).name:v for k,v in r['digests'].items() if k.endswith('.crate')}
sdk,=[f for release in json.loads((q/'releases.json').read_bytes())['releases'] for s in release['sdks'] if s['version']=='8.0.428' for f in s['files'] if f['rid']=='linux-x64']
assert (q/'sdk/sdk/8.0.428/dotnet.dll').is_file()
assert sdk['hash']==r['digests'][str(q/'sdk.tar.gz')]
wheel,=q.glob('*.whl')
entry,=[f for f in json.loads((q/'z3.json').read_bytes())['urls'] if f['filename']==wheel.name]
assert entry['digests']['sha256']==r['digests'][str(wheel)]
assert 'Version: 4.13.3.0' in (q/'solver/z3_solver-4.13.3.0.dist-info/METADATA').read_text()
pkg=q/'boogie.3.5.5.nupkg'
assert r['digests'][str(pkg)]=='f3efd91c962f680a771285860ca7550d6304bf543c31d4eccc353dc45a4a0469'
with zipfile.ZipFile(pkg) as z:
    assert ET.fromstring(z.read('Boogie.nuspec')).find('.//{*}version').text=='3.5.5'
versions={c['argv'][0]:c['stdout'].splitlines()[0] for c in r['commands'] if c['argv'][-1] in ['--version','/version']}
for key,version in [('dotnet','8.0.428'),('boogie','3.5.5.0'),('z3','4.13.3'),('cargo','1.85.1'),('rustc','1.85.1')]:
    assert version in versions[key]
print(json.dumps(dict(sha256=hashlib.sha256(receipt.read_bytes()).hexdigest(),commands=len(r['commands']),hashes=len(r['digests']),crates=len(checksums),versions=versions,elapsed_ns=r['elapsed_ns']),indent=2))
