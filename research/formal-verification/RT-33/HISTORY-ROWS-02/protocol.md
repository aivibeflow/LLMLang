# HISTORY-ROWS-02 · Can the editor acquire and commit current history?

Prospective prerequisite for [smt-32-37-integration c3](../../../research-management/registry/stage-2.json)
on draft #1106. No observation, adoption or criterion closure. Preserve the
[inconclusive first control](../HISTORY-ROWS-01/REPORT.md) and its logs.
An editor needs to know whether ordinary verification after a revision
change yields pinnable, independently checkable history before trying
recovery from a short aggregate reservation. This run decides only whether
to propose that comparison.

## Scope and source review

[Editing](../../../../draft/src/server/changes.rs) clears the tables for
this edition. The selection participates in the
[projection input](../../../../draft/src/server/verification_runs.rs).
Unpinned verification after the edit can [issue](../../../../draft/src/server/boolean_certificates.rs)
and [record](../../../../draft/src/server/lib.rs) local history.
A second ordinary preview can expose the run and obligation identities.
A run ID alone binds no certificate bytes. Require agreement with independent
wire checks, exact publication and the issued run set.

[PR #1069's selected fresh sequence route](https://github.com/aivibeflow/LLMLang/commit/a79be72f62442d50dc14203dc99ae02d2f343df0)
already bypasses cached evidence on explicit selections. Its reviewed head
4a8412d75a43851af5bbcf26f53114dfe1159cf2 has a different preview contract
from this draft. No shared implementation, import, retarget or dependency on
that work. This control uses a fresh state and the draft's existing public API.

[Admission](../../../../draft/src/server/boolean_requirement.rs) checks
the selected wire before verification. [Sequence solving](../../../../draft/src/server/sequence_proof.rs)
reserves each eligible full domain before replay, even on failed witness
checks. Duplicate wires can bypass another replay. Six is specific to two
single candidates. The request-thread guard restores the previous meter on
return or error. This does not bound solver work. [Local cancellation](../SEQUENCE-REPLAY-01/REPORT.md)
can occur after preview publication. No daemon interruption, rollback,
concurrency, client negotiation or recovery from exhaustion is tested here.

## Fixed roster

[Inputs](manifest.json) bind all draft sources, lockfile, package snapshots,
original subjects, independent checker and changes. [Driver](control.py)
runs once over loopback HTTP MCP in a disposable directory. Fresh IDs,
paths and timings are observations. Select only the unique body row for
each named implementation. Never patch or import fabricated history.

```mermaid
flowchart LR
    A[Import stdlib] --> B[Edit version]
    B --> C[Issue then discover]
    C --> D[Pin each run and reject stale IDs]
    D --> E[Commit and inspect publication]
    E --> F[Reopen and rebind first]
    F --> G[Check counterexample and reject old pin]
```

Only the positive revision may publish. The changed body returns None on
a yield. Its independently transcribed assertion has a counterexample at
yielded=true. Each transition stops on its first unmet precondition.

1. Import four packages in manifest order. Open stdlib at zero, set the
   new version at revision one, require a vacant destination. Verify twice
   without pins. First require solver checks, generated complete certificates,
   no reuse, independently computed digest and exact sole-assertion witness
   on each domain. Run fresh Z3 once per original stream, both UNSAT.
   Discover two new run IDs from the second preview. Require both in the first
   issuance, neither imported, both obligation hashes changed.
2. For first then zip require exact preview replay of both rows with no solver
   checks, two then four selected rows and six aggregate rows on each request.
   Substitute only the imported run ID into each current pin. Require
   RequiredEvidenceMissing, no structured reply and complete stored report
   equality after each refusal. Successful unmetered discovery and mandatory
   commit verification must omit the meter and replay the same proofs.
3. Commit once with only workspace and expected revision. Check the stored
   report, committed workspace, metadata, path, revision, snapshot, stats,
   recomputed run and obligation hashes and exact published certificates.
   Reopen that snapshot and edit the actual binding and version. Require the
   changed implementation and digest, a solver-checked UNKNOWN without
   certificate or replay, and SAT with yielded asserted. Require the previous
   first pin to fail with the same error and preserve the changed report.
   This last refusal alone cannot distinguish a failed report from a pin miss.
   The two one-field substitutions isolate stale identity on a valid report.

One daemon, 22 application RPCs (4 imports, 2 opens, 2 edits, 8 previews,
4 reads, 1 commit, 1 inspection), excluding initialization. Three independent
Z3 processes, each capped at 10 s. Cap each RPC at 120 s and the entire
attempt at 600 s plus 3 s to kill. No retries, exclusions or substitutions.
Retain the raw ordered requests/replies, publication, solver output, elapsed
time, stderr, status and hashes including any failed prefix. Trust the local
build, OS, transport capture and tool installations. Context hash inputs
are supplied by publication, with no independent whole-program projection.

Stale acceptance, false verification, wrong replay or altered stored evidence
reject this workflow. Missing prerequisites, unmet positive controls, timeouts
or incomplete capture leave feasibility inconclusive. Only complete agreement
admits designing a separately registered control/refusal pair. No statistical
inference. Independent review must check the retained transcript before use.

## Execution gate

Use the published commit and tree confirmed by the coordinator, a clean
checkout and the retained locked Linux x86-64 Rust 1.85.1 build. Build inputs
are the manifest's draft tree and language components at the named parent.
Build separately with CARGO_PROFILE_DEV_DEBUG=0 and CARGO_INCREMENTAL=0,
a fresh external CARGO_TARGET_DIR, and
`timeout 600 cargo build --locked --offline -j 2 --bin llmlang-server --manifest-path draft/build/server/Cargo.toml`.
Retain the build log. Confirm the binary SHA-256 with the coordinator before
collection. PIN, TREE, BIN_SHA, BIN and OUT are confirmed identifiers,
absolute binary path and new absolute sibling evidence directory.

```sh
set -eu
D=research/formal-verification/RT-33/HISTORY-ROWS-02
test "$(git rev-parse HEAD)" = "$PIN"
test "$(git rev-parse HEAD^{tree})" = "$TREE"
test -z "$(git status --porcelain)"
test "$(sha256sum "$BIN" | cut -d' ' -f1)" = "$BIN_SHA"
test "$(df -Pk .. | awk 'END {print $4}')" -ge 524288
mkdir "$OUT"
export Z3="$(command -v z3)" BOOGIE="$(command -v boogie)"
date -u +%FT%T.%NZ >"$OUT/start.utc"
rc=0
timeout -k 3 600 python3 -B "$D/control.py" "$PIN" "$BIN" >"$OUT/raw.jsonl" 2>"$OUT/stderr" || rc=$?
date -u +%FT%T.%NZ >"$OUT/end.utc"
echo "$rc" >"$OUT/status"
(cd "$OUT" && sha256sum start.utc raw.jsonl stderr end.utc status >SHA256SUMS)
exit "$rc"
```
