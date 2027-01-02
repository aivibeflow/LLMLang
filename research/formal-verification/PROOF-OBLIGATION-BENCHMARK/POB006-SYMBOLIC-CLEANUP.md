# POB-006 symbolic cleanup at the ordinary admission boundary

**Registry study ID:** `contract-corpus-routing`, criterion c3.

**Benchmark:** POB-006 revision 1, O1.

**Experiment:** `POB006-SYMBOLIC-CLEANUP-01`

**Baseline:** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3`

**Evidence type:** Ordinary typed verification and publication, source-derived finite Lean projection and comparison with actual descriptor traces.

**Status:** Completed for the one-acquisition discriminator and exact finite projection. The original formal comparison stays open.

**Decision status:** No decision requested.

## Problem and hypotheses

[POB-006 O1](cases/POB-006.json) requires equal acquisition and release multisets with a preceding acquisition for every release and no duplicate release. The original case declares zero to three unique resources and a failure bit. The [residual review](C3-RESIDUAL-REVIEW.md) records that ordinary descriptor observations reach this exact boundary but the ordinary Toolchain has no formal O1 role for those bodies. This experiment tests the smallest existing native cleanup profile through its own admission path and asks which of its guarantees can be transferred to the original scope.

The [protocol](POB006-SYMBOLIC-CLEANUP-01/protocol.json) predicts a supported native result for one terminal acquisition. It tests a wrong return claim and an additional acquisition as negative controls. A separate source-derived projection is required to match all 16 prior actual execution traces. A mismatch, a false typed admission or a projected release on the wrong side of the inner marker would falsify its respective claim.

## Prior art and alternatives

The [original ownership replay](POB006-NATIVE-OWNERSHIP-CLEANUP.md) witnesses the ordered scope transitions. The [ordinary process replay](POB006-ORDERED-PROCESS.md) adds a required native gate and checks actual `/dev/null` descriptor state. Neither fixture has the exact reserved `stdlib` terminal `resource::acquire` shape. The [maintained verifier](../../../draft/src/server/native/provider_cleanup.rs) can separately check one selected library provider, limited to an exact `File` layout, terminal acquisition match, source-generated cleanup path and pinned `fcntl`, `dispose` and `close` bindings. Extending that checker to arbitrary lexical scopes would require new production proof generation. The experiment keeps it unchanged and independently projects the original finite scope.

## Formal model and assumptions

```mermaid
flowchart LR
    A[Declared POB-006 body templates] --> B[Restricted reader extracts acquisitions exits transfers and marker codes]
    B --> C[Lean finite ownership trace]
    C --> D[Compare with actual ordinary process trace]
    M[Existing stdlib terminal match] --> N[Ordinary native cleanup proof]
    N --> O[One release attempt for success arm and zero for acquisition failure]
    O --> P[Assumed Linux close primitive]
    D --> Q[Original O1 remains a conditional projection]
    P --> Q
```

The left path preserves the benchmark's original source and exact inner marker. The [reader](POB006-SYMBOLIC-CLEANUP-01/project.py) extracts recorded acquisition IDs in source order, the early-return thresholds, the returned owner on the deferred branch and the marker literals. It rejects source shapes outside the pinned templates. The projected trace assumes that each acquired owner records one successful acquisition, live owners in a lexical scope are destroyed in reverse acquisition order, a moved owner survives that scope, and each observer cleanup call on a valid owner records one successful close of its descriptor. The observer checks these primitive effects in the previously run private `/dev/null` process fixture. The symbolic Fold tracks acquired identities forever and live identities until their release. Duplicate acquisition or release, a release before acquisition and live owners at the selected boundary fail the projected O1.

The right path exercises the existing proof profile independently. The verified term operates on one terminal descriptor acquisition and has no input variables. The matcher requires acquisition ordinal zero and tests precisely two arms. The success arm checks one emitted release attempt. The failed acquisition checks zero. The exact selected `syscalls.close` boundary reports `ASSUMED` and declares `may_close_descriptor`; the calling profile does not require a kernel-level successful release proof. Audit scope includes the stored names, layout, contract and exact emitted provider-edge checks recorded by the maintained code. The candidate is verified and published in a disposable catalog with no runtime execution of its descriptor operation.

## Experiments and results

| Ordinary candidate | Result | Selected formal evidence |
| --- | --- | --- |
| Single terminal acquisition with return values 37 and 36 | `PARTIALLY_VERIFIED`; ordinary commit publishes | Exact native body conformance and public refinement share a proof hash. The attached body row pins the Linux record, acquisition, disposal and release. Published roles preserve two `VERIFIED` runs and one `ASSUMED` body boundary. |
| Same owned cleanup shape with failure return −1 and `result >= 0` | `UNSUPPORTED`; commit returns `VerificationFailed` | The special proof is absent. The fixture provides a demonstrably false return condition, and the ordinary fallback does not discharge it. |
| Earlier acquisition followed by a terminal acquisition, with the original nonnegative return claim | `UNSUPPORTED`; commit returns `VerificationFailed` | `structure_cleanup` stays unsupported. The direct one-acquisition gate does not establish a proof for multiple owners and makes no statement about their relative order. |

The ordinary ledger binds the exact [new candidate bodies](POB006-SYMBOLIC-CLEANUP-01/ordinary-bodies.json) to stored bodies and current contract roles. The typed proof records two acquisition-result arms. The declared primitive records Linux x86-64 ABI and no return interposition as assumptions and can report an error. This is a release-attempt property for the one-resource source and a separate conditional syscall effect.

| Exact original variant | Inner O1 under projection | Outer O1 under projection | Actual archived events that match |
| --- | ---: | ---: | ---: |
| Reference | 8/8 | 8/8 | 8/8 |
| Deferred owner | 5/8 | 8/8 | 8/8 |

The three nonempty failed deferred cases leave the newest owner live at the inner marker. The outer marker follows its single close. The [projection ledger](POB006-SYMBOLIC-CLEANUP-01/projection.json) binds every event and the exact input hashes to the earlier independent ordinary audit. The [Lean model](POB006-SYMBOLIC-CLEANUP-01/Trace.lean.in) proves complete reference inner O1, the exact truth condition for deferred inner O1, and outer conservation for both. These three `Fin 4 × Bool` facts report no axioms. The equality to the archived finite event arrays uses `propext`. [Axiom transcript](POB006-SYMBOLIC-CLEANUP-01/lean-axioms.txt)

## Limitations and decision boundary

The ordinary one-resource proof has a different canonical body, acquisition API, source contract and primitive binding. Its verified return and public obligations cannot stand in for the original exact multi-owner ordering. The original gated observer requires exactly one successful close per released owner, while the native symbolic profile establishes an explicit release attempt under the selected syscall contract. A conditional projection of the original source clarifies the remaining Drop and primitive premises. It still has no required ordinary formal verification role for that exact source. Processes with failing descriptor operations, concurrency and source shapes outside the reader remain outside this scope. The categorical table suffices for these small denominators without new timing data.

## Reproduction and draft impact

**Fixture:** [Protocol and source pins](POB006-SYMBOLIC-CLEANUP-01/protocol.json), [exact original bodies](POB006-NATIVE-OWNERS-01/bodies.json), [prior actual process trace audit](POB006-ORDERED-PROCESS-01/audit.json) and the three separate typed gate inputs.

**Tool versions:** CPython 3.12.14, Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and the Linux x86-64 Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Use the same existing prepared Boogie and Z3 environment as the prior ordinary replay.

**Expected output:** One ordinary partially verified publication and two refused typed controls per seed. The projection matches all 16 recorded exact traces and reproduces four checked Lean theorems.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-SYMBOLIC-CLEANUP-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/ordinary.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/ordinary-$seed.json" || exit 1
done
cmp "$out/ordinary-37.json" "$out/ordinary-91.json"
python3 -B "$study/project.py" "$PWD" "$out/projection.json" "$out/Trace.lean"
cmp "$out/projection.json" "$study/projection.json"
"$LEAN_436" -DwarningAsError=true "$out/Trace.lean" > "$out/axioms.txt"
cmp "$out/axioms.txt" "$study/lean-axioms.txt"
```

The diagram was verified against the actual proof report and archived process events. Hosted rendering and independent human review remain pending. The original `contract-corpus-routing/c3` checklist stays open for the formal O1 row. The smallest next step is a maintained rule that generates source-bound cleanup checkpoints for more than one live owner, with explicit primitive premises and a comparison against these same retained descriptor traces.
