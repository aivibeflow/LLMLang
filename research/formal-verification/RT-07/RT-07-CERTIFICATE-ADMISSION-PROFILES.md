# RT-07 — Maintained certificate profiles and ordinary first-event evidence

- **Registry study** `certificate-source-correspondence/c2`
- **Experiment** `FIRST-EVENT-CERTIFICATE-01`
- **Status** Inventory checked and first-event scope completed. The broader criterion remains open.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
- **Baseline** `489f4f227125481d5ae194185a82c8ef04a6b109`
- **Evidence** Ordinary Toolchain and external solver replay, pinned package certificate checks, independent finite interpretation and separate native observations
- **Updated** 2026-12-20

## Maintained profile inventory

The package [certificate envelope](../../../draft/src/library/verification_certificate.rs) reads an ASCII format identifier and base64 payload. The local writer limit is a separate condition. Actual evidence applicability requires the exact generated scope and a designated checker. The [runner](FIRST-EVENT-CERTIFICATE-01/check.py) enumerates production calls to the certificate writer in the pinned server source, excludes its explicit fixture-only writer call, and anchors both admitted formats to exact code bytes. The machine-readable [profile map](FIRST-EVENT-CERTIFICATE-01/profiles.json) ties the format records to the [current study register](../../research-management/registry/stage-2.json).

| Actual profile | Encoder, parsing and independent check | Scope and existing evidence |
| --- | --- | --- |
| `llmlang-bool-enumeration/v1` | The [sequence encoder](../../../draft/src/server/sequence_proof.rs) regenerates exact assertions. The [native parser/checker](../../../draft/src/server/boolean_certificates.rs) enumerates every valuation and verifies that its selected assertion is false, with separate independent interpretation in the research runner. | Eligible propositional sequence body jobs. The [iterator-zip report](RT-07-ZIP-BOOLEAN-CERTIFICATE.md) (r6) covers two Boolean variables and cold package replay. This report covers the independent `first_iterator_event` adapter. Framed provider dependencies and mixed-sort translations use other routes. |
| `alethe/carcara-qf-lia-v1` | The [state source extractor](../../../draft/src/server/state_verification.rs) and [state solver](../../../draft/src/server/state_solver.rs) build the typed negated candidate. The [certificate bridge](../../../draft/src/server/proof_certificates.rs) supplies the exact QF_LIA wire and untrusted proof to pinned Carcara. An exact outcome of `valid` permits checked replay. | Eligible nonstaged, nonobservational state construction jobs. [Flat affine premises](RT-07-ALETHE-CONSTRUCTION-PREMISES.md) (r5) isolate source ranges and withheld premises. [Nested construction](RT-07-NESTED-CONSTRUCTION-CERTIFICATES.md) (r8) records separate component obligations with the same proof bytes. The [external cache study](../RT-33/RT-33-SMT-EXTERNAL-CERTIFICATE-CACHE.md) tests ordinary replay and resource boundaries. |

The CPC check and Logos/Lean evidence in r1–r4 and r7 and the [LRAT replay work](../RT-33/RT-33-LRAT-CHECKER-BASELINE.md) are separate research routes at this baseline. They supply evidence about assumption binding, proof rules and checker boundaries. The scanned ordinary Toolchain has no certificate writer and associated package check path for those formats. Likewise an UNKNOWN or trusted Z3 result has its own meaning and does not provide an admitted certificate.

## First-event experiment

The [protocol](FIRST-EVENT-CERTIFICATE-01/protocol.json) fixes one generic `MutIterator<T>` and one observation, `first_iterator_event(value)`. The reference returns the first yielded item and otherwise returns `None`. The renamed equivalent changes only the local binder. The drop control takes one event and discards a yielded item. The continue control crosses the edge into a second pull. A grouped return expression, `Some({ item })`, probes an unhandled source shape. The [canonical bodies](FIRST-EVENT-CERTIFICATE-01/bodies.json) retain all five cases.

The admitted encoder declares one Boolean, `yielded`, and builds a violation claim with one branch per first event. The branch guards are `yielded` and `not yielded`. The reference's required exit at each branch is the same corresponding proposition as its guard. The assertion therefore fails under both valuations. The certificate has a 64-byte exact query identity prefix and two one-byte assertion selections. Both selections are zero, identifying the sole false assertion on each valuation.

```mermaid
flowchart LR
  source["Exact iterator body and declared first-event rule"] --> query["Boolean guard and required exit for each branch"]
  query --> checker["Complete native valuation check"]
  query --> independent["Independent event trace, parser and Z3 replay"]
  checker --> package["Exact saved body-conformance obligation"]
  package --> cold["Cold imported package recheck"]
  source --> native["Separate native move-only and nonfused event observations"]
```

The renamed binder keeps the exact assertion and payload unchanged. Separate stored implementations and verification contexts still bind the two carrying obligations. Each published profile also has an ordinary body record without a certificate and a separate public-refinement record. The cold import selects the exact certificate-bearing body record.

## Results

| Ordinary subject | Source and wire violations out of two | Actual gate |
| --- | ---: | --- |
| Reference | 0 | Verified, published and cold rechecked under its own obligation without a solver call on the selected body. |
| Renamed binder | 0 | Verified, published and cold rechecked under its distinct obligation with the same 66-byte payload. |
| Drop first yield | 1 | UNKNOWN with countermodel; required commit refused. |
| Continue after first yield | 1 | UNKNOWN with countermodel; required commit refused. |
| Grouped return | No wire generated | UNSUPPORTED; required commit refused. |

The [audit](FIRST-EVENT-CERTIFICATE-01/audit.py) independently parses the active Boolean wire, models first-event exits and checks both payload bytes. Actual Z3 returns UNSAT for both reference wires and SAT for both faulty wires. Each detached one-at-a-time premise control gives a distinct witness. Removing the yield guard makes the query satisfiable for `yielded=false`. Removing the None guard makes it satisfiable for `yielded=true`. Recomputing the changed query's identity still leaves the retained witness invalid in both cases. The detached checks also refuse omitted assertions, reversed polarity, wrong sort, missing witness byte, out-of-range assertion selection and wrong query identity. The wrong-sort Z3 result includes a sort error and a trailing `sat`; the error controls the verdict. Detached inputs never enter ordinary publication or package history.

The separately built reference and renamed native functions are `unchecked` artifacts. The [Rust observer](FIRST-EVENT-CERTIFICATE-01/observer.rs.in) makes 16 calls per seed across the two implementations and two optimizations, four per implementation and mode. The source operation pulls once, returns the original move-only allocation when present and preserves the next event when the observer explicitly advances again. A nonfused first-None stream returns `None` and leaves the later yield available. This is native evidence for the exact finite subjects and host. It does not expand the Boolean checker's modeled item type or claim source-to-binary soundness.

The [first](FIRST-EVENT-CERTIFICATE-01/evidence-37.json) and [second](FIRST-EVENT-CERTIFICATE-01/evidence-91.json) ledgers agree on semantic observations and exact wire and payload bytes. Native archives and observer executables agree in size and differ in whole-artifact digest across seeds. The cause remains unmeasured. The [independent result ledger](FIRST-EVENT-CERTIFICATE-01/audit.json) preserves all eight ordinary model valuations, eight detached controls and artifact comparisons. Tables show discrete outcomes and identity comparisons.

## Limits and reproduction

The trusted base separates the package reader and exact role lookup, source extractor and trusted lowering, the native parser and checker or external Carcara route, and the actual binary and process observations. The new finite interpretation does not establish arbitrary Boolean decoder soundness, mixed Boolean and arithmetic state correspondence, or executable conformance across unmeasured targets. The next missing Alethe scope should exercise a mixed typed Boolean/numeric state predicate through the actual construction adapter and independently isolate its required premises. The broader c2 criterion remains open.

Use the pinned baseline checkout, Linux x86-64 server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14, Z3 4.13.3 and rustc 1.85.1. The raw evidence records exact source and executable hashes. The maintained server, library sources and lockfile agree with the baseline.

```sh
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" \
    > "$out/$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$PWD" "$out/37.json" "$out/91.json" "$Z3" \
  | cmp - "$study/audit.json"
```

Self-reviewed against Q1–Q5, including the adapter inventory, exact query and role bindings, independent finite reconstruction, precise refusal classes and scoped native observations. Hosted Mermaid rendering and separate researcher review remain pending.
