# RT-33 · FORWARDED-PUBLIC-DOMAIN-02

Prospective amendment to [V1](../FORWARDED-PUBLIC-DOMAIN-01/protocol.md)
for `backend-claim-correspondence/c4`. Preserve the [failed launch](../FORWARDED-PUBLIC-DOMAIN-01/REPORT.md)
and its original checkpoint unchanged. No criterion change or experimental
observations here. V1 stopped before the first RPC. V2 changes state setup
and its evidence only. No permission relaxation or global umask change.

## Environmental qualification before registration

One setup-only run on PR #1098 at `23a15665b1d281e2a7ef8259635b8c2ab37ec053`
used [setup_check.py](setup_check.py) with this command from the repository root.
Its [receipt](setup.json) is development evidence, outside the experimental
budget. This script was written locally before running the check. No fixture,
study runner or solver query was executed.

```sh
Q=/workspace/scratch/rt11-qualification-58a180fd
D=research/formal-verification/RT-33/FORWARDED-PUBLIC-DOMAIN-02
timeout -k 5s 45s sh "$Q/with-tools.sh" python3 -B "$D/setup_check.py"
```

The empty JSON state directory had owner and effective UID 1000 and mode
0700 before startup and after shutdown. MCP initialization and its initialized
notification completed on loopback with protocol 2025-11-25. The stock
[daemon helper](../../../../draft/build/server/tests/mcp_test_daemon.py)
asserted a normal exit and empty stdout. The command exited 0 and recorded
936952480 ns internally. This establishes neither verification nor package
import. No token or endpoint is archived.

Pin the [original qualified build](../../../toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01/qualified-build.json)
from `023c590405e6527689e015389b48e3b2ae882f51` and draft tree
`42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`. Require the setup receipt's
exact paths and SHA-256 values for the server, Boogie, BoogieDriver.dll,
Z3, dotnet, Python, launcher, sh, timeout, cp and tee. The launcher supplies
the isolated environment. Require the same Python version. Retain V1's
Boogie and solver observers. No setup-only daemon is rerun within V2.

## Frozen test and gates

Inherit V1's full question, five-version order, [body records](../FORWARDED-PUBLIC-DOMAIN-01/inputs.json),
[operations](../FORWARDED-PUBLIC-DOMAIN-01/operations.json), arithmetic
oracle, hits, counterexample, publication rule, comparison, stopping rule
and limitations from registration `5320897c6166566d369ac4dc0012a422824bfaf4`.
In particular, warm first full hits must be 0, 1, 1, 0, 1 and fresh first
full hits all zero. Only version 4 must refuse both previews and commit
at argument zero. Partial reuse cannot count as full reuse.

[Runner](run.py) creates each empty state directory explicitly with 0700.
Before each daemon launch, persist lstat mode, owner, effective UID,
directory status and emptiness. Require the qualified UID and mode, record
MCP initialization and check the same mode and owner after shutdown.
One warm, five author and five fresh directories per series are mandatory.
[Audit](audit.py) checks all eleven paths against the ordered lanes per
series and rejects mode and owner substitutions on both archives before
running the [entire original oracle](../FORWARDED-PUBLIC-DOMAIN-01/audit.py)
with its nine controls unchanged. Any setup check failure is inconclusive.
Global c4 remains open even on success.

## Budget and reproduction

Only after confirming published registration R by full SHA and ancestry in
PR #1098, use two separate clean detached worktrees at R. Use Q and D above
and a new absolute OUT outside either worktree. Each command runs once.
Retain status, duration, stdout, stderr, raw checkpoints and file hashes.
Stop at any process failure or timeout. No retry, rebuild or amendment in place.

```sh
timeout -k 5s 300s sh "$Q/with-tools.sh" python3 -B "$D/run.py" "$R" first "$OUT/first.json.gz"
# Change to the second clean worktree at R.
timeout -k 5s 300s sh "$Q/with-tools.sh" python3 -B "$D/run.py" "$R" clean "$OUT/clean.json.gz"
timeout -k 5s 120s sh "$Q/with-tools.sh" python3 -B "$D/audit.py" "$R" "$OUT/first.json.gz" "$OUT/clean.json.gz"
```
