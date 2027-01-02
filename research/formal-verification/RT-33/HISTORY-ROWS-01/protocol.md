# HISTORY-ROWS-01 · Does a refused preview affect the next commit?

Prospective partial test for [smt-32-37-integration c3](../../../research-management/registry/stage-2.json).
No observations authorized by this document. The coordinator must approve
the exact published protocol SHA and tree before collection. Use only
the isolated branch research/smt-history-2e7c224c. No shared branch update,
external package publication or criterion closure.

## Decision and prior evidence

An IDE using the [preview API](../../../../draft/build/server/boolean_replay.py)
needs to decide whether it can keep its existing workspace and last
report after Boolean history budget exhaustion and request an ordinary
commit on that revision. [SEQUENCE-REPLAY-01](../SEQUENCE-REPLAY-01/REPORT.md)
showed that local cancellation can follow successful preview recording.
[Development](DEVELOPMENT.md) checked five versus six and recovery on
another preview. Neither tested stored report identity across refusal
and subsequent commit-time rechecking. This is one paired comparison
on known inputs. No held-out, general performance or population claim.

## Frozen subject and environment

The GitHub connector recreated the [source commit](https://github.com/aivibeflow/LLMLang/commit/69dc5e0fa7999622ac15535e13259ff95d8aa298)
with a new commit identity. The original tested commit object content is
[preserved](dev/tested.commit). Verify it with
`git hash-object -t commit "$D/dev/tested.commit"`, expected
2e7c224c90312c1d97c66507f1cf26d24f494c4c. Both source trees are
540b4209772a6941555bca1bdf28305083e78b96 on the same f694e616 base.
[Development artifacts](https://github.com/aivibeflow/LLMLang/commit/34568ae32440d5d46daace424f62cb7ba64dcc4d)
have tree 7ef80510887c67521e98866f7fd8dbf301ca7dc5.

Use the [manifest](manifest.json), [dependency hashes](dev/dependencies.sha256)
and retained executable only. Linux x86-64, Python 3.12.16, rustc 1.85.1
cached dependency build without optional features, Boogie 3.5.5 on .NET
8.0.22 and Z3 4.13.3. Executable SHA-256
56bd62270d42e150bcd7d2189f90bc1f732621f46f55f069b5025c6acf0b849b.
The server, build cache, host, source lowering, package history, filesystem
and capture remain trusted. No rebuild substitution. Stop on missing
dependencies, pin drift, unclean checkout or insufficient disk space.

## One pair in fixed order

Use two fresh loopback daemons with separate temporary state and one
client each. Import builtin, syscalls, darwin_io, stdlib from draft/packages.
Open the imported snapshot. In each daemon change only the binding version
from 0.9.42 to 0.9.42-history-2e7c224c via set_version. The new local
label avoids reusing an imported binding version for changed history under
[check_binding_version](../../../../draft/src/server/lib.rs). No source,
assertion, contract, dependency, pin or witness is invented. If the edit
invalidates the known evidence, preserve that failure and stop.

1. Control and then refusal arm each request typed first with its exact
   original SMT-LIB stream, selected cap two and aggregate cap six at
   revision one. Check local UNSAT and read back the stored report.
2. Only the refusal arm submits zip using the original SMT-LIB stream
   without a typed argument, selected cap four and aggregate cap five.
   Require BooleanHistoryLimit without structured evidence. The selected
   budget fits. A new refusal must be caused by the aggregate limit.
3. Read the same report URI again. Require equality of complete parsed
   JSON with the initial successful preview. Immediately call ordinary
   commit_workspace with only workspace ID and expected revision. Read
   its stored report and inspect the workspace. Retain package metadata,
   obligations and runs from the temporary daemon-owned publication.
   No other verification or intervening edits. Commit is strictly local.

Two successful previews plus one expected refusal, two commit attempts,
six report reads and two workspace inspections. Each arm has six setup
calls. Including three schema requests this gives 28 application RPCs
(13 control, 15 refusal), excluding MCP initialization. Retain both
outcomes, failures, partial captures and timeouts. No retries or exclusions.

## Independent decision

[Audit](audit.py) reads the ordered transcript without importing the
[collector](collect.py) or client. It reuses pinned independent input
and certificate checks from [the prior audit](../SEQUENCE-REPLAY-01/audit.py).
Recompute the exact keys, bind both run and obligation records, verify
the original witness bytes select the sole assertion, and check both
original wires with fresh Z3 processes. Domains of two and four imply six
reserved rows. The counter measures reserved domains, including a full
domain for an early failed witness. No actual per-witness CPU or failure
counter is exposed. A five-row refusal supplies no exact work total.

Require exact requests, response and local verdict agreement, prior report
preservation, six reserved rows on successful previews, matching commit
status, no inherited meter on either commit, and verified rechecked
replay of both exact historical certificates with no solver check on
those rows in preview and commit. Check stored commit stats against the
commit reply, committed workspace and package identities within each arm
and exact published history records for both obligations. Time-dependent
other runs can produce different snapshot IDs between arms. No assertion
of equal unrelated cache state, no rollback guarantee for proof caches,
no in-flight cancellation, native typed daemon transport, concurrent
session or whole-verification resource claim.

Require the audit to reject seven offline alterations of the captured
records. Omit or duplicate the final publication, change the commit
revision, swap the requested run, change the client verdict alone,
inject a commit meter or change the stored preview counter. These
checks use no additional daemon calls, task inputs or solver queries.

Any incorrect acceptance, report replacement on refusal, wrong replay,
commit divergence or leaked meter rejects relying on this recovery path.
Missing prerequisites, malformed capture or failed audit infrastructure
leave the comparison inconclusive. Only complete agreement supports this
specific workflow. Report costs and disagreements by arm, separately
listing unavailable units. No general checker or policy conclusion.

## Authorized execution only

Set PIN and TREE to the coordinator-confirmed public protocol commit and
tree. Use a clean checkout beside the retained dependencies. OUT must be
a new absolute directory outside the checkout. Save phase exit status,
elapsed time, stderr and stdout, including unsuccessful attempts. Reserve
at least 256 MiB free. One 600 s collection including dependency checks,
120 s per RPC within it, one 120 s audit including two 10 s Z3 calls.
Allow up to three additional seconds for forced shutdown per timed-out phase. No development rerun.

```sh
set -eu
D=research/formal-verification/RT-33/HISTORY-ROWS-01
test "$(git rev-parse HEAD)" = "$PIN"
test "$(git rev-parse 'HEAD^{tree}')" = "$TREE"
test -z "$(git status --porcelain)"
test "$(df -Pk .. | awk 'END {print $4}')" -ge 262144
mkdir "$OUT"
export PATH="$PWD/../vcg-deps/bin:$PATH"
export BOOGIE="$PWD/../vcg-deps/bin/boogie" Z3="$PWD/../vcg-deps/z3/bin/z3"
export CARGO_HOME="$PWD/../rt35-guard-crates" CARGO_TARGET_DIR="$PWD/../smt3-build"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
python3 -B "$D/phase.py" "$OUT" collect 600 "$PIN"
python3 -B "$D/phase.py" "$OUT" audit 120 "$PIN"
```
