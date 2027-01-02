# RT-33 — ordinary two-member recursion admission and its acyclic control

**Study:** `vcg-04-modular-generation/c3` remains open.  
**Baseline:** `b31944dfe221f85eefe18a6ce8dd61af2c418c2f`, an exact #1098 head.  
**Scope:** A new two-member computation and its single-back-edge cut; ordinary authoring, preview and required admission. No recursive workload is executed.

## Research boundary

The [modular wave](../RT-33-VCG-MODULAR-WAVE.md) already checked actual projected provider/caller state roles, frame preservation and combined position-iterator progress, but its recursive admission probe had **one self edge**. The [termination admission study](../RT-33-VCG-TERMINATION-ADMISSION.md) already tested the valid U8 countdown alongside wrong-exit/rank controls and bounded detached reasoning. The [recursive arena model](../RT-33-NATIVE-VCG-RECURSION.md) checked local rank versus semantics at two occurrences without ordinary recursion admission. The [RT-32 mutual model](../../RT-32/RT-32-GENERATED-MUTUAL-TERMINATION-2026-11-24.md) independently checks the two-member parity structure in an admitted research prototype. Nothing here treats any of those roles as a substitute for the required maintained native recursion generator.

The [inputs](inputs.json) pin the prior call, iterator, loop, recursion and generator bytes. They are read, not rerun. The [protocol](protocol.json), actual [new parity bodies, contracts and exact local edge notation](subject.json) and [independent reference](oracle.py) were published in [6c2769af](https://github.com/aivibeflow/LLMLang/commit/6c2769af208815111d72ee034fe1d7db493b7bbd). The mathematics mirrors the RT-32 even/odd alternation, with Boolean outcomes represented by I64 0 or 1 and inputs restricted to 0–3. Ordinary content identity and the old call notation are preserved in the exact submitted requests. The first live positive transport attempts wrapped the ordinary body array a layer too deep; the [first seed](first-37.json) and [second seed](first-91.json) stop at `expected a nonempty scalar body` before any verification. [852dd4b0](https://github.com/aivibeflow/LLMLang/commit/852dd4b08ba064dfd89a5db06578fba4358f8288) retained both and [corrected only the transport wrapper](encoding-correction.json), using the earlier modular wave's documented value extraction. All original subjects, counts and semantic expectations stayed fixed.

## Measured results

| Stock ordinary subject | Authoring | Actual backend and commit |
| --- | --- | --- |
| Acyclic cut: even calls odd; odd gives a finite table | Revision 0→1, exact persisted even→odd required-contract edge | Four provided/body and public-refinement outcomes verified. One Boogie input per preview and commit, no direct Z3 input. Five preview run IDs, including the stored call scope. Local required commit publishes. |
| Same cut but even's zero result set to 0 | Revision 0→1, exact same provider and required-contract selection | Boogie rejects the changed body, not its unchanged contract refinement. At n=0 the ordinary source-confirmed witness gives 0 instead of 1. Required commit refuses. |
| Both recursive edges, each subtracts 1 | Conflict: cyclic local identities: even, odd | Revision 0→0, identical workspace and SPG, no proof input, verifier run or commit. |
| Both edges, odd passes n unchanged | Same exact Conflict | Revision 0→0, identical workspace and SPG, no proof input, verifier run or commit. |

The independent [bounded reference](oracle.json) verifies parity of both mathematical model members on all eight admitted member/input states. In the decreasing fixture, both guards imply a representable nonnegative smaller argument. The variant's odd→even call at n=1 does not strictly decrease; the represented program may still terminate, so the failed *selected rank condition* is not a divergence claim. Acyclic wrong base and unchanged termination are independent. Negative proof evidence on the already admitted cut (actual source-confirmed value) is a separate phenomenon from either cyclic request's pre-verification refusal.

| Required c3 role | What is actually observed here | What still needs generation and comparison |
| --- | --- | --- |
| Provider, public and exact call occurrence | Ordinary Boogie checks the acyclic cut's stored parity contract and exact provider; the wrong-base result fails. | Both recursive members must enter a maintained group and expose their own guard, occurrence, actual argument and selected required contract. |
| Frame and effects | The new scalar source has no modeled write, call-with-external-effects or observation action. No separate nontrivial frame or effect report is inferred. | Existing projected frame/iterator observations remain valid only for their separate exact source/role. |
| Separate termination | The mathematical reference checks the selected rank per edge. Cyclic ordinary cases fail before generation; acyclic runs emit no rank receipt. Existing countdown and local-progress results were not rerun. | Generate independent recursion and loop termination roles for the same exact source, alongside functional roles; verify one bad result that still decreases and one nondecreasing rank control, preserving diagnosis. |

Thus the stock gate's current limitation precedes the choice of solver or rank rules. The [ordinary topological authoring code](../../../../draft/src/server/changes.rs#L1454-L1493) rejects an unresolved cycle of local identities. The minimum next step is to admit a *stored, exact mutually recursive group* without flattening the two occurrences, then derive checked separate bodies, compatibility and decrease under its exact role inventory. No trust or publication rule was relaxed. The earlier single-self-edge refusal was not replayed.

## Reproduce

The [stock runner](probe.py), [actual first](observations-37.json) and [second](observations-91.json) matched seed traces and [audited summary](summary.json) retain the request, exactly bound bodies, tool invocations and gate decisions. Published package paths are projected to the disposable-catalog placeholder. The [audit](audit.py) independently distinguishes actual proof requests from reports and run rows. Both replay seeds agree on the normalized summary. Reproduction: use CPython 3.12.16, Boogie 3.5.5, Z3 4.13.3, and exact source compare with the previously built stock binary in [POB-028](../../PROOF-OBLIGATION-BENCHMARK/POB028-DETACHED-FRAME-01/build-inputs.txt). No production source change.

~~~sh
study=research/formal-verification/RT-33/VCG-MUTUAL-ADMISSION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/probe.py" "$BUILD_SOURCE" "$BASELINE_GIT" \
    "$LLMLANG_SERVER" "$out/catalog-$seed" "$out/observations-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/observations-37.json" "$out/observations-91.json" \
  | cmp "$study/summary.json" -
~~~
