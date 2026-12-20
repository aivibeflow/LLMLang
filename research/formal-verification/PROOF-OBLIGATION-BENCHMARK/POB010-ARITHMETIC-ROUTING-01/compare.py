"""Compare exact replay evidence without conflating observed outputs with ELF bytes."""
import json
from pathlib import Path
import sys

first, second = [json.loads(Path(filename).read_text()) for filename in sys.argv[1:]]
elf_digests = {}
for mode in ("O0", "O3"):
    values = [case["reference"]["native"][mode].pop("elf_sha256") for case in (first, second)]
    elf_digests[mode] = {"digests": values, "equal": values[0] == values[1]}
assert first == second
assert elf_digests["O3"]["equal"]
print(json.dumps({"common_observations": first, "exact_native_artifacts": elf_digests},
                 indent=2, sort_keys=True))
