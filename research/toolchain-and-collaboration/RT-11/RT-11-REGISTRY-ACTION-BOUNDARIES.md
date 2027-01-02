# RT-11 — Registry, edition and proof reuse boundaries

PLAN §3.3 asks how a semantic action can keep exact input identity across changes to the language and its tools. The append-only registry assigns an ordered meaning to the coordinates of `LanguageVersion`. A recognized registry and edition permit decoding of a package manifest. Proof reuse also requires the exact inputs consumed by a particular obligation. Conformance checks the body against its provided contract. Refinement checks that the provided contract covers the public contract, including its admitted inputs and promised outcomes.

This experiment joins three bounded checks. A package is committed and imported through the Toolchain Server. An independent encoder hashes the registry and an illustrative verification request. The maintained scalar and floating-point proof-reuse checks then exercise the server through its ordinary MCP tools.

```mermaid
flowchart LR
    A["Ordered registry coordinates"] --> D["Validate digest and edition on import"]
    P["Published package manifest"] --> D
    D --> V["Verify admitted workspace"]
    V --> G["Generate exact obligation"]
    T["Proof tool and bound premises"] --> R["Check applicability of a cached verdict"]
    G --> R
    R --> C["Reuse verdict or run a fresh check"]
```

The first gate is exercised with manifest changes. The later gates are observed through reports and journal counts. The separately computed candidate action key is a comparison model for the input boundary. Its fields and encoding do not describe the production verdict key.

| Intervention | Observed result |
| --- | --- |
| Exact exported registry and edition | Independent encoder agrees with the manifest. Import returns the published snapshot. |
| Appended or reordered coordinate digest with original edition | Both imports refuse the unknown digest. The candidate prefix check accepts the append as a registry evolution and rejects both reordering and duplicate coordinates. A server using the new registry was outside the experiment. |
| Original registry with unknown edition | Import refuses the edition. |
| Verify then commit the same scalar body and contract | Commit reuses obligation generation and verdicts without another solver run. |
| Change body result or guaranteed result alone | Each causes a fresh check and a failed commit. A different supported edition uses fresh obligations. |
| Change the proof tool wrapper bytes or import into a fresh catalog | The tool change refreshes the verdict while preserving obligation generation. The fresh import runs proof search. |
| Add an unreferenced function | Four existing obligations remain reusable. The new body generates its own. |
| Rebind the floating provider under the same public contract | The caller retains its applicable body and precondition receipts. The provider body is freshly checked. A weaker provider guarantee fails public refinement. Changing the caller's public premise also prevents caller reuse. |

In the candidate experiment, each of five one-field changes alters the verification key. An edition-only key aliases four cases that change the registry, tool subject, exact closure or premises. This tests equality in a finite input roster. It supplies no collision bound or sufficiency theorem. The tool subject is the SHA-256 of the local server executable. Full `ToolchainIdentity` would also need the relevant proof binaries, configuration and dependency closure. The closure and premise strings are labels in the model. The real controls above exercise those dependencies through the implementation.

Keep package decoding and action reuse as separate admissions. Retain the exact registered coordinate order and edition, and bind each verification receipt to its actual subject, inputs, tool identity and applicable premises. Reuse generation and solver verdicts independently when their inputs differ. A successful body check cannot substitute for public refinement. The [three-identity native study](RT-11-SEMANTIC-ACTION-ARTIFACT-IDENTITIES-2026-11-25.md) covers compilation and object bytes. The [signed rebuild study](RT-11-SIGNED-REBUILD-ADMISSION-2026-11-25.md) exercises separate local authority and byte-agreement gates. Cross-version translation, a general completeness or proof-transfer theorem, and distributed cache authorization remain open.

## Reproduce

Use the locked Toolchain Server with Rust 1.85.1, Boogie 3.5.5, .NET 8.0.419, Z3 4.13.3 and CPython 3.12.14. The new fixture starts from repository revision `7d10c00597e1432a63814f774a17704cd26f9ba1`. The [runner](REGISTRY-ACTION-BOUNDARIES-01/run.py) records the exact server and relevant input digests. The [ledger](REGISTRY-ACTION-BOUNDARIES-01/evidence.json) preserves categorical results and grouped journal counts. Runs with different Python hash seeds agreed byte for byte. No latency was measured. The Mermaid flow was inspected against the code. GitHub rendering was outside the validation.

```sh
fixture=research/toolchain-and-collaboration/RT-11/REGISTRY-ACTION-BOUNDARIES-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > registry-actions.json
cmp "$fixture/evidence.json" registry-actions.json
```
