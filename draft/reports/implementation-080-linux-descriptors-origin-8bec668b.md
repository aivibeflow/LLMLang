# Origin of the Linux descriptor libc receipt at 8bec668b

The [archived records](implementation-080-linux-descriptors-origin-8bec668b.json)
preserve the ordered sequence checks and solver identity from the original
File replay. The raw report hash covers the saved JSON array of report,
package tables and build result. Only the fields needed for provenance are
included here. The [receipt](implementation-080-linux-descriptors.json)
and the 52 recorded attempts remain unchanged. The libc selection was
partially verified and native execution remained unchecked.

The original Debian 13 host built the unified-conformance server from
`e17fe973` with Rust 1.101.0 and `CARGO_PROFILE_DEV_DEBUG=0`. Generated
programs used Rust 1.85.1. Boogie's recorded executable hash identifies
the launcher at `/workspace/boogie/boogie`, which ran BoogieDriver.dll
from Boogie 3.5.5 through .NET 8.0.34. Z3 came from z3-solver 4.13.3.0.

The [descriptor check](../../tools/bootstrap/check_linux_descriptors.py)
hashes both complete rows, including the resolved Z3 path and mapped files.
[Run identity](../src/server/verification_runs.rs) also includes the server
binary digest and scalar tool identities. A fresh host can therefore produce
different digests with matching package versions. Under [ADR-069](../adr/069-package-verification-run-history.md),
fresh verification must use its actual tools and applicable premises.
This companion only reconstructs historical identities. It grants no reuse.

## Check the archived inputs

Run from the repository root on this companion revision with Python 3 and
liblz4. The independent reader checks the toolchain against every archived
run and the receipt's sorted run digest. No solver or build is invoked.

```sh
PYTHONPATH=draft/build/server/tests python3 -B - <<'PY'
from hashlib import sha256
import json
from current_named_selection_audit import DRAFT, fields, independent_decoder

def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()

base = DRAFT / "reports/implementation-080-linux-descriptors"
a = json.loads(base.with_name(base.name + "-origin-8bec668b.json").read_bytes())
raw = base.with_suffix(".json").read_bytes()
assert sha256(raw).hexdigest() == a["receipt_sha256"]
receipt = json.loads(raw)["libc"]
assert all(receipt[k] == v for k, v in a["libc"].items())
assert all(row["solver"] == a["toolchain"]["sequence_solver"] for row in a["sequence_checks"])
diagnostic = digest(a["sequence_checks"])
assert diagnostic == a["diagnostic"] == receipt["proof"]["diagnostic"]
toolchain = digest(["llmlang-verification-toolchain/v1", a["toolchain"]])
rows = fields(DRAFT / "packages/profiles/linux-descriptors/libc",
              "verification_runs", independent_decoder())
runs = sorted(tuple(row[k].decode() for k in (3, 5, 4)) for row in rows)
assert len(runs) == 52 and digest(runs) == receipt["runs"]
assert {run[1] for run in runs} == {toolchain} == {a["toolchain_digest"]}
print(diagnostic, toolchain, sep="\n")
PY
```
