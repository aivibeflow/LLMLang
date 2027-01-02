"""Project one selected, complete SGLang journal slot after an incomplete run."""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path

import oracle
from partial import ARMS, CASES, P, record_line
import toolchain
import toolchain_audit


def select(directory):
    raw_by_seed = {}
    statuses = {}
    for seed in (37, 91):
        status = json.loads((directory / f"status-{seed}.json").read_bytes())
        statuses[seed] = status
        data = (directory / f"heldout-{seed}.jsonl").read_bytes()
        rows = {}
        for line in data.splitlines():
            item = json.loads(line)
            key, data_row = record_line(item)
            assert key not in rows
            rows[key] = (item, data_row)
        assert status["completed_journal_rows"] == len(rows)
        raw_by_seed[seed] = rows
    assert any(s["exit_code"] != 0 for s in statuses.values()), "use full-trial projection for complete trials"
    for case in CASES:
        for slot in range(len(P["slots"])):
            keys = [(case,slot,a) for a in ARMS]
            if not all(key in raw_by_seed[seed] for seed in (37,91) for key in keys):
                continue
            original, outcome = raw_by_seed[37][case,slot,"independent/schema"]
            if outcome["verdict"] != "accepted":
                continue
            for seed in (37,91):
                projected = [raw_by_seed[seed][key][1]["request_without_schema"] for key in keys]
                assert all(row == projected[0] for row in projected)
            return case, slot, original
    return None


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--source", type=Path, required=True)
    p.add_argument("--server", type=Path, required=True)
    p.add_argument("input", type=Path)
    a = p.parse_args()
    selected = select(a.input)
    if selected is None:
        print(json.dumps({"submitted":False,"reason":"no complete accepted shared matched slot"}))
        return
    with a.server.open("rb") as f:
        assert file_digest(f, "sha256").hexdigest() == toolchain.SERVER_SHA
    case, slot, raw = selected
    oracle.ROSTER["heldout"] = [c for c in P["heldout"] if c["id"] == case]
    one = {"records": {case: {"independent/schema": {"rows": [raw["row"]]}}}}
    joined = toolchain.edit(a.source, a.server, one)
    result = toolchain_audit.checked(one, joined)
    journal = a.input / "heldout-37.jsonl"
    print(json.dumps({"submitted":True,"seed":37,"case":case,"original_slot":slot,
                      "compact_projection_slot":0,"original_journal_sha256":sha256(journal.read_bytes()).hexdigest(),
                      "actual_selected_model_reply":raw,"ordinary_wire":joined,"independent_check":result},
                     separators=(",",":"),sort_keys=True))


if __name__ == "__main__":
    main()
