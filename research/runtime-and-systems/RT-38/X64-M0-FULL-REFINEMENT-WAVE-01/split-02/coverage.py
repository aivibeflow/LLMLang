"""Cross-tabulate the old failure ledger against the planned incremental heaps."""
from collections import Counter
import json
from pathlib import Path
from check import expected

prior = Path(__file__).resolve().parent.parent / "split-01/terminal-receipt.json"
sessions = json.loads(prior.read_text())["sessions"]
ledger = {}
for session in ("RT38_PC99_Cut", "CBaseRefine"):
    trace = sessions[session][session]
    for name, state in [*trace["theories"].items(),
                        *((n, "unstarted") for n in trace["planned_theories_without_start"])]:
        if name in ledger:
            raise ValueError(name)
        ledger[name] = state

table = {}
for phase, name, *_ in expected():
    if phase != "CRefine":
        table.setdefault(phase, Counter())[ledger.pop(name)] += 1
if ledger:
    raise ValueError(ledger)
print(json.dumps(table, indent=2))
