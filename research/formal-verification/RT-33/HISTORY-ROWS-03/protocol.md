# HISTORY-ROWS-03 · Can an editor recover after a refused history reservation?

Prospective matched pair for [smt-32-37-integration c3](../../../research-management/registry/stage-2.json).
No measurements. The coordinator reported independent sign-off on the
[editable-history prerequisite](../HISTORY-ROWS-02/REPORT.md) only. Execution requires separate
coordinator confirmation of this public protocol commit, tree, manifest and
retained server. If review changes the basis, stop and register a replacement.

## Decision and limits

Should an editor keep using the same HTTP MCP session and revision after
Boolean replay runs out of rows? A failed comparison precludes recommending
that workflow. [HISTORY-ROWS-01](../HISTORY-ROWS-01/REPORT.md) stopped at
an invalidated imported pin. HISTORY-ROWS-02 established a feasible edit
and two newly issued identities, with PARTIALLY_VERIFIED package status.
It never imposed a short aggregate limit. This comparison holds the edit,
original wires and typed first request fixed. Run IDs must come from each arm.
There is no replay of the earlier negative source change or fresh oracle
study over the same formulas.

The [typed client](../../../../draft/build/server/boolean_replay.py) takes a
Subject and a Query, negotiates tools/list, checks the obligation identity
and submits verify_workspace with required_boolean_replay. Its query contains
profile sequence-bool/v1, exact SMT-LIB wire, rows and history_rows.
The typed tree is local. The daemon receives the wire. Schema discovery
and exact original whitespace are required. [Admission](../../../../draft/src/server/boolean_requirement.rs)
checks the selected domain at preflight. [Sequence solving](../../../../draft/src/server/sequence_proof.rs)
reserves whole Boolean candidate domains before replay, with potential
duplicate-wire reuse. These two eligible bodies require 2 + 4 reserved rows.
The aggregate meter excludes new issuance, other solvers and local evaluation.
A refusal exposes no exact reservation total or execution trace. Ordinary
[commit](../../../../draft/src/server/lib.rs) must verify again with no pin
or inherited meter. The test checks observable behavior, without assuming
the request thread stays fixed across calls.

## Frozen design

Use [manifest](manifest.json) and [collector](collect.py) unmodified. Its
parent pins the draft tree including both package and client code, registry
digest input, [typed queries](../../../../draft/build/server/tests/boolean_replay_target.py),
[original wires](../BOOL-WIRE-REFINEMENT-01/service.json), prior checker,
and complete HISTORY-ROWS-02 tree. Use the exact retained binary only.
The two checked contexts come from the prior publication's obligation rows
selected via its audit. The same version edit on the same snapshot is
intentional. Any context mismatch prevents comparison, with no fallback to
a prior run, changed version or forced selection.

Run control then exhaustion, each in a fresh temporary daemon-owned directory
and a single connection. Import builtin, syscalls, darwin_io and stdlib in
order. Open revision zero, edit to 0.9.42-history02 at revision one, require
vacant publication path. Two unpinned previews must first issue and then
discover both proofs. Require fresh solver checks, generated exact witnesses,
matching current obligations, run IDs from the issuance distinct from imported
and prior IDs, disjoint across arms. Discovery must recheck both with no
solver call on those rows. Read back its full report and inspect the open
workspace. These ten calls establish the baseline per arm.

| Step | Client input | Selected rows | Aggregate rows | Required client and daemon outcome |
| --- | --- | ---: | ---: | --- |
| domain | typed first + original wire | 1 | 6 | refused, BooleanReplayLimit |
| exact | typed first + original wire | 2 | 6 | locally checked unsat, two selected rows, six reserved, both pins replayed |
| aggregate | original zip wire only | 4 | 5 | refused, BooleanHistoryLimit |

Both arms make the first two steps. Each step discovers the schema, sends
the preview, reads the report and inspects the workspace. The first refusal
must preserve the unmetered discovery report. The exact preview then tests
recovery at both thresholds and must replace the stored report with the full
metered reply. Require the complete open workspace view unchanged on these
observations, with the destination absent.

Only the exhaustion arm adds schema discovery and the zip preview, omitting
the optional typed argument so the client decodes the original wire. The
selected cap fits zip. The aggregate cap falls one short of the exact total.
Both arms now read the complete report again, requiring equality with the
successful typed preview, and immediately commit. No intervening verification,
inspection or edit can reset the meter or replace the stored report. This
tests recovery through mandatory commit after aggregate refusal. Bounded
preview recovery after aggregate refusal is outside the pair.

```mermaid
flowchart LR
  A[Fresh discovery] --> B[Selected first domain short]
  B --> C[Exact typed first recovery]
  C -->|control| D[Read same report]
  C -->|exhaustion| E[Wire zip aggregate short]
  E --> F[Read same report]
  D --> G[Mandatory commit]
  F --> H[Mandatory commit]
```

After each refusal require exactly the stated code, no structured result,
and the entire previous parsed report unchanged. This does not imply rollback
of private cache writes or equality of hidden state. There is no open workspace
inspection between aggregate refusal and commit.
Both arms end with commit_workspace using only workspace_id and expected_revision,
a stored report read and an inspection. Require successful verification,
same package status across arms, both exact local certificates rechecked
without solver checks, no boolean_history_rows field on commit or discovery,
and matching commit stats, committed state, revision, path, snapshot and
published package metadata within each arm. Require both current published
obligations, run identities, statuses and proof bytes. Time-dependent run
IDs and snapshots need not match between arms.

## Audit and stopping rules

Retain every ordered request, reply, duration, local result, publication,
stdout prefix, stderr, status and wall timestamps. A separate offline audit
must consume the raw data without the collector or client. Reject duplicate
keys or extra/missing events. Check the fixed roster and request arguments,
schemas, text and structured success agreement, error codes, local verdicts,
report equality, views and publication. Derive pins from each publication,
recompute obligation and run hashes, wire keys and exact witness bytes for
the pinned sole assertions, and check both replay rows and issued IDs across
the complete sequence. Trust the prior reviewed source interpretation,
context basis, local host and transport capture. No additional live calls,
solver process for independent evaluation or new proof-coverage claim.

A false acceptance, swapped refusal class, changed recorded report or view,
wrong proof, recovery failure on valid inputs, divergent commit or inherited
meter falsifies the workflow for this trace. Missing prerequisites, malformed
capture, infrastructure failure or timeout leave the pair inconclusive.
Preserve any known falsifier even on early termination. Stop at first detected
mismatch. Never retry, substitute or drop a case. Only two complete audited
arms support this specific comparison. Report counts, elapsed and RPC times,
missing units, exact statuses and disagreements. No timing inference.

One attempt of 600 seconds total plus at most three seconds for forced
termination, 120 seconds per RPC, two daemons sequentially. Excluding MCP
initialization, control has 10 + 8 + 1 + 3 = 22 calls and exhaustion has
10 + 8 + 2 + 1 + 3 = 24. No full suite or auxiliary solver runs. The earlier
22-call feasibility observation took 37.55 s. Reserve 512 MiB free.
Run below only with confirmed PIN, TREE and MANIFEST_SHA, retained BIN
absolute path and new OUT absolute sibling directory.

```sh
set -eu
D=research/formal-verification/RT-33/HISTORY-ROWS-03
test "$(git rev-parse HEAD)" = "$PIN"
test "$(git rev-parse HEAD^{tree})" = "$TREE"
test "$(git ls-remote origin refs/heads/wave3/rt33-history-sequence | cut -f1)" = "$PIN"
test -z "$(git status --porcelain)"
test "$(sha256sum "$D/manifest.json" | cut -d' ' -f1)" = "$MANIFEST_SHA"
test "$(sha256sum "$BIN" | cut -d' ' -f1)" = 81691767a375ac35de9872d37927cb39bb4c74a497c014daad919ea66b1dbc4e
test "$(df -Pk .. | awk 'END {print $4}')" -ge 524288
export Z3="$(command -v z3)" BOOGIE="$(command -v boogie)"
mkdir "$OUT"
date -u +%FT%T.%NZ >"$OUT/start.utc"
rc=0
timeout -k 3 600 python3 -B "$D/collect.py" "$PIN" "$BIN" >"$OUT/raw.jsonl" 2>"$OUT/stderr" || rc=$?
date -u +%FT%T.%NZ >"$OUT/end.utc"
echo "$rc" >"$OUT/status"
(cd "$OUT" && sha256sum start.utc raw.jsonl stderr end.utc status >SHA256SUMS)
exit "$rc"
```

## Cancellation prerequisite and outstanding c3 scope

[Prior client cancellation](../SEQUENCE-REPLAY-01/REPORT.md) interrupted
local checking after the daemon could already have published a preview.
The callback polls before dispatch and during local inspection. Repeating
it would not establish server interruption. The [MCP handler](../../../../draft/src/server/main.rs#L194)
handles notifications/initialized and ignores other notifications in that
branch. The separate boolean_session cursor has no workspace admission.
Neither a disconnected client nor a timed-out process establishes cancellation.

A genuine in-flight test first needs request-ID-scoped cancellation delivered
while verification runs, a cooperative stop at a replay boundary, a defined
race with publishing the report, and observable acknowledgment distinguishing
interruption from completion. It also needs a reliable way to establish
the request was in flight before cancellation. No such workspace contract
is introduced here. c3 remains open for that behavior and broader typed
and supported SMT-LIB round trips, resource coverage and session behavior
outside this single synchronous profile. No registry or production edits.
