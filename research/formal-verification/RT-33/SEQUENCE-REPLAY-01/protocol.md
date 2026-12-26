# SEQUENCE-REPLAY-01 · Negotiated workspace replay

Prospective partial test for [smt-32-37-integration c3](../../../research-management/registry/stage-2.json).
No registered observations. Require coordinator approval of the published
protocol commit and tree before collection.

[DAEMON-BOOL-01](../DAEMON-BOOL-01/REPORT.md) checked diagnostic clauses.
[REQUIRED-BOOL-01](../REQUIRED-BOOL-01/REPORT.md) gated one history row.
Can a [preview client](../../../../draft/build/server/boolean_replay.py)
negotiate the exact sequence profile, refuse insufficient evidence budgets
and withhold a local verdict when interrupted after one witness, while
distinguishing a stale revision from a successful replay? This decides
whether to retain the adapter for source-edit trials. The daemon may
already have recorded a preview when local cancellation occurs.

## Provenance and fixed inputs

- Original implementation `ae0fd73ddecce3f1a53542bf59aabc92a391f0d6` on
  `b307498fc398b81221df6a74e252b648e6c8c312`, replayed with cherry-pick -x
  as `805feb2bb2634bf760259b46f21d42ca600df922` on
  `a059d732f4d629e09a2e4cf010a732895e943311`. Both base trees are
  `0200659cf91461857f56fea887d37d481648044a`. Both implementation trees
  are `ef2e6c8b489a968eded4127811c7b36c9612962c`.
- Development checks already exercised positive, short-budget and malformed
  cases on these known inputs. This is a reproducibility and boundary check,
  with no held-out or population claim. Development executable SHA-256
  `2ae82d4aadf2a16eac4ce3a083ce510067410d15a0265ea2d9efc6c82b31bca5`.
- [Original wires and pins](../BOOL-WIRE-REFINEMENT-01/service.json)
  SHA-256 `d9e0b47162bee2e37cfec9d969ce460116429bc348b7ad83d0d392bcbbd71044`.
  [Typed inputs](../../../../draft/build/server/tests/boolean_replay_target.py)
  SHA-256 `1943038e0169001c9b85acb7e2faf989598140183ace9d6d5fea0a6325cc7d3b`.
  Import builtin, syscalls, darwin_io and stdlib from draft/packages in order.

## One pass

Use a clean checkout at the verified protocol SHA in PIN, Linux x86-64,
Rust 1.90.0, Python 3.11 or newer, Boogie 3.5.5 on .NET 8 and Z3 4.13.3.
Set BOOGIE and Z3 to absolute executable paths. Write all output outside
the checkout. Record versions, source and binary hashes, exit status,
stdout, stderr and elapsed wall time for each phase. No retries or
exclusions. Stop on missing prerequisites or incomplete capture.

```sh
export CARGO_PROFILE_DEV_DEBUG=0
timeout 1200 cargo build -j2 --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server || exit 1
timeout 900 python3 -B research/formal-verification/RT-33/SEQUENCE-REPLAY-01/collect.py "$PIN" "$PWD/draft/build/server/target/debug/llmlang-server" "$OUT/raw.jsonl.gz"
```

The [collector](collect.py) records five setup calls and 16 ordered jobs.
For first then zip, typed then wire, expect one tools/list and one
verify_workspace per case. Require the profile and proof format in the
schema, the original stream and subject pins, and revision zero except
for stale. Both client inputs use the same wire on MCP. In order expect

| Case | Server | Local outcome |
| --- | --- | --- |
| exact | one matching verified and rechecked run, no solver on that row | unsat with exact payload and 2 or 4 rows |
| short | BooleanReplayLimit at 1 or 3 rows | refused |
| cancel | same successful replay as exact | cancelled at poll 4 after one checked witness, no verdict or payload |
| stale | StaleRevision at revision 1 | refused |

## Independent decision

Within 120 seconds audit raw exchanges without importing client or daemon
code. Reject missing, reordered or duplicate events, mismatched identities,
extra successful rows for the requested run, and structured results on
errors. Recompute the query key as SHA-256 over compact JSON of format,
language version, registry digest and exact wire. Compare the base64-decoded
returned certificate with the published payload and stdlib run selected by
run ID and obligation hash. Check all witness bytes are zero selecting the
sole assertion. For each wire send its original declarations and assertion
plus a newline and (check-sat) to a fresh Z3 -in -smt2 process with a
10-second limit. Require exit zero and only unsat. As a negative control
replace the last witness with 255 in a copy and require audit rejection.

Report coverage, disagreements, false admissions, wall and per-call costs
separately. Any divergence blocks promotion. Missing evidence is inconclusive.
Even full agreement leaves c3 open for a native typed interface, in-solver
cancellation, other theories and command profiles. Source lowering, build,
host and solver remain trusted. No commit policy, ADR or registry change.
