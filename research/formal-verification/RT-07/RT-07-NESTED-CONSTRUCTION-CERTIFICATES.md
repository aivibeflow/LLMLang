# Equal proof bytes at distinct nested construction sites

- **Registry study ID:** `certificate-source-correspondence/c2`
- **Research item:** RT-07 / NESTED-CONSTRUCTION-CERTIFICATES-01
- **Status:** Completed for the fixture. The registry criterion remains open.
- **Outcome:** The ordinary source and package paths preserve distinct nested obligations under a supplied checked proof. The selected automatic exporter leaves holes.
- **Decision status:** No decision requested
- **Baseline:** `14f6e8cc66663695412f4bf9ee700747faf860b4`
- **Evidence type:** Executable source, publisher and checker observations
- **Updated:** 2026-12-20
- **Normative boundary:** Exploratory

## Problem and hypotheses

LLMLang can use one record type for multiple fields of a larger record. Proof checking sees the selected query, which can be byte-identical for both inner values. Package replay also needs the source location of each obligation. We asked whether the ordinary publisher and cold importer keep those locations distinct when the query and valid proof bytes agree. A right-only source change tests whether an unchanged left proof can be reused correctly even when the right obligation fails.

## Completion criteria and evidence

The [initial protocol](NESTED-CONSTRUCTION-CERTIFICATES-01/protocol.json) was recorded before the automatic run. The [supplied-proof follow-up](NESTED-CONSTRUCTION-CERTIFICATES-01/supplied-protocol.json) was recorded after that observation and before testing the supplied proof and its additional controls. [The raw receipt](NESTED-CONSTRUCTION-CERTIFICATES-01/evidence.json) preserves both routes.

| Observable check | Falsifier | Observed result and independent check |
| --- | --- | --- |
| Recover exact stored constructor and invariant terms from ordinary SPG | Wrong field, record, invariant, scalar type or negation | The two constructor fields resolve to the dependency's same Part implementation. The enclosing rule selects `right.amount` and both inner rules select `amount`. The runner reads the stored graph, projects the exact wire and compares the digest and the checker request. |
| Automatically generate a checked package certificate | Missing complete proof or dependent replay | All ten automatic Carcara calls per run return `holey`. The reference publishes under trusted Z3 and carries no checked construction certificate. A cold catalog checks all three roles with Z3. |
| Retain exact supplied certificates in three distinct package obligations | Missing certificate, ambiguous obligation or solver fallback for the supplied reference | Carcara accepts the genuine supplied proofs. The normal publication retains three checked runs. A fresh importer rechecks all three package certificates with no solver call on these construction checks. |
| Refuse changed or incomplete evidence and unsupported source | Wrong-scope proof accepted or failing right obligation publishes | The right-only negative control yields `{amount: -1}`, refuses the stale candidate and fails publication. The separate checker also refuses omitted-premise and truncated-proof inputs. The equal-valued computed source reaches `UNSUPPORTED` and fails publication. |

The next c2 test should trace another admitted profile with richer premises from its stored source to its actual checker. This experiment leaves the automatic nested proof producer and broader c2 open.

## Prior art and alternatives

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) requires an LLMLang-owned verification architecture. [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) separates search, checking and exact obligation scope. The [flat arithmetic construction study](RT-07-ALETHE-CONSTRUCTION-PREMISES.md) tests source-derived scalar range premises. The [zip Boolean certificate study](RT-07-ZIP-BOOLEAN-CERTIFICATE.md) tests a different construction fragment, and the [Alethe format scope survey](../RT-33/RT-33-ALETHE-CERTIFICATE-SCOPE.md) distinguishes complete proofs, holes and invalid external exports. Here the independent variable is the identity of two positions with identical terms. Testing replay only in the original catalog could allow the local cache to answer both checks. A cold catalog forces the ordinary package path to select and validate the portable runs.

## Formal model

The published dependency defines a copyable `Part` with `amount: I64` and a static invariant `self.amount >= 0`. The outer package uses that exact Part implementation in `left` and `right`. The `Outer` invariant is `self.right.amount <= 0`. Construction checks each Part invariant using its local amount and the enclosing invariant using the right amount. All three invariants hold when the inputs are `(0, 0)`. The input `(0, -1)` violates only the right Part invariant. A separate source form writes `0i64 + 0i64` in the right constructor.

A certificate query digest identifies the profile and exact SMT-LIB wire, including the negated goal. A package obligation also identifies the source and verification context. This allows the inner sites to share a query while preserving separate source roles. The supplied Alethe proof assumes the exact negated goal, derives the reflexive arithmetic comparison using Carcara's linear arithmetic rule and resolves those clauses to contradiction.

```mermaid
flowchart LR
    src["Stored Outer and exact Part dependency"] --> root["Outer selects right.amount"]
    src --> left["Left selects amount"]
    src --> right["Right selects amount"]
    root --> rootproof["Checked enclosing query and proof"]
    left --> twin["Identical checked Part query and proof"]
    right --> twin
    left --> leftscope["Left package obligation and context"]
    right --> rightscope["Right package obligation and context"]
    twin --> replay["Cold Carcara rechecks each package binding"]
    rootproof --> replay
    leftscope --> replay
    rightscope --> replay
```

For the reference, the same low-level check applies to both Part values. Cold replay still selects obligations with distinct verification context hashes. The enclosing obligation uses a separate wire and proof.

## Experiments and method

The [runner](NESTED-CONSTRUCTION-CERTIFICATES-01/check.py) uses the normal server API to publish a dependency, author constructors from the [canonical bodies](NESTED-CONSTRUCTION-CERTIFICATES-01/bodies.json), read the SPG, preview verification and commit the workspace. It reads the exact published source, record bindings, role views and invariant rules from the package tables. The maintained Carcara observer forwards the ordinary process streams and records query bytes, payload digests, verdicts and exit codes. The runner independently reads the two literal values and evaluates each source predicate, then reconstructs its expected query and checks the report's identity.

The first catalog uses cvc5 as configured producer. The supplied-proof catalog disables production and places the fixed [leaf](NESTED-CONSTRUCTION-CERTIFICATES-01/leaf.alethe) and [enclosing](NESTED-CONSTRUCTION-CERTIFICATES-01/enclosing.alethe) bytes at their normal exact candidate-cache addresses. The leaf bytes are also supplied at the changed right query address to test actual refusal of untrusted input. The ordinary admission still invokes the same checker. Each cold catalog imports the exact corresponding dependency and package with the producer absent and its own initially empty cache. The runner matches the selected packaged runs to their archived obligations and certificates. Separate invocations of Carcara read the exact valid and deliberately altered premise/proof pairs.

Toolchain server revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` has the same selected server and library sources and lockfile as the baseline. The run uses language edition `2.5.8.1.1` and pins the exact component-registry digest, binary SHA-256s and relevant source bytes in the receipt. Tools are CPython 3.12.14, Z3 4.13.3, cvc5 1.4.2 (`282d5e0`), Carcara 1.2.0 and Linux x86-64 kernel 6.18.64. The runner uses fresh catalogs and Python hash seeds 37 and 91. It inherits the ordinary two-second per-candidate check bound.

## Results and evidence classification

| Case | Construction result | Exact receipt |
| --- | --- | --- |
| Automatic reference and controls | Ordinary positive publishes. Right fault rejects and computed source is unsupported. | Per run, ten checker invocations across preview and commit return `holey` with exit 0. No checked certificates are retained. |
| Cold automatic reference | All three construction checks succeed using Z3. | Zero Carcara calls and zero package certificate rechecks. |
| Supplied reference and controls | All three reference proofs are checked and retained. For the right-only fault the unchanged left proof still verifies. Right gets a model with amount −1 and refuses publication. The enclosing check still holds. | Across preview and commit, eight `valid` and two `invalid` Carcara calls per run. Both invalid calls use the original right proof at the changed right query. |
| Cold supplied reference | All three packaged construction obligations are selected and checked with no solver call on these rows. | Three `valid` Carcara calls per run. The leaf payload and query digest both match across sides, while the recorded source context and obligation hashes differ. |
| Standalone supplied leaf replay | Original is `valid`. Changed right premise, omitted only premise and missing final inference are `invalid`. | Two premise mismatches are refused at the original `assume`. The proof prefix fails to derive an empty clause. |

The inner query digest is `18cb032ad45744abb687206690661fe2df74d554b5499b35fa95b68d15712fe3`. The matching leaf payload SHA-256 is `faab13a1b3d184c144c7d1c68935e3795e4b9f46eaf535cdbec532f245854c37`. The [receipt](NESTED-CONSTRUCTION-CERTIFICATES-01/evidence.json) stores the full role identities and checker requests. These are discrete outcomes and identity comparisons, so the table serves as the result visual.

## Limitations and traceability

The trusted base includes the selected package reader and semantics registry, artifact-to-source build provenance, the implemented state check and package lookup for this lane, the small fixture-specific projection and pinned Carcara parser and checker. The trusted Z3 path is separately identifiable. The replay establishes a bounded executable observation on a nested constant record under the current tool configuration. Coverage remains open for arbitrary nested extraction, computed fields, machine layout, automatic proof export, other certificate profiles and general encoder and checker correctness. There is no implementation or draft change. This is supporting evidence for [Stage 2](../../../PLAN.md#23-lean-logos-smt-and-solver-integration) and the open [certificate correspondence registry criterion](../../research-management/registry/stage-2.json).

## Reproduction and quality-gate review

Use a checkout of the pinned source baseline and prepared executable paths. The runner can be located in a separate worktree and takes the baseline checkout as its first argument. It checks the source identities, tool binary hashes and production observations before emitting the receipt.

```sh
fixture=research/formal-verification/RT-07/NESTED-CONSTRUCTION-CERTIFICATES-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$BASELINE_CHECKOUT" \
    "$LLMLANG_SERVER" "$Z3" "$CVC5" "$CARCARA" > "/tmp/nested-certificates-$seed.json"
done
cmp /tmp/nested-certificates-37.json /tmp/nested-certificates-91.json
cmp /tmp/nested-certificates-37.json "$fixture/evidence.json"
```

Both full replays produced byte-identical receipts. The study was self-reviewed for Q1–Q5, including pre-registration, pinned inputs, exact source projection, direct checker controls and the open acceptance boundary. Mermaid source was reviewed and its rendering was left unverified. Separate researcher review remains pending.
