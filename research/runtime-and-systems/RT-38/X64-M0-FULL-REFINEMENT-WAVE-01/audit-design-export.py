#!/usr/bin/env python3
"""Check the exact retained Refine theorem object's structured witness export."""
import hashlib
import json
import re
import sys
from pathlib import Path

source = Path(sys.argv[1])
raw = source.read_bytes()
flat = re.sub(rb"\x05\x06[^\x05]*\x05", b"", raw).decode()
fields = dict(line.split("=", 1) for line in flat.splitlines() if "=" in line)
assert fields["theorem"] == "Refine.refinement"
assert "ADT_H" in fields["proposition"] and "ADT_A" in fields["proposition"]
assert r"\<sqsubseteq>" in fields["proposition"]
assert fields["skip_proof"] == "false" and fields["proof_detail_level"] == "0"
assert fields["oracle_count"] == "1"
assert fields["oracle_names"] == "Code_Generator.holds_by_evaluation"
expected_initialization = {"KernelInit_AI.akernel_init_invs", "KernelInit_R.init_refinement"}
assert set(fields["declared_initialization_axioms"].split(", ")) == expected_initialization
assert set(fields["initialization_names_in_retained_theorem_nodes"].split(", ")) == expected_initialization
fact_names = [match.decode() for match in re.findall(rb"\x06name=([^\x06\x05]+)\x06kind=fact", raw)]
assert len(fact_names) == 26 and "Refine.Refine.refinement" in fact_names
fields["immediate_named_dependencies"] = fact_names
fields["export_sha256"] = hashlib.sha256(raw).hexdigest()
print(json.dumps(fields, indent=2, sort_keys=True))
