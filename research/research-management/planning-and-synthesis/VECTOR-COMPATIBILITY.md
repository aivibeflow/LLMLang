# Which normalized choices have actually been tested together?

**synthesis-vector-compatibility/c2 remains open.** The index covers all 59 decision families, four bundles and 264 dependency entries at `f25b80b649f1b15fb717574890eefde24e694e25`. Seven rechecks touch 14 families at narrower scopes. The other 45 have no joint observation here. Even within those 14, equal results can coexist with a refused evidence transfer. No whole bundle can be approved from this comparison.

The [protocol](VECTOR-COMPATIBILITY-01/protocol.md) was published and verified at `677b17442b97fe12ed541bc2009404a0b7eb6392` before measurement. The [registered criterion](../registry/synthesis.json) asks us to

> Link each normalized vector to its supporting scope and dependency edges. Recheck material interactions on integrated profiles and document compatible, conflicting and unresolved combinations with their assumptions.

The earlier [feature audit](FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md) and [publication audit](PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md) remain scoped to their own features and gates. This comparison tests whether local compatibility supplies enough evidence for a larger combination.

## How to use the matrix

[Matrix JSON](VECTOR-COMPATIBILITY-01/matrix.json) preserves every alternative, cited evidence scope and open discriminator from [§3](../RESEARCH-OPTION-MATRIX-01.md#3-normalized-decisions), including alternatives without short codes. Use the numbered family and title, since codes such as N-A recur. Relative citations inside JSON resolve from the original option table. Each profile points to its exact §4 row and six central families in order (semantics, types, representation, evidence, execution, authority). The [dependency map](../RESEARCH-DEPENDENCY-MAP.md) line numbers resolve against the pinned revision. Anchors identify minimum constraints to recheck. Shared citations record identical source paths. Neither establishes that a dependency is satisfied. All map entries retain their original direction, including DEP-263 and 264.

[Pair index](VECTOR-COMPATIBILITY-01/pairs.csv) covers 1,770 unordered coordinates including the diagonal for each profile. A diagonal lists evidence about one family. A plus sign lists **separate** local experiments. Follow each key to the table below and the [measured dispositions](VECTOR-COMPATIBILITY-01/results.json). U means unresolved for that query. A key identifies a relevant projection, never approval of arbitrary alternatives within the pair. Each higher-order demand requires the entire corresponding fixture. Reversing producer and recipient remains a separate test inside directed ledgers.

| Bundle | Local observation under its own premises | Indexed coordinates / 1,770 | Missing bridge |
|---|---|---:|---|
| C1 pure-first | Immutable plan with explicit returned owner at axb | 28 | Real reader execution and lowering of this plan |
| C2 explicit ownership | Single mutable owner at axb | 50 | Binding the same parsed owner to native rollback and typed calls |
| C3 isolation | Actor with six explicit orders including axb | 28 | Scheduling, cancellation and real provider lifetime across those orders |
| C4 handlers | Synchronous dispatch at axb with available clauses | 50 | Re-entry and failed release across an ordinary typed continuation |
| Standalone | Target and descriptor experiments without an admitted bundle | 25 | Source-to-target correspondence for the named candidate |

The counts include local analogues and structural caller tags. Only parsed supplies a common execution and publication experiment for all four profiles. In particular, positions 7 and 49 point to several independent provider and caller checks. Their conjunction remains U. No evidence is transferred by matching a profile name.

```mermaid
flowchart TD
    A["Family pair and bundle"] --> B{"Same fixture and demand?"}
    B -->|No| U["Unresolved"]
    B -->|Yes| C{"Complete subject and observation?"}
    C -->|Missing| U
    C -->|Known mismatch| F["Conflicting for this demand"]
    C -->|Exact| D["Compatible within this observation"]
```

A correct refusal can satisfy the guard contract while demonstrating that a particular proposed combination conflicts. Absence of a provider or execution receipt alone supplies no counterexample.

## Rechecked interactions

Each row links its own evidence. The matrix records its family and DEP numbers. Counts use different units and cannot be pooled.

| Key and inputs | Supported | Conflict | Unresolved assumptions |
|---|---|---|---|
| [parsed](SAME-WORKLOAD-ASPECT-COMPOSITION-01/raw.json.gz), fresh parser and local Git/SQLite | Fixed axb agrees for 768 subjects. All 192 selected same-profile offers repeat successfully across 48 strata. | 576 crossed offers refuse, including 288 with equal complete schedule views. Retirement refuses 192. | One local authority and fixed provider. Equality at axb does not license reduction of the C3 roster. |
| [caller](TYPED-CALLER-PUBLICATION-01/evidence.json), archived RT-24 histories | 84 structural keeps require the old callee and Contract to remain available. | 36 rebinds change signature, effect order or ownership under the finite contract. | 48 rebinds and composed admission of keeps require matching installed proof and authority. |
| [rollback](OWNED-EFFECT-ROLLBACK-01/observations.jsonl), fresh C++ owner and synchronous handler | Both match the six-field oracle on all 784 sequential inputs each. | Dropping release events changes 392 per route. Discarding the failed owner changes 196 handler outcomes. | No asynchronous unwinding or parsed-source identity. |
| [backend](MATCHED-BACKEND-VECTOR-JOINS-01/evidence.json), archived arithmetic and ordered callback | 144/144 ordered instance pairs agree on finite observations. Warm, loaded and origin matches respectively total 52, 24 and 6. | Corresponding context mismatches total 48, 76 and 30. | Missing evidence totals 44, 44 and 108. No live probe, new timing or physical guest claim. |
| [move](DESCRIPTOR-RENUMBER-INTERACTIONS-01/raw-observation.json.gz), archived serial transfer | 12/15 normalized Linux and WASI moves match. | Three vacant destinations differ on source retention after refusal. | No atomicity claim or typed WASI route. |
| [typed](TYPED-DESCRIPTOR-PROVIDER-01/observations.json.gz), archived native typed caller | Each provider matches its own oracle for 15 inputs per mode and optimization, duplicate/move at O0/O3. | Self transfer distinguishes dup2 and flags-zero dup3 in three cases per mode and level. | Unchecked native imports and no cross-target typed admission. |
| [read](CHECKED-READ-VECTOR-JOINS-01/cells.json.gz), fresh Linux pipes | 2,484/8,640 cells satisfy the specified checked request and logical charge, including correct pre-effect refusals. | 1,368 change the numeric domain, provider or settlement. | 4,788 lack an integrated route or receipt. Only 684 calls executed. |

For the **same 48 selected subjects**, the clean C4 route admits publication but omission of one of six clauses causes 243 of 288 execution attempts to refuse. In 28 refusals a write had already occurred. The other 45 omissions leave execution unchanged. This joins subject IDs and clean profile evidence to the omission controls. No mutated packet was submitted. Moving a refusal earlier than the first missing clause could erase an observable write.

In the read workload, 255+1 under checked addition never reserves. Wrapping can start a zero-length effect. For request 11, short and overread both deliver three bytes, yet consume three and eleven respectively. [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md) accepts hierarchical resource policy and [ADR-065](../../../draft/adr/065-affine-resource-contracts.md) accepts affine contracts. The sequential pipe wrapper tests a logical unit and one release. It supplies no maintained authority, complete affine checker, concurrent settlement or terminal retry evidence.

## Independent checks and reproduction

[Validator](VECTOR-COMPATIBILITY-01/validate.py) compares the titles with the independent residual census, restores complete option rows, rebuilds anchors from the protocol, parses dependency endpoints, and expands the Cartesian relation from the fixture side. It derives admission from selected subject trees and compares complete view digests. It checks the read grid against arithmetic bounds, available offers, observed counts and charge. It recomputes rollback differences, caller mutation classes and backend contexts. The descriptor checks use the existing independent trace oracles over pinned raw observations. Shared inputs and oracle code limit independence. Mutation tests reject omission, duplication, stale base, substituted family, substituted dependency, wrong subject and a changed verdict at identical inputs.

Reproduced in a clean worktree at `72432abfe6d1265a5082ddfed9f565ba3a8bc745` with Python 3.12.14, Git 2.56.1, g++ 14.2.0 and GNU readelf 2.44. From repository root with full historical objects available, use the following commands. Fetch missing commits by the exact baseline in each upstream protocol or the caller receipt's exact_inputs keys. The [script](VECTOR-COMPATIBILITY-01/replay.sh) stages historical read pins in a temporary directory, preserving the old scope. Prior raw references above matched the replay, excluding the optional backend probe which was absent here.

```sh
set -eu
d=research/research-management/planning-and-synthesis/VECTOR-COMPATIBILITY-01
out=$(mktemp -d)
python3 -B "$d/matrix.py"
git diff --exit-code -- "$d/matrix.json" "$d/pairs.csv"
bash "$d/replay.sh" "$out"
python3 -B "$d/validate.py" "$out" > "$out/actual.json"
cmp "$out/actual.json" "$d/results.json"
```

Setup corrections included fetching missing historical objects, co-locating the rollback receipt with its raw ledger, preserving final cells on 26 Markdown rows without trailing separators and fixing validator indentation before clean replay. No fixture or decision-rule change. These are deterministic counts over frozen rosters, with no sampling inference. The table conveys the denominators directly. Mermaid rendering was not independently tested.

**Remaining test.** The mapping is complete at family granularity. The seven fixtures do not establish that every other material interaction has been rechecked. For example, pair 9/47 (optional values and sum ABI) needs one admitted typed caller and two pinned encodings for omitted, explicit null, zero and nonzero inputs. Compare returned tag and payload under the same provider and authority. An identical defaulted read with a changed tag conflicts with exact preservation. Keep absent receipts unresolved. Apply each remaining family's recorded discriminator before extending coverage. No architecture selection or criterion transition follows.
