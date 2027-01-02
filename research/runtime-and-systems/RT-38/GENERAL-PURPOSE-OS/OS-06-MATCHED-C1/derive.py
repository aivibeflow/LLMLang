"""Post-run table cross-check using observed v2 state and raw endpoints only."""
import json
from itertools import accumulate
from pathlib import Path

raw = Path(__file__).resolve().parent / "raw"
print("row unit policy history retained rollback missing quote")
for i, line in enumerate((raw / "attempts.jsonl").read_text().splitlines(), 1):
    row = json.loads(line)
    events = row["events"]
    states = [json.loads(e[2][7:]) for e in events
              if e[0] == "from" and e[2].startswith("ACTIVE {")]
    state, = states
    quote, = [int(e[2].split()[1]) for e in events
              if e[0] == "from" and e[2].startswith("NEXT ")]
    if row["unit"] == "counter":
        history = [int.from_bytes(bytes.fromhex(e[1]), "little")
                   for e in events if e[0] == "counter"]
    else:
        lengths = [len(bytes.fromhex(e[1])) for e in events if e[0] == "peer"]
        history = list(accumulate(lengths, initial=0))
    value = state["value"]
    if state["unit"] != row["unit"] or value != quote - 7 or history.count(value) != 1:
        raise ValueError(i)
    missing = len(history) - 1 - history.index(value)
    print(i, row["unit"], row["policy"], ",".join(map(str, history)),
          value, history[-1] - value, missing, quote)
