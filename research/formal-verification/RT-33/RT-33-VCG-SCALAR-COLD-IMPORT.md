# RT-33 — Cold package import in the mandatory scalar authoring fixture

The [mandatory scalar call comparison](RT-33-VCG-MANDATORY-SCALAR-CALL.md) binds the first legacy authoring fixture to a detached Lean proof of its four semantic roles. The [generation and proof cache study](RT-33-VCG-REGENERATION-CACHE.md) checks reusable derived artifacts for a different scalar fragment. The [migration gate study](RT-33-VCG-MIGRATION-GATE.md) and [state certificate study](RT-33-VCG-STATE-CERTIFICATE-DEADLINE.md) exercise package history under the sequence and state routes. This study isolates a remaining requirement of the mandatory scalar authoring test. A fresh importer must establish evidence for the current obligation before the already-published package's journal can affect verification or publication.

## Exact production workload

The maintained [authoring scenario](../../../draft/build/server/tests/verification_reuse_target.py) publishes a zero-argument I64 constant provider and a caller that forwards the provider result. The literal and the provider, required, caller and public promises are all 42. The fixture uses language version `0.1.0.0.0`, holds an exact implementation and required-contract pin at the call site, and binds a single public interface. The runner takes the same package through a preview and commit in one daemon, then imports it into separate fresh daemons. This holds the package and source rows fixed across proof availability conditions.

```mermaid
flowchart LR
    P["Export contains eight verified attempts and no certificate"] --> I["Fresh import returns unchecked"]
    I --> C["First managed verify: generate and prove"]
    C --> W["Repeat: reuse local procedure verdicts"]
    I --> F["Commit with legacy verifier unavailable: ERROR"]
    I --> D["Read exact imported source and contract rows"]
    D --> N["Fresh detached Lean check"]
    D --> A["Check an exact separately supplied proof against the imported claim"]
```

The upper branches are actual Toolchain operations. The lower branches are a research comparison over the observed stored rows. The separately supplied Lean artifact is outside the production package and commit policy.

| Production observation | Result |
| --- | --- |
| Origin preview and commit | Export retains eight `VERIFIED` attempts with no certificate. They cover two runs each for provider body, caller body, required compatibility and public refinement. The timing journal observes two function chunks and one Boogie/Z3 batch across preview and commit. |
| Fresh managed import | Import reports `unchecked`. The draft initially copies the eight historical rows, with no local receipt cache or provenance markers present. |
| First verification after managed import | Two legacy function chunks and one Boogie/Z3 batch are generated again. The Boogie source digest exactly matches origin. Two scalar verdict cache misses and zero reused procedures are reported. Four fresh verified attempts enter the draft. |
| Second verification in the same importer | Two scalar verdict cache hits cover four reused procedures. The timing journal still has two function chunks and one proof batch. Four new attempt records enter the draft, even though the underlying procedure proof was reused. |
| Cold import and first commit with managed discovery absent | The import still reports `unchecked`, and the first commit returns `VerificationFailed` with scalar `ERROR` and the missing Boogie diagnostic. It writes no package. |

The archived run identifiers and statuses in the imported snapshot remain identical throughout. After the second preview the draft has sixteen rows while the original snapshot has eight. The result distinguishes stored verification attempts, local proof-cache reuse and independent certificate checking. Newly stored run rows alone cannot measure solver executions. The runner compares both the real report counters and the event journal for generation and solver invocations.

## Detached proof comparison

The runner rereads the imported SPG and reconstructs the exact provider body, required declaration, caller body and public guarantee. These match the archived subject from the mandatory scalar study. The detached proof uses the I64 equality and forwarding model from that study. Both changed-scope controls use previously captured SPG subjects from that study, while the live imported package stays intact. The admission projection binds the exact manifest and language edition, selected binding, implementation and contract rows, signature, required pin and a fixed Linux x86-64 research scope. It serves as a reproducible research identity for these comparisons.

| Detached input | Scope and proof result |
| --- | --- |
| Only the imported bare journal | The package supplies zero reusable proof artifacts. A fresh independent reconstruction produces four checked role judgments and one checked end-to-end result in Lean. |
| Same scope and separately archived Lean source | The exact recorded scope agrees. Lean rechecks the archived proof with the new consumer goal generated from the imported claim and accepts it. |
| Changed public equality from 42 to 41 | The provider and caller bodies still match. The scope identity changes, and reusing the old proof term against the new result equality separately yields a kernel type mismatch. |
| Same 42-valued equality under the fixture's alternate language edition | The mathematical goal matches but the exact scope differs. The replay declines applicability before invoking the kernel for that changed scope. |

This distinguishes semantic equivalence from evidence applicability. The unchanged goal in the alternate-edition control is insufficient to authorize reuse across source semantics. The changed public guarantee gives both an exact scope mismatch and an independent proof-type rejection. The base case explains how a native route could establish the fixture claim after cold import with no solver-only journal authority. It leaves a production certificate format, trust policy, cache and package admission interface to migration work.

The experiment trusts the pinned Toolchain's stored SPG and history observations, the narrow source decoder, and Lean's parser and kernel for detached proof checking. The managed reference also trusts the pinned Boogie/Z3 route. Rechecking an archived Lean source under an empty discovery path establishes this scoped proof replay. It does not establish a native production route, a proof of source decoding for arbitrary programs, or a clean required build. VCG-10 remains open.

## Reproduce

Use CPython 3.12.14, the pinned prepared Toolchain binary, Boogie 3.5.5 with .NET 8.0.419, Z3 4.13.3-1, and Lean 4.36.0. The [runner](VCG-SCALAR-COLD-IMPORT-01/check.py) pins the maintained sources, previous theorem source, receipt and tool digests. The [ledger](VCG-SCALAR-COLD-IMPORT-01/evidence.json) preserves the exact imported claim projection, report counts, reuse and refusal outcomes, and the consumer goal supplied to Lean. It verifies run identifier preservation within each run and omits timestamps and timestamped identifiers from the stable output. Hash seeds 37 and 91 reproduce identical ledgers. The diagram was compared with both observed paths. Hosted rendering was not exercised.

```sh
study=research/formal-verification/RT-33/VCG-SCALAR-COLD-IMPORT-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" \
  --server "$LLMLANG_SERVER_RESEARCH" --boogie "$BOOGIE" --z3 "$Z3" \
  --lean "$LEAN" --output /tmp/scalar-cold-import.json
cmp "$study/evidence.json" /tmp/scalar-cold-import.json
```
