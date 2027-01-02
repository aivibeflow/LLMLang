# F32 verification reuse across two real same-version solver artifacts

- **Registry study** `backend-claim-correspondence`, criterion c4.
- **Experiment** F32-VERIFIER-ARTIFACT-REUSE-01.
- **Baseline** `bd87b16ad9690f912fdb02d22f63f78a082d2fdb`.
- **Evidence** Ordinary Toolchain verification and publication, exact captured SMT queries and independently replayed observations.
- **Decision boundary** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and method

Does ordinary verification reuse a local result when a distinct
solver artifact reports the same version? The
[preregistered test](F32-VERIFIER-ARTIFACT-REUSE-01/protocol.json)
holds one stored subject fixed. It uses the maintained
[F32 identity fixture](../../../draft/build/server/tests/solver_recovery_target.py)
with `bits(result) == bits(value)` as both the provided and
public guarantee. This equality includes signed zero and NaN
payload bits. The two solver executables are independently
packaged Debian builds `4.13.3-1` (A) and `4.13.3-1.1` (B).
Their SHA-256 digests differ, and both report upstream
version 4.13.3. The
[deadline experiment](../RT-36/RT-36-TOOLCHAIN-DEADLINE-PUBLICATION.md)
tested an executable replacement during an interrupted check.
This experiment switches real executables between completed
requests and compares each initial request with an independent
fresh catalog.

The configured executable path is a symbolic link inside
the disposable fixture. Changing its target between requests
holds the daemon, source, revision and configured path string
fixed. The solver's version string is held fixed by the
choice of actual builds. The experiment compares the exact
persisted body and public-refinement obligation identities in
all ordinary requests. A separately instrumented session
forwards live inputs to each real executable and records the
submitted transport. The main cache comparison uses the
executables directly.

```mermaid
flowchart LR
    P["Fixed stored F32 identity and claims"] --> V["Same daemon and ordinary verification"]
    A["Debian solver A"] --> S["Select executable between requests"]
    B["Debian solver B"] --> S
    S --> V
    V --> C["Count fresh calls and exact role reuse"]
    F["Separate fresh catalogs for A and B"] --> C
    T["Separate forwarding sessions"] --> Q["Compare exact captured queries and grounded probes"]
```

## Results

| Ordinary preview | Direct checks started | Reused roles | Verification |
| --- | ---: | ---: | --- |
| First A | 5 | 0 of 2 | Verified |
| Repeat A | 0 | 2 of 2 | Verified |
| First B on the same revision | 5 | 0 of 2 | Verified |
| Repeat B | 0 | 2 of 2 | Verified |
| Return to A | 0 | 2 of 2 | Verified |
| Independent fresh A | 5 | 0 of 2 | Verified |
| Independent fresh B | 5 | 0 of 2 | Verified |

The first B preview performed all five checks from its fresh
catalog, even though the implementation, obligation identities
and reported solver version matched A. Returning to A reused
both matching roles. The ordinary commit after that preview
published the package. The recorded result discriminates a
route keyed only by reported version, which would reuse A on
the first B request. These seven requests use one exact
function and two proof roles. The five direct calls per cold
request include feasibility and counterexample checks.

Separate forwarding sessions produced byte-identical
[A](F32-VERIFIER-ARTIFACT-REUSE-01/queries/A.smt2) and
[B](F32-VERIFIER-ARTIFACT-REUSE-01/queries/B.smt2) input streams
in the recorded runs. Both replays returned the same ordered
sequence of SAT, UNSAT, SAT, UNSAT and UNSAT. The independent
bit interpretation fixes each of ten raw words. Each word
satisfies the domain, refutes the negated identity and
satisfies a violation if the result's low bit is flipped.
The detached replays match all 60 expected answers across
both executables. The bit flip is only a detached arithmetic
control. No failure was injected into the ordinary solver path.

## Reproduction and applicability

Use CPython 3.12.14 and the prepared Linux x86-64 LLMLang
server. The [runner](F32-VERIFIER-ARTIFACT-REUSE-01/check.py)
checks exact input, fixture and binary hashes. The
[ledger](F32-VERIFIER-ARTIFACT-REUSE-01/evidence.json)
stores proof identities, per-request direct and reuse counts,
transport digests and every independently grounded verdict.

```sh
study=research/formal-verification/RT-33/F32-VERIFIER-ARTIFACT-REUSE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$Z3_SOLVER_A" "$Z3_SOLVER_B" "$out/queries-$seed" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
  diff -r "$study/queries" "$out/queries-$seed" || exit 1
done
```

Both seeds reproduced the same ledger and streams. The
transport includes the measured solver timeout setting, which
can differ under other host scheduling. The runner distinguishes
that setting from assertion changes. The categorical table
shows the counts and outcomes without a timing chart. The
fresh catalogs and detached grounded probes check different
parts of the result. Hosted diagram rendering and an
independent human review remain pending.

[The production invalidation criterion](../../research-management/registry/stage-1.json)
remains open for other routes, consumed contracts and changed
renderers. The observed return-to-A result comes from one
running daemon. Cross-restart reuse and independently checked
certificates require separate evidence. A scoped next experiment
would run the same comparison with a supported changed renderer
and matched fresh obligations before and after rendering.
