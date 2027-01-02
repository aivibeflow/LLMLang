# POB-006 — ordinary cleanup subject for one user-defined abstract owner

**Stage 1:** `contract-corpus-routing/c3` remains open; original POB-006 O1 has no exact checked ordinary role.  
**Baseline:** `848245533bd2979ae7fc65f5af3157510a13f7b8`.  
**New scope:** one named in-memory owner, a pure disposer, and ordinary required verification and publication. No runtime execution.

## Difference from earlier evidence

The [symbolic cleanup study](../POB006-SYMBOLIC-CLEANUP.md) checks the narrowly admitted reserved stdlib terminal File provider and a detached abstract projection. The [emitted MIR study](../POB006-EMITTED-MIR.md) relates actual outputs and compiler Drop edges for the original descriptor workload. The [RT-03 composed source study](../../../language-design/RT-03/RT03-EXACT-COMPOSED-SOURCE-ROUTE-02/REPORT.md) finds a different frontend limit on cross-call, async, termination and cleanup corridors. Here there are no descriptor operations, FFI, imported disposal semantics, target-specific provider, process cases, exceptions, callbacks, multiple owners, or native execution. We ask only whether the ordinary planner can identify and *check* the local cleanup of a user-defined named owner without those complications.

The [frozen fixtures](subjects.json), [protocol](protocol.json), [pinned prior material](original-blobs.json), [oracle](oracle.py) and [ordinary runner](probe.py) were published at [cde329f4](https://github.com/aivibeflow/LLMLang/commit/cde329f4858303863e3c79e8a24bdfecff5e85e4) before live requests. Both new cleanup subjects construct a single noncopyable `Token` with `live=1`, then return 7 through either a normal branch or a source-level early-return branch. The two stages compare the same scalar postcondition. Only the named associated disposer changes: assignment `live=0` for retirement versus retaining `live=1`. The [independent abstract expectations](oracle.json) say the latter does not retire the owner even if the disposer is called. That is a fixture-level interpretation, not a checked implementation or physical resource observation. We submit neither an observer nor a manually written substitute proof of lifecycle.

## Observations

| Ordinary case | Actual preview roles and outcome | Proof inputs, preview / commit | Required commit |
| --- | --- | --- | --- |
| No-record scalar control | VERIFIED | Boogie 1 / 1; direct Z3 0 / 0 | Published in disposable catalog |
| Noncopyable Token, no cleanup declaration | UNSUPPORTED for body and public refinement | Both 0 / 0 | VerificationFailed |
| Token with retiring named disposer | Same body/public refusals plus exactly one `structure_cleanup` row | Both 0 / 0 | VerificationFailed |
| Token with retaining named disposer | Same body/public refusals plus exactly one `structure_cleanup` row | Both 0 / 0 | VerificationFailed |

All four subjects author and read back. The additional exact cleanup diagnostic says `the verifier cannot model implicit structure cleanup`. The archived row identifies the caller implementation and Token record, not the disposer or transition relation. The caller and Token IDs are unchanged between the last two rows, while the declared associated disposer has a different stored implementation ID and body. Thus the observed `structure_cleanup` row is a source-derived **unmodeled subject**, not an emitted, checked O1 theorem or a discriminator between the two disposal outcomes. The underlying scalar owner-shaped body already has a separate proof limitation without cleanup; failed commit is not attributable solely to the added cleanup diagnostic. No semantic counterexample was emitted for either unsupported owner.

Both seed captures used genuine Boogie 3.5.5 and Z3 4.13.3 forwarding observers. The genuine scalar baseline exercised Boogie. The exact maintained `draft` tree is identical to the [fresh stock Toolchain build](../POB028-DETACHED-FRAME-01/build-inputs.txt); the fixture did not disable or replace verifier capabilities. See [seed 37](observations-37.json), [seed 91](observations-91.json), and [compared roles and bytes](summary.json). Only the positive catalog's local package path is projected out.

## Narrow implementation gap

The [ordinary planner](../../../../draft/src/server/lib.rs#L1790-L1821) already records reachability of a type with declared cleanup under the behavioral proof root. The [supplemental maintained provider route](../../../../draft/src/server/native/provider_cleanup.rs#L52-L67) is specific to the reserved stock stdlib provider and cannot discharge this user-defined local Token. The next smallest supported implementation would need a typed local-owner lifetime model that binds the exact named disposer and lowers the cleanup edge from **both** normal and explicit early exits. Only then can it emit a selected-source retirement obligation and compare the pair for the intended reason. It also needs supported generation for the neighboring owner-shaped body/public roles; a return proof, opaque cleanup reachability marker, or prior runtime release event cannot discharge lifecycle O1. The three-owner original scope, transfer, unwinding, and primitive guarantees would still require their own exact coverage.

## Reproduce

Use the pinned Linux x86-64 stock server and genuine Boogie/Z3 paths. The owner programs are not compiled to or run as native artifacts; only the already-built server and named proof tools execute. With the two exact revisions available in the source repository:

~~~sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-LOCAL-ABSTRACT-OWNER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/probe.py" "$PWD" "$LLMLANG_SERVER" \
    "$out/catalog-$seed" "$out/observations-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/observations-37.json" "$out/observations-91.json" \
  | cmp "$study/summary.json" -
~~~

The independent reference and archived evidence checker reproduce under Python seeds 37 and 91. No production or shared registry edits, and no duplicate original process case.
