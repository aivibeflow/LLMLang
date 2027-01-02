# Paired composition check for the POB-007 transfer

**Registry study ID** `vcg-08-paired-benchmark`
**Research item** RT-33 · VCG-08 composition family · `POB007-TRANSFER-COMPOSITION-01`
**Status** Additional partial evidence for c3
**Outcome** Bounded agreement across ordinary Toolchain, named Why3 goals, and a kernel-checked finite independent oracle
**Historical baseline** `173e7ecd67c28ca9717d7d94750e199bdf6d7bc9`
**Current applicability reviewed** `5d9a94b1bc54b5f8cd81224f10817a56d6011035`, with no changes to the selected server, library, Toolchain or benchmark source inputs
**Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
**Evidence type** Ordinary MCP publication, named Why3 and exported Z3 verdicts, Lean kernel and finite native results

## Question and profile

[POB-007 revision 1](cases/POB-007.json) requires that failed transfers
leave both balances unchanged and that successful transfers debit and
credit the exact amount. This experiment uses its declared domain:
source and destination each 0–3, transfer amount 0–4, and an injected
failure bit. It adds an independently observed one-bit caller field.
Preservation of the transfer total alone cannot establish either exact
rollback or preservation of the caller field.

The ordinary package embeds a pure output tuple in one I64 result.
Its tuple records authorization status, source balance, destination
balance and the caller field. An ordinary pinned provider returns the
authorization status under a narrower required interval than its
provided input interval. The caller uses the status and composes a
single result describing the whole allowed transition. The term
“atomic” refers to the caller-visible transition in the original
abstract fixture. This profile has no mutable shared state, concurrent
observer, lock, actual rollback handler or physical transaction.
[Preregistration](POB007-TRANSFER-COMPOSITION-01/preregister.json)
sets all 320 inputs, positive and negative cases, and the necessary
scope and evidence controls.

## Matched routes and claims

```mermaid
flowchart LR
    R["POB-007 requirements and one caller frame bit"] --> O["Independent unpacked finite oracle"]
    R --> A["Ordinary source with exact permission pin"]
    A --> B["MCP and exact generated Boogie roles"]
    A --> W["Independent WhyML provider and transfer goals"]
    W --> Z["Replay each named exported goal through Z3"]
    A --> N["Native results for actually published exact scopes"]
    O --> L["Lean checks packed correspondence and finite mismatch counts"]
    B --> C["Compare exact requested claims and publication decisions"]
    Z --> C
    N --> C
    L --> C
```

Let `ok` be 1 on success and 0 on denial. For updated balances
`a'` and `b'` and caller field `r'`, the packed value is
`64*ok + 16*a' + 2*b' + r'`. The source field occupies two bits,
the destination three, and the caller field one. The admitted
destination is at most 6 after transfer. Every exact oracle result
therefore round-trips through the projection. A Python observer
unpacks raw native return values with integer quotient and
remainder. The [Lean oracle](POB007-TRANSFER-COMPOSITION-01/Oracle.lean)
uses a separate finite model and checks packed round-trip,
reference agreement and exact mutant counts. The source adapter
compares the whole exact stored bodies, instantiated provider pin,
signature, contracts and binding before comparing those results.
Those mapping checks are bounded and remain outside the Lean
kernel. The native reference and deliberately weaker variant are
also observed over their entire input domain.

The full contract fixes all four result components. The deliberate
finance-only omission allows either low bit in the correct status
and balance bucket. It tests exactly the same frame-mutant body
against a distinct provided/public contract hash. That alternative
does not stand in for the original claim or waive its publication
failure.

## Completion evidence

| c3 family test | Expected result or falsifier | Observation | Exact evidence and independent check | Scope |
| --- | --- | --- | --- | --- |
| Valid composed transition | Source/permission pin, required obligation, generated caller result and full public contract must agree. Any wrong output on any of 320 inputs, unsupported ordinary commit, or unbound generated role would falsify this cell. | Ordinary required-call compatibility, provider and caller conformance and public refinement were verified. The reference published and all 320 O3 results matched the independent full tuple. Why3 accepted both named goals and their exact exports replayed UNSAT. | [Reference WhyML](POB007-TRANSFER-COMPOSITION-01/captured/reference.mlw), [ordinary Boogie input](POB007-TRANSFER-COMPOSITION-01/captured/reference.bpl), [native and exact obligation record](POB007-TRANSFER-COMPOSITION-01/raw-37.json) and [Lean model](POB007-TRANSFER-COMPOSITION-01/Oracle.lean). | One bounded pure composition route, with no physical store or transaction claim. |
| Original rollback fault | Leaving an erroneous debit on injected failure must violate the exact packed transition. A refusal without a matching confirmed source witness, or successful ordinary full-contract publication, would falsify the prediction. | Ordinary verification rejected the body and refused commit. A confirmed witness with source 1, destination 0, amount 1 and injected failure returned source 0. The expected source remained 1. Why3 returned `Unknown (sat)` on the caller goal and the exported query replayed SAT. Lean and independent Python each counted 48 financial and full-result mismatches. | [Rollback source investigation](POB007-TRANSFER-COMPOSITION-01/raw-37.json), [exact Why3 export](POB007-TRANSFER-COMPOSITION-01/captured/rollback-transfer-vc.smt2) and [ordinary Boogie input](POB007-TRANSFER-COMPOSITION-01/captured/rollback.bpl). | The witness establishes one fault in the ordinary source. The finite count covers the declared abstract projection. |
| Frame-only fault | A result that preserves status, both balances and their total but changes the caller bit must fail the full scope. A larger financial mismatch count or successful full publication would falsify the prediction. | Ordinary verification rejected the body and refused commit. One confirmed witness with balances 3 and 3, amount zero and bit 1 changed that bit to 0 while preserving both balances. Why3 returned `Unknown (sat)` and the exported query replayed SAT. The independent models found 80 frame mismatches and zero financial mismatches. | [Frame exact Boogie input](POB007-TRANSFER-COMPOSITION-01/captured/frame.bpl), [Why3 export](POB007-TRANSFER-COMPOSITION-01/captured/frame-transfer-vc.smt2) and [archived source trigger and model counts](POB007-TRANSFER-COMPOSITION-01/raw-91.json). | One disjoint caller field, represented as an observation. No verification of effects over arbitrary native storage is inferred. |
| Explicit omission and subsequent admission boundary | The same frame-mutating source verifies only under its separate finance-only scope. Treating this proof as applicable to full POB plus frame would be a false admission. | Both backends accepted the explicitly weaker scope. Its original full-frame obligation separately refused. All 320 outputs from the weaker published package match finance and still exhibit the independently predicted 80 frame mismatches. | [Scope-specific Boogie input](POB007-TRANSFER-COMPOSITION-01/captured/frame_projection.bpl), [scoped Why3 goal](POB007-TRANSFER-COMPOSITION-01/captured/frame_projection-transfer-vc.smt2) and [two distinct contract identities and actual native values](POB007-TRANSFER-COMPOSITION-01/raw-37.json). | One intentionally omitted frame condition. The ordinary mandatory gate and the original required condition were not changed. |

Per replay, four ordinary requests emitted four groups of Boogie
procedures and 16 persisted body, public-refinement and call roles.
The original exact claims include two full-contract refusals.
Unsupported routes numbered zero for this admitted scalar encoding.
On the two refused profiles the ordinary call-compatibility attempt
was `UNKNOWN` while permission body conformance remained verified.
The study preserves that attempt classification, without relabeling
either as a failed provider precondition. Why3 reported six named
`Valid` goals and two named `Unknown (sat)` transfer goals. Direct
replay of the eight exported goal inputs gave six UNSAT and two SAT.
This is an agreement in whether the declared contract is contradicted.
The Why3 diagnostic itself does not supply the source witness, which
comes from the ordinary Toolchain and independent finite oracle.
There were no false publications or false refusals within the four
declared exact scopes. The intentional omission is measured separately.

## Reproduction

The [runner](POB007-TRANSFER-COMPOSITION-01/check.py) checks the prepared
ordinary server against archived source
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, pins its research and
schema inputs, captures the actual submitted Boogie bytes through
the existing transparent capture wrapper and separately calls
the optional Why3 and Z3 routes. The raw data retain exact sent and
observed source, generated procedures, scoped attempt statuses and
kernel axioms. Why3 uses the same hash-verified Debian 1.8.0 archive,
PRoot and libtalloc versions from the
[prior named adapter comparison](../RT-33/RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md#reproduce).
The disposable bundle needs the CLI, its theory/driver data and the
prove, config and server OCaml entries. The project installs no
mandatory Why3 dependency. The runner verifies that the configured
solver actually resolves to the pinned Z3 4.13.3 binary.

```sh
probe=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB007-TRANSFER-COMPOSITION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$LEAN" "$WHY3_BUNDLE" \
    --captured "$out/captured-$seed" > "$out/raw-$seed.json" || exit 1
done
python3 -B "$probe/compare.py" "$out/raw-37.json" "$out/raw-91.json"
diff -r "$probe/captured" "$out/captured-37"
diff -r "$probe/captured" "$out/captured-91"
```

The environment used Linux x86-64, CPython 3.12.14, Boogie 3.5.5.0,
.NET 8.0.419, Why3 1.8.0, Z3 4.13.3, Rust 1.85.1, and Lean
4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`.
Each replay compares 640 native observations across two separately
admitted scopes and matches finite counts over the 320-input grid.
The exact runtime archive hashes and two independent replay identities
are recorded. The diagram and table convey the categorical checks.
No elapsed-time or performance evidence is claimed.

## Quality review and decision boundary

| Gate | Assessment |
| --- | --- |
| Q1 · Traceability | Pass. The benchmark ID, historical baseline, exact scope, matching rules, preregistered witnesses and tool identities are preserved. |
| Q2 · Inspectable method | Pass. Canonical source bodies, WhyML, actual generated Boogie inputs and named Why3 SMT exports, finite oracle, raw results and replay commands are present. |
| Q3 · Evidence classification | Pass. Ordinary conformance, refinement and commit, optional solver statuses, source-confirmed witnesses, native observations and separate finite kernel theorems carry distinct scope. |
| Q4 · Falsifiers | Pass for rollback, frame-only and deliberate omission. Generalized source-to-WhyML correspondence, separate reviewer adjudication and Mermaid rendering were outside this experiment. |
| Q5 · Decision boundary | Pass for a partial c3 disposition. The subset demonstrates one composition family through the ordinary and optional comparison routes, while leaving the other required termination, omission, production evidence and deployment families open. |

The [VCG-08 plan](../../../PLAN.md#27-native-verification-ir-and-certified-vcg)
still requires the full case roster and independent deployed evidence
routes. This experiment demonstrates that a financial-only theorem is
insufficient for a contract that also promises a disjoint frame.
