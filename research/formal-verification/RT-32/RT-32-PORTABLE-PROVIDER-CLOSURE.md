# RT-32 — Local caller proof and closure over target-selected providers

- **Registry study:** `conditional-proof-authority`, criterion c2.
- **Experiment:** PORTABLE-PROVIDER-CLOSURE-01.
- **Status:** Executed for three ordinary published provider versions.
- **Evidence:** Exact submitted Boogie query, real Toolchain verification and ordinary package publication.
- **Baseline:** `43719a62c5b5cff242d2fcdf4b929611cf0b4f87`.
- **Decision status:** Existing ADR-082 and ADR-083 boundaries.

## Problem and hypotheses

The compiler can select different providers on different targets even
when a qualified caller uses one declared public contract. A local
theorem for the caller can assume that contract. Publication additionally
depends on current evidence for every selected provider. This study
asks whether the ordinary Toolchain keeps these outcomes distinct when
a real provider version preserves the public result through a delegated
body outside the portable admission profile.

The [preregistration](PORTABLE-PROVIDER-CLOSURE-01/protocol.json) fixes
the unchanged caller, the three provider versions and both proof
dispositions. The scoped hypothesis fails if any target resolves
differently from its published bindings, if a valid direct-leaf case
cannot publish, or if the delegated version obtains closed publication
solely from the conditional caller check.

## Prior art and alternatives

The [conditional authority study](RT-32-CONDITIONAL-PROOF-PUBLICATION-AUTHORITY.md)
separates a checked theorem, premise closure and publication in local
Lean and SQLite fixtures. The [stored callee study](RT-32-STORED-CALLEE-ISSUER-BOUNDARY.md)
joins an exact ordinary call and separate Lean evidence with offline
issuer examples. Here the ordinary callable profile has a maintained
portable caller path and explicit leaf-provider admission. Trusting
the abstract contract alone would avoid checking every binding, while
checking exact targets exposes genuine provider changes even when the
conditional query stays unchanged.

## Formal model and assumptions

Each provider version publicly ensures `result >= 0`. The default
provider returns 37. The exact `aarch64/macos` override returns 81.
The first and third versions implement that override directly. In the
second version, a provider returning 81 instead calls an exact local
helper with the same result guarantee. All versions pass ordinary
provider verification and publication in their own right.

The consumer always has one no-argument I32 caller with the same
qualified source, function identity and provided/public postcondition.
A fresh ordinary catalog imports the nominated provider version and
validates that consumer. The independent source projection checks
all 14 registered target selections against the exported scoped
bindings and follows the one known local helper call in the middle
version. This checks the bounded value relation without compiling or
executing target binaries.

```mermaid
flowchart LR
    A["Unchanged qualified caller"] --> Q["Conditional Boogie body and refinement"]
    B["Exact selected provider version"] --> T["Read all registered target selections"]
    T --> C{"Selected bodies admit the maintained leaf profile?"}
    Q --> C
    C -->|Yes| V["Record closed body and refinement"]
    V --> P["Publish exact consumer"]
    C -->|No| R["Keep conditional proof and refuse publication"]
```

The supplied interface premise appears in the exact submitted Boogie
query. Local success is an ordinary solver verdict for those procedures.
Publication uses a separate closure check over the selected provider
bodies and their exact body/refinement evidence.

## Results

| Provider version | Override shape | Local body and refinement | Terminal closure | Ordinary consumer publication |
| --- | --- | --- | --- | --- |
| 1 | Direct scalar leaf | Both verified | Verified | Published |
| 2 | Genuine exact call to a verified local leaf | Both verified | `UnsupportedProfile` | Refused |
| 3 | Restored direct scalar leaf | Both verified | Verified in a new context | Published |

Each replay independently checks 42 target selections across the
three versions. Every version selects the default on 13 targets and
the override on one. The values are 37 and 81 respectively in all
versions. Versions 1 and 3 restore exactly the same implementation
selections but are different provider snapshots. Their consumer
body-conformance and public-refinement obligation and context hashes
differ. Each published consumer records four verified run rows for
those two roles, covering preview and commit. The portable route
supplies an interface premise. It records no verified runs for a
concrete-callee compatibility row in these cases.

### Rejected case

In version 2 the caller report preserves `conditional_status` as
`VERIFIED` and marks the overall verification `REJECTED`. The
failure identifies the exact delegated provider and the required
leaf scalar profile. Preview and commit return `UnsupportedProfile`.
There are no admitted portable run rows or published consumer
package for that case. The independently observed result equality
and genuine earlier provider publication do not discharge a missing
supported transitive admission route.

## Reproduction

The [runner](PORTABLE-PROVIDER-CLOSURE-01/check.py) checks the exact
Linux x86-64 server binary and source at
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, with CPython 3.12.14,
Boogie 3.5.5 and Z3 4.13.3. The [canonical body records](PORTABLE-PROVIDER-CLOSURE-01/bodies.json)
give all experiment templates. The three consumers submit exactly
the same [conditional query](PORTABLE-PROVIDER-CLOSURE-01/conditional-caller.bpl);
detached Boogie replay verifies both procedures. The two runs
capture identical query bytes. The
[seed 37](PORTABLE-PROVIDER-CLOSURE-01/replay-37.json) and
[seed 91](PORTABLE-PROVIDER-CLOSURE-01/replay-91.json) ledgers keep
their fresh snapshot and closure-context identities. The
[independent comparison](PORTABLE-PROVIDER-CLOSURE-01/compare.py)
recomputes the matching [summary](PORTABLE-PROVIDER-CLOSURE-01/evidence.json).

```sh
study=research/formal-verification/RT-32/PORTABLE-PROVIDER-CLOSURE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" --queries "$out/query-$seed" > "$out/$seed.json" || exit 1
  cmp "$study/conditional-caller.bpl" "$out/query-$seed/conditional-caller.bpl" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

The table reports deterministic categorical outcomes and exact counts
without a timing chart. Hosted rendering and separate human review
remain pending.

## Limitations and decision boundary

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
preserve the separation of local verification, exact generated
obligations and admitted evidence. Captured Boogie and a second
invocation of the same verifier supply reproducibility. The
separate source projection independently checks selections and
behavior on the fixed fixture. A general certified verifier or
checked binary composition remains outside this scope.

This evidence advances one ordinary route of c2. The version trials
use separate clean catalogs and an authentic dependency pin in each.
They supply no deployed authority rotation, revocation, dispute
or competing policy result. The next check still needs a maintained
operation that accepts and retires exact authorized premise evidence
for a fixed consumer and exposes how retained history affects
current publication. [Stage 2 registry](../../research-management/registry/stage-2.json)

## Traceability

The exact route comes from the maintained
[provider gate](../../../draft/src/server/provider_admission.rs).
The [run projection](../../../draft/src/server/verification_runs.rs)
separates the two admitted roles from concrete-callee rows.
No policy change is requested.
