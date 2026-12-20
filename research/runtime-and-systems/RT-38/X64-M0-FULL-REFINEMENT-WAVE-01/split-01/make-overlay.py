from pathlib import Path
import re
import sys

source = Path(sys.argv[1]).resolve()
dest = Path(sys.argv[2]).resolve()
proof_root = (source / "proof/ROOT").read_text()
old = 'session CBaseRefine in "crefine/base" = CSpec +'
assert proof_root.count(old) == 1
proof_root = proof_root.replace(old, old.replace("= CSpec +", "= RT38_PC99_Cut +"))
proof_root, changed = re.subn(
    r'^(session [\w]+ in )(?:"([^"]+)"|([\w-]+))( = )',
    lambda m: f'{m[1]}"{source}/proof/{m[2] or m[3]}"{m[4]}',
    proof_root, flags=re.MULTILINE,
)
assert changed == len(re.findall(r'^session ', proof_root, re.MULTILINE)) == 20
proof_root += '''
(* RT-38 experimental heap boundary. Source theories keep their qualifiers. *)
session RT38_PC99_Cut = CSpec +
  sessions AInvs
  theories "AInvs.ArchRetype_AI"
'''
(dest / "proof").mkdir(parents=True, exist_ok=True)
(dest / "proof/ROOT").write_text(proof_root)
lines = (source / "ROOTS").read_text().splitlines()
roots = [line for line in lines if line and not line.startswith("#")]
assert roots.count("proof") == 1
(dest / "ROOTS").write_text("\n".join("proof" if name == "proof" else str(source / name)
                                        for name in roots) + "\n")
