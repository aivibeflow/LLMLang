# HISTORY-ROWS-02 · Edited stdlib produced reusable local history

[smt-32-37-integration c3](../../../research-management/registry/stage-2.json)
remains open. **The feasibility prerequisite passed in one local session.**
An editor could issue current proofs after invalidation, discover their IDs,
require their exact replay and commit the edited revision. The complete report
was **PARTIALLY_VERIFIED** throughout the positive arm. Only the two selected
Boolean body rows were examined for this proof claim.

## Chronology and scope

The [previous control](../HISTORY-ROWS-01/REPORT.md) remains inconclusive.
It submitted a pin from before an edit. This attempt used ordinary verification
twice after the edit, without changing the server or bypassing commit verification.
See the [registered flow](protocol.md#fixed-roster), [inputs](manifest.json)
and [driver](control.py). This is a local experiment on #1106. It uses no
selected fresh-proof API from #1069.

On 2026-12-27 UTC the [registration](https://github.com/aivibeflow/LLMLang/commit/f1ffeee8a85128df54a8278a5b9c78a2f9158090)
was committed at 16:54:17, directly on
e6e790707fa9339bcc724f8475091c338e478392. The retained [locked build](evidence/history02-build.log)
started during protocol preparation with the same draft tree, finished in
219 s with seven warnings and produced SHA-256
`81691767a375ac35de9872d37927cb39bb4c74a497c014daad919ea66b1dbc4e`.
The coordinator confirmed the published commit, tree, binary and single
attempt before the [16:58:01 preflight](evidence/history02-preflight.log.gz).
The confirmation message has no timestamp in the capture. The remote and
clean checkout, parent, tree, four Git inputs, manifest, binary and three
tool hashes matched. The host and dependency installation remain trusted.

The registered shell ran once from /workspace/history, with the retained
/workspace/history02-build/debug/llmlang-server binary and new output directory
/workspace/history02-run. [Start](evidence/start.utc) 16:58:03.962385495,
[end](evidence/end.utc) 16:58:41.510409873, elapsed 37.548024378 s of 600 s,
[exit 0](evidence/status), [empty stderr](evidence/stderr). All 22 application
RPCs returned in 35.369338372 s summed, maximum 7.806588059 s of 120 s per
request. Three independent Z3 calls completed under the 10 s limit. The third
call has no separate elapsed field. No retries, substitutions or exclusions.

## Observation and independent offline check

The table references one-based lines in the decompressed [ordered capture](evidence/raw.jsonl.gz).
The [offline audit](audit.py) was written after collection and uses no collector,
client or solver. It derives pins from published certificates before comparing
with daemon replies and the driver's final summary. This is an independent
calculation by the same worker. External reviewer sign-off remains separate.

| Lines | Checks | Observed result |
| --- | --- | --- |
| 1–13 | Four imports, open, set version | Revision 1 of stdlib 0.9.42-history02 |
| 14–19 | Issue, discover, two independent queries | Both body rows solver-checked and generated, then locally rechecked. Z3 returned UNSAT twice. Both run IDs and obligation hashes changed. |
| 20–31 | Two exact requests, two one-field stale substitutions and two reads | Selected limits 2 and 4. Each success reserved 6 aggregate rows. Both imported IDs produced RequiredEvidenceMissing and preserved the complete report. |
| 32–38 | Ordinary commit, read, inspect and local publication | Both exact pins rechecked with solver checks avoided. No inherited meter. Snapshot, version, published proof bytes, run and obligation hashes agreed. |
| 39–45 | Reopen, rebind first to return None on yield, verify, independent query | New body digest, solver-checked UNKNOWN with countermodel and no certificate. Z3 returned SAT with yielded asserted. |
| 46–50 | Prior first pin, read and summary | RequiredEvidenceMissing, unchanged negative report. Final pin set matched the package-derived identities. |

The changed workspace still listed the prior implementation. Checking only
the predicate name could confuse it with the new body. The audit selects the
new implementation identity and body kind. The final refusal alone cannot
isolate pin mismatch from overall verification failure. The two one-field
controls on the successful report do isolate stale IDs.

Run from the repository root to check the [raw hashes](evidence/SHA256SUMS)
and reproduce the [result and exact pins](evidence/audit.json). The original
4,876,893-byte JSONL is stored losslessly with gzip -n. Its SHA-256 is
`a8d65ea228af4fa0dea14166e5f20d84972b2812dcefe8fd1638475ab316a523`.

```sh
D=research/formal-verification/RT-33/HISTORY-ROWS-02
python3 -B "$D/audit.py" | diff -u "$D/evidence/audit.json" -
```

The checked transcript establishes agreement for this binding, two certificates
and one local publication. It trusts capture, the supplied context hashes and
the mapping of solver inputs to recorded outputs. It does not independently
reconstruct all projection inputs or prove source lowering. The new source
stream is the counterexample control. Positive wires were unchanged.

After independent review, the next decision is whether to register a separate
matched comparison using per-arm freshly discovered identities and an aggregate
shortfall before commit. No exhaustion, cancellation, recovery, concurrency or
equivalence result follows from this run. No registry or policy change.
