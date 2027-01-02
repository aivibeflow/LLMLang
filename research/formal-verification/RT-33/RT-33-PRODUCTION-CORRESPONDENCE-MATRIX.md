# RT-33 — Production source, verification and target evidence matrix

- **Status:** Scoped evidence reconciliation and a fresh production-route discriminator. The production correspondence gate remains open.
- **Baseline:** Plan and historical receipts at `a2f2a6d567ba18ade2c03d9d549c0f711c1d04f9`. The later Rust path-control receipt is checked by its exact content digest.

## Question

[PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) requires checked correspondence for each applicable backend translation and explicit treatment of invalidation and failure. Counting passing packages, solver answers or native calls alone would combine different claims. This audit asks where the available receipts connect an exact source subject to an emitted obligation, an independent observation, and a production decision. It then tests a missing link using an already matched source pair.

## Prior art and sources

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) places authoritative verification semantics and generation in LLMLang and separates exact source, Verification IR, query, evidence and publication. [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) separates solver search from independently checked evidence. The [frozen route inventory](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) records ordinary state, sequence and native admission routes. The [required scalar authoring replay](RT-33-VCG-MANDATORY-SCALAR-CALL.md) checks the four proof roles independently for a constant provider and direct forwarding call. This matrix assembles selected mature scopes rather than restating the static source inventory.

## Hypothesis and alternatives

An exact body and contract can have a checked translation to a detached query while the ordinary Toolchain still depends on another verifier for publication. A solver comparison over matching formulas tests transport or query meaning. A production migration claim also needs to show how the maintained interface dispatches that source through generation, evidence admission and the final publish decision. Replaying the paired subjects across both interfaces distinguishes those alternatives without broadening the source fragment.

## Model and assumptions

Each row records an evidence chain scoped to its exact source profile. `Transport` is either the measured Boogie, WhyML or SMT input, or the exact ABI and layout for a native artifact. The right column records the strongest check or observation linked in these receipts, and where the chain ends. A checked model can justify a finite or symbolic oracle without proving the production compiler. A `native target` observation is a result from a concrete executable or archive, with the artifact scope recorded in the cited report.

```mermaid
flowchart LR
  S["Exact source, contract and binding"] --> V["Production verifier or detached translation"]
  V --> W["Query or other backend transport"]
  W --> E["Verdict, certificate or independent source replay"]
  E --> P["Scoped production verification and publication"]
  S --> N["Exact built target and ABI"]
  N --> O["Native observation or checked machine relation"]
  E -. "Join only when identities and argument scopes align" .-> O
```

The dashed edge is a correspondence obligation. It is not implied by a source proof or by recompiling a function with the same text. The runner independently joins reused receipts by the exact source, contract and query identities where present and refuses mismatched archived identities. For the new experiment it freshly repeats the existing narrowed-I64 increment and fault subjects with the same pinned managed tool, then with Boogie absent and the pinned Z3 still configured for the server. It separately reruns the exact typed conformance queries with Z3 and cvc5, matching their archived integer sign partitions and witnesses. The fault replaces checked addition by one with checked addition by two, while the public domain still includes every I64 input except the maximum. Its observable value is wrong wherever the addition remains representable, and it overflows at the largest admitted input.

## Results

### Coverage by source profile

| Profile and exact subject | Representation and measured transport | Independent check and production or target boundary |
| --- | --- | --- |
| I64 arithmetic and widened native inputs | Exact scalar source, reported Contract IR and captured legacy Boogie, with six widened test cases | Scoped Lean arithmetic and 986 observed native calls. Matching the captured procedure and arithmetic does not establish arbitrary I64 coverage. [Full-range scalar replay](RT-33-SCALAR-WIDE-CORRESPONDENCE.md) |
| Same matched I64 subjects across routes | Six exact implementation and contract pairs join the live Boogie route, the detached typed VIR envelope and direct Z3/cvc5 requests, and the optional Why3 replay | Three reference and three fault pairs agree under independently replayed integer partitions. Legacy publication is observed, and Why3 and the direct research path are separate comparisons. The production division control publishes while the earlier candidate profile explicitly refuses it. [Paired scalar routes](RT-33-VCG-WHY3-DIFFERENTIAL.md) |
| Mandatory scalar forwarding | Production SPG, four contract-role identities and exact captured named Boogie procedures | Detached Lean role checks on seven exact fixtures agree with the managed dispositions. They do not create a replacement publish route. [Mandatory roles](RT-33-VCG-MANDATORY-SCALAR-CALL.md) |
| F64 result identity and exact C boundary | Exact source and contracts, direct production Z3 assertions, and separately authored U64 bridges | 410 grounded wire probes and 49,198 native bridge calls. Three original floating C export attempts refuse. The bridge has a distinct ABI and subject with checked provider pins. [F64 query replay](RT-33-F64-BACKEND-CORRESPONDENCE.md) · [Native bridge](RT-33-F64-NATIVE-BRIDGE.md) |
| FP8 classification and crossed formats | Four exact source subjects and direct Z3 body violation requests, with alternate cvc5 import of the same body assertions | Each solver agrees with the independent table on 1,024 pins. cvc5 default refuses both F8E5M2 checks and the experimental mode replays them. Both matching providers publish and agree across 1,024 sampled native calls. [FP8 correspondence](RT-33-FP8-CLASSIFICATION-CORRESPONDENCE.md) |
| U64 state construction under deadline | Exact source construction rule, state compatibility and construction query, and Carcara-checked Alethe proof | Cold ordinary publication can consume the original proof; absent/refusing checker or changed binding version yields construction `UNKNOWN` when fresh fallback is held. Scope is one state rule, with a separate live compatibility query and no paired target claim. [State certificate deadline](RT-33-VCG-STATE-CERTIFICATE-DEADLINE.md) |
| Fixed layout and exact native type selection | Published exact type/signature identity, Cargo-free Rust archive build and generated C header/shared library from each imported snapshot | 96 dual-ABI vectors agree with the byte oracle. The preview has `NO_OBLIGATIONS` and both builds say `unchecked`. Opposite layout and stale type control discriminate bytes and admission. [Layout and ABI replay](RT-33-EXACT-LAYOUT-DUAL-ABI.md) |
| Rust archive staging paths | Identical generated Rust source and matched compiler command for a selected exact snapshot and optimization | Source path and working directory independently affect `lib.rmeta` and whole-archive hashes while the ELF code member is stable. This is artifact identity evidence without a fresh source proof. [Rust metadata control](RT-33-EXACT-RUST-METADATA-PATH.md) |
| T41 loaded checked sum | Matched native instruction guards from the exact x86-64 entry points and modeled source prefixes | Five Lean composition statements connect the modeled arithmetic, read indices and cursor steps. Exact instruction selection remains a scoped external matcher. [Loaded sum composition](../../language-design/RT-01/RT-01-T41-LOADED-ARITHMETIC.md) |

The invalidation witnesses are also scoped. A changed consumed I64 call premise forces a new managed query and a source-unconfirmed `UNKNOWN`, while an unused declaration allows reuse. The deadline experiments distinguish a missing reply, a changed solver process and a valid imported certificate under the same query. The field-level renderer and Lean-version mutations recheck an independently authored finite model. That experiment is a candidate receipt-policy check, with no live production renderer-swap qualification. [Consumed I64 premise replay](RT-33-I64-CALL-PREMISE-REUSE.md) · [Floating deadline publication](../RT-36/RT-36-TOOLCHAIN-DEADLINE-PUBLICATION.md) · [Renderer-field replay](../RT-32/RT-32-PROOF-FIELD-REPLAY.md)

### Same-claim production-route discriminator

| Exact subject | Managed Toolchain | Detached candidate Z3/cvc5 | Toolchain without Boogie |
| --- | --- | --- | --- |
| Checked increment by one | Body and public refinement verify; package publishes | Conformance counterexample query UNSAT in both; independent integer partition finds none | Preview RPC succeeds with report `ERROR`. Commit returns `VerificationFailed`; no package |
| Changed body increments by two | Source-confirmed body rejection, public refinement verifies; commit refuses | Conformance counterexample query SAT in both; witnesses replay against exact arithmetic | Preview and commit have the same tool error as the reference, with no package |

Both live authoring requests match the archived implementation, interface, contract and stored source content identities. Managed replays re-observe the same Boogie file digests, while detached replays reproduce the exact typed queries. Passing a backend selector to either ordinary verify or commit returns `InvalidArguments` for an unknown field, leaving the workspace unchanged. Ordinary verification with Boogie missing starts no direct-Z3 checks for either subject. This is a tool error, separate from candidate profile `UNSUPPORTED`, detached SAT, source rejection, and an ordinary publication decision.

## Limitations and decision boundary

The matrix is a selected comparison across pinned mature receipts. Its counts have different denominators and must remain separate. A coverage cell represents reported evidence for its exact scope, not a completeness proof for a language family. The live replay has two scalar bodies, one chosen language profile and a single absent external tool. It neither alters the supported tool arguments nor exercises all production dispatch and retention cases.

The demonstrated gap is the production source-to-admission link for the already checked direct scalar slice. A measurable next gate unit would make the same reference and fault pass through an ordinary Toolchain-owned generator and evidence check with the managed dependency absent. The candidate would have to preserve body and public-refinement roles, bind the source and emitted query exactly, admit the reference and reject or leave unresolved the fault according to checked evidence, and visibly invalidate the result after a consumed contract or verifier identity change. Detached correspondence and installed solver availability alone cannot establish that unit. Production migration and the wider source correspondence gate remain open.

## Draft impact and traceability

The negative control identifies a concrete boundary shared by [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) and the separate [VCG-10 migration criterion](../../../PLAN.md#27-native-verification-ir-and-certified-vcg). The result does not change supported backends, required gates or the authority of ADR-082/083.

## Reproduction

Use the pinned LLMLang research server, CPython 3.12.14, Boogie 3.5.5 and .NET 8.0.419, Z3 4.13.3 and cvc5 1.4.2 on Linux x86-64. The [checker](PRODUCTION-CORRESPONDENCE-MATRIX-01/check.py) reads archived Git evidence and the separately hashed later path receipt. The [ledger](PRODUCTION-CORRESPONDENCE-MATRIX-01/evidence.json) preserves their identities, row counts and fresh outcomes. Both hash seeds regenerate the same ledger. No timing data was collected. The diagram was checked against the evidence paths. Hosted rendering was not tested.

```sh
study=research/formal-verification/RT-33/PRODUCTION-CORRESPONDENCE-MATRIX-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" "$CVC5" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
