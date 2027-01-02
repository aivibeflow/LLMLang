# RT-32 — Rotating one premise for an exact two-edge caller

- **Registry study** conditional-proof-authority, c2.
- **Experiment** TWO-EDGE-PREMISE-AUTHORITY-01.
- **Baseline** 51c6cc70fc15581d8652d68a9459fd76190bd47a.
- **Evidence** Fresh ordinary Toolchain publication and cold import, exact stored call obligations, two independent Lean installations, and competing local display policies with one transactional gate.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Exact two-edge subject

Can a local proof authority rotate one occurrence's receipt while a fixed ordinary caller still requires the other occurrence and their shared leaf? The [preregistered protocol](TWO-EDGE-PREMISE-AUTHORITY-01/protocol.json) at 71f679bd reuses the [published acyclic fixture](RT-32-PRODUCTION-ACYCLIC-RANK.md). The prior [SQLite comparison](RT-32-CONDITIONAL-PROOF-PUBLICATION-AUTHORITY.md) exercised one provider and leaf per binding, and the [stored callee study](RT-32-STORED-CALLEE-ISSUER-BOUNDARY.md) tested issuer identity for a single ordinary edge. Here two distinct exact required contracts refer to one actual implementation and one provided leaf obligation. Earlier valid evidence for the first edge does not satisfy the second required domain.

The ordinary caller takes an I64 input between 0 and 2. It calls the same selected increment implementation twice. The first occurrence requires input between 0 and 2, and the second requires its intermediate value between 1 and 3. The provider's own contract admits 0 through 4 and returns input plus one. The exact ordinary caller contract yields input plus two. Fresh publication and cold import reproduced the original graph and selected stored tables. Both native compatibility obligations appear in the exported package and in verified preview run records. The selected optimized native export returned 2, 3 and 4 for all three admitted inputs. The ordinary artifact and cold import report unchecked as separate observations. No external Lean claim entered the ordinary gate.

~~~mermaid
flowchart LR
    A["Fixed ordinary caller and its two stored call sites"] --> L["Conditional caller theorem"]
    A --> F["First occurrence, required domain 0..2"]
    A --> S["Second occurrence, required domain 1..3"]
    P["One shared provided proof on 0..4"] --> F
    P --> S
    L --> T["Strict local simultaneous closure check"]
    F --> T
    S --> T
    P --> T
    E["Per-role checker selection and current epoch"] --> T
    T --> H["History and separate current applicability"]
~~~

The runner decodes the stored source offsets and joins each argument flow to its exact ordinary compatibility row. The [independent audit](TWO-EDGE-PREMISE-AUTHORITY-01/audit.py) reconstructs the two exported obligation hashes and verifies that the source substrings have the matching exact callee, required contract and argument. The fixture scope also binds the stored interface and shared provided obligation. It is unchanged across all local cases.

## Mathematical and policy evidence

Both pinned Lean 4.34.0 and Lean 4.36.0 independently check the generated shared fact, both scope-indexed required facts, the conditional caller theorem and its composition. The shared lemma has an empty axioms list. The other four checks use only propext and Quot.sound. Both kernels reject giving the exact first proof to the second occurrence's required type. The first and second proof terms depend on the shared provided statement as source-level projections. Dropping the shared receipt in the policy gate preserves the locally available theorems but blocks current evidence closure.

The [case expectations](TWO-EDGE-PREMISE-AUTHORITY-01/cases.json) are compared against the local SQLite gate under the two existing display policies. Closed-only exposes an accepted closed result and hides an incomplete result. Conditional-draft displays the labelled incomplete or disputed result while applying the same closed publication transaction. The SQL transaction rereads the exact scope, epoch and predecessor and recomputes currently allowed receipts. In the between-preview-and-commit case, a separate connection updates the second occurrence's authority after preview and before commit. The old preview supplies no write authority.

| Local control on the fixed caller | Observed scope and authority result |
| --- | --- |
| Initial exact evidence or compatible old/new overlap | Both distinct edges and the shared role close and publish. |
| Missing shared leaf | Both occurrence rows remain individually exact, but transitive closure reports missing shared evidence and refuses publication. |
| Missing second receipt or offer of the first receipt in its slot | Reports missing or stale second evidence respectively. Other role identities remain intact. |
| Rotate only the second occurrence with the old proof still offered | First and shared evidence remain current. Closure refuses while the only second receipt is stale. |
| Same rotation with the compatible new second receipt also offered | Closes and publishes using first and shared from the old checker and the second from the new checker. |
| Exact withdrawal of second or shared authority | Blocks closure at the corresponding required role without changing source or mathematical proof. |
| Second occurrence dispute | Blocks closure. Only the conditional-draft policy exposes a labelled disputed draft. No fabricated conflicting theorem is submitted. |
| Rotate the second occurrence between preview and commit | The preview was closed. The transaction rereads the changed epoch and refuses the stale request. |
| Publish, then withdraw second authority | Exact history remains byte-identical when reopened. Later applicability ends and the earlier snapshot retains its historical status. |

Each policy checks 12 cases and writes four closed history rows. Three remain currently applicable in their respective isolated databases. The [independent receipt](TWO-EDGE-PREMISE-AUTHORITY-01/evidence.json) reconstructs the exact local receipt manifests, including the mixed A/B current selection and the unchanged histories. The policy cases use genuine separately kernel-checked source and module hashes as evidence identities, with modeled authority in a disposable database. Neither issues nor retires an ordinary Toolchain receipt. The replayed MCP schemas still offer no Lean issuer selection, rotation or revocation fields in the evaluated route.

## Reproduction and open boundary

Use Python 3.12.14, the pinned server from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1, Boogie 3.5.5 with .NET 8.0.419, Z3 4.13.3, rustc 1.85.1, and both pinned Lean installations. The executable fingerprints and stored native verifier digests are recorded in the exact [seed 37](TWO-EDGE-PREMISE-AUTHORITY-01/raw-37.json) and [seed 91](TWO-EDGE-PREMISE-AUTHORITY-01/raw-91.json) receipts. Set BOOGIE, DOTNET_ROOT and Z3 to the pinned ordinary verifier environment, and use the remaining pinned executable paths as follows.

~~~sh
study=/path/to/TWO-EDGE-PREMISE-AUTHORITY-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$LEAN_434" "$LEAN_436" > "$out/raw-$seed.json"
done
python3 -B "$study/audit.py" "$out/raw-37.json" "$out/raw-91.json"
~~~

The seeded results match after separating the two fresh publication snapshot identities. The native output and exact optimized artifact digest agree. [Criterion c2](../../research-management/registry/stage-2.json) remains open for ordinary issue and withdrawal under actual deployed authority and its current-applicability consequences. The observed transaction compares explicit local operation order. It provides no concurrency, issuer authentication, general compiler correspondence or production gate claim.
