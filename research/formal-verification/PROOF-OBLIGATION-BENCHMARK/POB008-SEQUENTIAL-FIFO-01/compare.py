"""Compare complete sequential evidence and retain each whole ELF identity."""
import json
from pathlib import Path
import sys

first, second = [json.loads(Path(filename).read_text()) for filename in sys.argv[1:]]
identities = {}
for mode in ("O0", "O3"):
    hashes = [run["profiles"]["reference"][mode].pop("elf_sha256") for run in (first, second)]
    identities[mode] = {"digests": hashes, "equal": hashes[0] == hashes[1]}
assert first == second and identities["O3"]["equal"]
print(json.dumps({"common_observations": first, "elf_identities": identities},
                 indent=2, sort_keys=True))
