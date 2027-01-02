# POB-025 guarded access to a length-indexed slice

- **Registry study** `contract-corpus-routing`, c3.
- **Experiment** POB025-GUARDED-INDEX-01.
- **Baseline** `4e70cf996ef4598521c62f59b98af55f22967a6c`.
- **Evidence** Ordinary authoring and publication, exact solver input and bounded native observations.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and scope

[POB-025](cases/POB-025.json) asks whether an admitted index selects
the requested element and whether the selected index is within the
declared length. The [preregistered protocol](POB025-GUARDED-INDEX-01/protocol.json)
fixes four lengths from 0 to 3 and five indices from −1 to 3.
For each length, the typed implementation takes a slice of that
length from the local array `[0, 1, 2]`. The original guard returns
−1 when the requested index is outside that slice. The second
guard returns −2 if the candidate's computed index would miss
the logical slice. It executes before any subscript operation.

The reference uses the requested index directly. The alternative
computes it by subtracting the distance to the end from the length.
The shifted control adds one. A separate scalar encoding returns
the selected index while using the same original admission guard.
Since each fixture element equals its own index, its return can
be compared with the intended index. General slice safety and
arbitrary array contents require separate obligations.

| Check | Expected outcome or falsifier | Observed result | Remaining scope |
| --- | --- | --- | --- |
| Ordinary native comparison | The reference and alternative match list membership and selection on all 20 inputs. The shifted candidate must have admitted discrepancies. | Both match at O0 and O3. For the six admitted inputs, the shift selects a wrong in-bounds element three times and its computed index misses the end three times. All 14 outside inputs per candidate reach the original guard. | Exact finite CPU executions using one slice fixture. The end guard prevents an invalid access even on the faulty path. |
| Ordinary required claims | A wrong body or unresolved required evidence must prevent strong publication. The public refinement and implementation checks are tracked separately. | The scalar reference reports two `VERIFIED` roles and publishes. The scalar alternative and shifted arithmetic report `UNSUPPORTED` for body conformance with diagnostic `expected a floating-point operand`, and verified public refinement. | The diagnostic leaves the shifted body unproved. The independently observed native mismatch supplies bounded evidence. |
| Typed required claims | Check each exact slice body under the same result range and value claims. Refuse publication if proof is unresolved. | All three typed bodies have `UNSUPPORTED` body conformance and verified public refinement. The ordinary diagnostic is `the source is outside the floating-point proof fragment`. All three commits refuse the required claims. | The typed verifier does not discharge either slice claim in this profile. |
| Capture and replay | Preserve the actual solver input, identify its scope and reproduce its replies. | The ordinary route selected direct Z3 through the floating-proof dispatcher. Both sessions sent the same [solver stream](POB025-GUARDED-INDEX-01/queries/). A detached replay returned 20 UNSAT and seven SAT replies to 27 individual checks; these are stream checks, not a count of verified obligations. | No Boogie input was emitted for these exact subjects. No checker certificate is asserted. |

```mermaid
flowchart LR
    A["Length and requested index"] --> G{"Original index admitted?"}
    G -->|No| X["Return -1"]
    G -->|Yes| I["Compute candidate index"]
    I --> B{"Candidate index inside slice?"}
    B -->|No| Y["Return -2 before access"]
    B -->|Yes| D["Read exact slice element"]
    C["Strong public and provided claims"] --> V["Ordinary verifier records body and refinement"]
    V --> P["Publication decision"]
```

The native observer independently constructs a tuple for each
length and walks its successive pairs to predict the fault.
Each run collects 120 calls. The unmodified and algebraic
routes each pass O1 and O2 on all six admitted rows per mode.
For the shifted route, only three rows retain a valid computed
index and none returns the requested element. The raw outside
rows have no O1 or O2 verdict. Native observations use a separate
plain-contract publication with the same exact bodies and a
different set of verified subjects. Its report is
`NO_OBLIGATIONS` and both native artifacts are `unchecked`.

## Reproduction and limits

Use CPython 3.12.14, the [pinned ordinary Linux x86-64 Toolchain environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts)
and Z3 4.13.3. The runner checks the input blobs and executable
digest, reads back exact stored bodies and bindings, and preserves
the direct solver input with a streaming capture. The
[seed 37 receipt](POB025-GUARDED-INDEX-01/evidence-37.json)
and [seed 91 receipt](POB025-GUARDED-INDEX-01/evidence-91.json)
agree on recorded claims, submitted queries and native values.
The complete O0 ELF digest differs across the two sessions,
and both digests are retained. O3 ELF identity matches.
The reason was outside this replay. A [subsequent linked-ELF comparison](../RT-33/RT-33-POB025-CDYLIB-IDENTITY.md) locates the ordinary O0 difference in read-only loaded data and the build ID.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-GUARDED-INDEX-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/queries-$seed" > "$out/evidence-$seed.json" || exit 1
  diff -r "$study/queries" "$out/queries-$seed" || exit 1
  diff -u <(jq -S 'del(.native.runs.O0.artifact_sha256)' "$study/evidence-$seed.json") \
    <(jq -S 'del(.native.runs.O0.artifact_sha256)' "$out/evidence-$seed.json") || exit 1
done
```

The exact results are categorical. The table and control-flow
diagram convey them without a timing or coverage chart. The
finite slice oracle and the independently replayed queries
check distinct observations. An independent human review and
hosted Mermaid rendering remain pending. The broader
[corpus-routing criterion](../../research-management/registry/stage-1.json)
remains open. A next verifier experiment would require ordinary
obligations that explicitly bind the selected index to slice
length and loaded value, and a source witness for the unchanged
shifted candidate under that route.
