"""Run the unchanged paired collector or oracle in an isolated stronger build."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT=Path(__file__).resolve().parent

if __name__=='__main__':
    if sys.argv[1] not in ('collect','audit_integration','challenge','check_challenge'):
        raise SystemExit('unknown phase')
    with tempfile.TemporaryDirectory() as d:
        target=Path(d)/ROOT.name
        target.mkdir()
        sibling=ROOT.parent/'SAT-INCREMENTAL-01'
        (target.parent/sibling.name).symlink_to(sibling,target_is_directory=True)
        for p in [*ROOT.glob('*.py'),ROOT/'protocol.md']:
            shutil.copy(p,target/p.name)
        (target/'admission.py').write_bytes((ROOT/'admission.py').read_bytes()+
                                             (ROOT/'finite.py').read_bytes())
        subprocess.run([sys.executable,'-B',target/(sys.argv[1]+'.py'),*sys.argv[2:]],check=True)
