from pathlib import Path
import sys, time, subprocess, json
directory, phase, *cmd = sys.argv[1:]
p = Path(directory)/phase
with p.with_suffix('.stdout').open('xb') as out, p.with_suffix('.stderr').open('xb') as err:
    start=time.monotonic_ns()
    rc=subprocess.run(cmd,stdout=out,stderr=err).returncode
    ns=time.monotonic_ns()-start
entry = dict(command=cmd, exit=rc, elapsed_ns=ns)
p.with_suffix('.json').write_text(json.dumps(entry,indent=2)+'\n')
print(entry)
sys.exit(rc)
