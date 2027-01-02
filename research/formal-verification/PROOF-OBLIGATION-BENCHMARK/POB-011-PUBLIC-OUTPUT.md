# POB-011 — Public projection with an explicit no-read premise

- **Registry study:** `contract-corpus-routing` · c3
- **Experiment:** `POB-011-PUBLIC-OUTPUT`
- **Status:** Completed for the seed's bounded positive relation and two defensive controls. The broader criterion remains open.
- **Outcome:** Ordinary two-call public projection verified and published. Equality-only constant output and the widened caller assumption failed required admission.
- **Baseline:** `f26265f06552d5b84cd64d3db69ffda442ce066d`, with maintained server source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type:** Ordinary scoped scalar verification, independently interpreted modular proof inputs and native finite observations
- **Updated:** 2026-12-20
- **Decision status:** Exploratory. Evidence gates and authorization mechanisms are unchanged.

## Problem and hypotheses

[POB-011](cases/POB-011.json) compares two executions whose public
input is fixed and whose other input can differ. The seed requires
both equal observations and fidelity to the public value. An output of
zero on every invocation satisfies equality, but fails the second
requirement when the public input is 1 or 2.

The [preregistered protocol](POB-011-PUBLIC-OUTPUT/protocol.json) asks
whether the ordinary Toolchain can establish the exact bounded positive
relation by checking two calls to one selected public projection with a
shared no-read premise. It uses inert integer markers in both positions.
The flag represents a premise of the test model. The defensive controls
retain the constant projection and a separately submitted caller with
a wider precondition. The latter tests the ordinary proof gate without
being built or invoked. Neither marker carries protected data.

## Prior art and alternatives

The [route census](CURRENT-ROUTE-CENSUS.md) found finite evidence for
the seed and no exact ordinary anchor. The [historical finite case](oracles.py)
is preserved at its own scope and remains the source for the original
mutation's results. This experiment adds ordinary proof and ABI evidence
for the exact positive finite relation. The newly exercised constant
control measures public-value fidelity and is distinct from the
historical mutation. The [semantic independence study](../../semantic-representation/RT-06/RESEARCH-SCENARIO-25-FORMAL-SEMANTIC-DEPENDENCY-ANALYSIS.md)
motivates relation checks using paired executions.
[POB-016](POB016-CALL-PRECONDITION.md) provides a separate precedent
for checking exact ordinary call compatibility from the submitted
procedures.

## Formal model and assumptions

The public value and two markers range over 0, 1 and 2. All 27 ordered
choices of the three values are evaluated, including the nine cases
where markers are equal. The supplied no-read flag is zero. The pure
callee under its declared premise returns the public value. The caller
passes that same value and flag into two exact calls, selecting a
different marker argument for each. It returns `4*left + right`.
Every observed component lies in 0 through 2. The representation
therefore has no overlap in that domain. The independent check reads
and observes each modular call's result before checking the packed
return, so an unrestricted packed integer alone is insufficient to
establish the relation.

The reference output is the ordered pair `(public_value, public_value)`.
The safe constant control returns `(0,0)`. The wider proof submission
permits the same synthetic flag to be 0 or 1 while its exact provider
still requires 0. The ordinary claim must fail for that second branch.
A verifier-reported source-confirmed missing-premise witness is recorded
as an admission observation. ABI execution uses only flag zero.

```mermaid
flowchart LR
    I["Public input, two inert markers and no-read premise"] --> L["Call projection with left marker"]
    I --> R["Call same projection with right marker"]
    L --> P["Pack and compare two public results"]
    R --> P
    C["Constant pair"] --> F["Equality passes; public-value fidelity can fail"]
    W["Caller offers a broader premise"] --> G["Ordinary required call proof refuses"]
    P --> D["Ordinary checked body and exact native outputs"]
```

## Experiments and method

**Fixture:** [Seed](cases/POB-011.json),
[preregistration](POB-011-PUBLIC-OUTPUT/protocol.json),
[canonical bodies](POB-011-PUBLIC-OUTPUT/bodies.json),
[ordinary runner](POB-011-PUBLIC-OUTPUT/check.py) and
[independent auditor](POB-011-PUBLIC-OUTPUT/audit.py).
The stored body and exact graph contracts are read back before
ordinary verification. Selection is checked against actual body,
public-refinement and call-compatibility subject identities.
**Tool versions:** CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5.0 and
Z3 4.13.3 on Linux x86-64. The raw runs record exact binary and
support-file digests.
**Expected output:** Verified positive pair and an ordinary publication.
The constant and wider strong claims each have a source-confirmed
failure. The safe separate plain constant publishes with no behavioral
obligations and is used only for finite observation.

The forwarding wrappers retain the [exact submitted backend inputs](POB-011-PUBLIC-OUTPUT/wire).
The auditor independently evaluates 100 diagnostic provider inputs and
500 caller inputs per submitted route. It checks the allowed ranges,
exact required callee clause, two emitted call sites and their selected
operand order. The ordinary report records one distinct compatibility
edge for both sites. The submitted code retains both call assertions.
The finite comparison independently interprets the emitted body and
checks every admitted operand tuple. Native release runs load only
the exact published positive and the inert plain constant on O0 and O3.

## Completion criteria and observations

| Criterion and scoped check | Observed outcome | Independent check and remaining work |
| --- | --- | --- |
| O1 · Equal public outputs with fidelity | Ordinary body and public refinement verify. Both exact call sites satisfy the same checked compatibility edge. Required commit publishes. All 27 ABI observations per mode return `(public_value, public_value)`. | The decoded modular observations and public pair are checked independently for each marker choice. No general information-flow or side-channel proof is claimed. |
| O1 · Equality-only negative | The harmless constant remains equal across all 27 output pairs but preserves the public value in only nine. Ordinary strong admission is refused. | Body postcondition witness, exact emitted constant, and plain ABI output agree. The original mutation remains represented by the historical finite study. |
| Exact call premise · Widened negative | The broader caller admits 27 additional synthetic inputs. The first required call assertion refuses all of them. The required commit fails and this scope is absent from execution. | Independent evaluation compares the emitted caller domain and exact selected required predicate. The checked premise is an inert flag condition. |

Each seed supplies 108 native return observations across the two
candidates and optimization modes. The comparison checks the same
denominator of 27 per candidate and mode.

| Native case at O0 and O3 | Equal component outputs | Both equal the public value |
| --- | ---: | ---: |
| Ordinary published public projection pair | 27 / 27 | 27 / 27 |
| Separate plain constant pair | 27 / 27 | 9 / 27 |

### Negative results and exact witnesses

The ordinary constant body fails for public value 1 with both markers 0
and flag 0. Its result is still the pair `(0,0)`. The widened caller
has a source-confirmed missing-premise witness at public value 2, both
markers 0 and flag 1. That input is present only in the verifier's
negative-control evidence and the static finite checks. It is excluded
from all native requests. The widened and accepted callers use the same
exact pair source and callee identity. The difference is the declared
caller input premise.

## Limitations and decision boundary

The comparison uses bounded scalar functional correctness, given the
declared input domain. It does not infer actual grants, claim authority
from a value or establish confidentiality beyond the observed public
return. Other outputs, timing, memory, real resource operations and
separate audiences are outside this model.

## Draft impact and traceability

The result adds an ordinary anchor for the positive POB-011 participation
in [Stage 1](../../research-management/registry/stage-1.json). The
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) boundary
keeps the sampled backend and independent observations distinct.
No authorization mechanism or verifier policy is selected.

## Reproduction and quality-gate review

Use the standard pinned server, Rust and verifier environment from the
repository root. The dataset contains only local synthetic inputs. The
[seed 37](POB-011-PUBLIC-OUTPUT/replay-37.json.gz) and
[seed 91](POB-011-PUBLIC-OUTPUT/replay-91.json.gz) receipts retain the
actual tool and artifact digests. The
[recomputed outcome](POB-011-PUBLIC-OUTPUT/audit.json) is equal at both
hash seeds.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-011-PUBLIC-OUTPUT
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/wire-$seed" > "$out/replay-$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/replay-$seed.json" "$out/wire-$seed" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
```

Q1–Q5 review covered scope and falsifiers, exact selection and role
traceability, independently decoded modular call inputs and native
returns, defensive negative controls and the evidence boundary.
Hosted diagram rendering and external review were not performed.
