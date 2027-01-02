# RT-05 — Integrated SPG storage and identity recheck

- **Research scope** — [PLAN §1.1](../../../PLAN.md#11-semantic-program-graph-and-program-representation) and [§1.2](../../../PLAN.md#12-semantic-identity-hashes-and-canonical-encoding).
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`. Digest migration retains its separate source archive.
- **Status** — Completed for the bounded replay and synthesis below. The common production schema is open.
- **Decision status** — The existing accepted decisions apply within their scopes. This report proposes no adoption.

## Questions and evidence boundaries

Can a candidate retain the same typed SPG while changing its physical layout? Which edits require new semantic or evidence addresses even when most bytes remain reusable? The bounded alternatives are whole-snapshot storage, callable-sized values, shared expression blocks, separately addressed evidence receipts and shared certificate payloads. The identity tests compare exact operation and implementation pins, an operation address that includes the provider, and addresses that omit part of their semantic context.

The replay fails if an archive reconstructs different semantic bytes, if hash domains or canonical byte checks conflate a seeded input, or if independently checked full observations disagree with the native fixture. The relevant accepted decisions are [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) for exact implementation pins, [ADR-027](../../../draft/adr/027-scalar-spg-relational-projection.md) and [ADR-028](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/028-structure-relational-projection.md) for the scoped typed projections, [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md) for repository dumps, and [ADR-069](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/069-package-verification-run-history.md) for verification-run history.

```mermaid
flowchart LR
    V["Immutable typed value and exact dependencies"] --> I["Semantic address"]
    B["Exact snapshot bindings"] --> X["Execution inputs"]
    I --> X
    I --> E["Claim-specific receipt"]
    M["Selected physical archive layout"] --> R["Reconstruct and admit exact typed graph"]
    R --> I
    P["Stored certificate or test output bytes"] --> E
```

Physical layouts must restore the same typed values and selection context. An executable cache additionally needs all action inputs. An evidence receipt binds the exact claim and evidence applicability regardless of which object layout stores the certificate bytes.

## Storage and canonical representation

| Boundary and comparison | Replayed result | Reasonable use and unresolved costs |
| --- | --- | --- |
| Typed graph interchange, grouped versus split objects | All 54 archives restored identical graph bytes and agreed on 5,832 result and trace observations. On the 64-entry local-body edit, the snapshot used 139,101 new bytes, the value layout 27,076 and the expression layout 27,153. | Callable-sized physical values offer a starting point for scoped changes. Use an ordered expression block only with its typing and exact-reference context. The fixture uses flat manifests and synthetic edits. [Graph storage](RT-05-SPG-OBJECT-GRANULARITY-2026-11-24.md) |
| Verification evidence, exact receipt versus physical payload | At 256 claim revisions with one subject-only edit, the bundle writes 188,959 bytes, per-receipt embedding 17,934 and shared payload 17,384. Reusing an old receipt for a distinct subject fails despite identical payload bytes. | Separate a payload address from its claim-specific receipt. The figures are uncompressed logical bytes. They supply no native I/O, packing or signing-cost result. [Evidence layout](RT-05-VERIFICATION-EVIDENCE-GRANULARITY-2026-11-25.md) |
| Structured cyclic references | Of 19,683 small type graphs, 3,968 passed by-value layout admission. For 11,904 single-member edits, addressing changes agreed with independent reverse reachability on the fixed topology. | Use a versioned strongly connected group domain for permitted exact cycles. Keep guarded layout and runtime recursion validation separate. A topology edit can regroup members and has different invalidation behavior. [Recursive representation](RT-05-RECURSIVE-REPRESENTATION-BOUNDARIES-2026-11-25.md) |
| Typed wire and digest scope | Both independent canonical readers agree on 14 typed-byte cases. Suite admission agrees with the expected disposition on all 224 requests. | Bind interpretation and exact byte representation. Default host number parsing cannot recover arbitrary I64 values. SHA-256 and SHA-512 are tested locator algorithms, with permission supplied separately. [Canonical typed wire and suites](RT-05-CANONICAL-TYPED-WIRE-AND-SUITES-2026-11-25.md) |

A candidate shared model uses separately addressable immutable interfaces, contracts, types and operations when their independent meaning is reused. A body publishes exact typed dependencies and remains addressable as one implementation with optional context-preserving physical blocks. A test definition, model and proof each have their own typed semantic or evidence role. When a dependency is evidentiary rather than semantic, bind a separate applicability receipt instead of folding an arbitrary proof retrieval path into executable identity. The existing [typed graph schema proposal](RT-05-TYPED-SEMANTIC-PROGRAM-GRAPH.md#3-candidate-graph-model) gives the typed kinds, reference policy and selection boundary. Direct production export/import for all these roles in one common schema still lacks evidence. An experiment composing all roles must preserve and edit their exact references, then test typed admission, current proof applicability and independent execution observers after import.

## Resolve operation identity, conformance and lifecycle separately

| Question | Candidate and evidence | Decision condition |
| --- | --- | --- |
| LL-001 and LL-005 | A contract-level candidate `OpHash` binds the typed interface, full allowed observation relation and interpretation profile. A candidate `ImplHash` binds the exact canonical body, profile and material exact dependencies. A call may resolve through a separately pinned selection context. | The native byte fixture's six within-context provider pairs share the contract key but have different exact bindings and observations. An exact implementation call logically needs the binding selected by the accepted implementation profile. The reusable operation is a candidate for callers justified by the full relation. |
| LL-002 | A scoped catalog allocator maintains names, immutable program addresses and managed lifetime identifiers. Atomic compare-and-set publication checks exact predecessors and retained tombstones. | The fixture agrees with the independent expectation on all 36 paired requests. Exact historical pins may resolve only with the relevant archive policy. A bare current alias or equal payload bytes do not identify the historical lifetime. Authority, retention and distributed publication remain project choices. |
| LL-004 | A canonical profile includes type, domain and version in the exact bytes, and treats a digest as a locator checked independently of admission. Dual locators preserve bytes. A closure that drops the old suite requires rewritten exact links and a separate evidence decision. | The 20 migration controls reproduced, including interrupted staging, corrupted bytes, mismatched aliases and a synthetic collision. The new closure replaces exact evidence subjects, so transferable conformance would require a separately checked relation. This does not compare production hash latency or collision probabilities. |
| LL-008 | The `CCHash` denotes the conformance predicate and constraints for an exact operation. A `CandidateSetHash`, where used, identifies finite search results. Conformance evidence separately binds an exact claim, implementation and applicable assumptions. | The native fixture falsifies using independently projected result and trace sets as admission evidence. Experimental conformance requires the paired observation relation. The project still needs the policy that authorizes evidence producers, trust and revocation. |

The operation-identity replay checked all 2,560 observations across two arithmetic contexts, five providers and 256 inputs per provider. A separate codebook interpreter independently recomputed full membership and marginal membership. The mixed provider's marginal results give 511 false admissions. The one genuinely allowed mixed observation is at saturated input 255, where both allowed values coincide. The trace still matters. Omitting the arithmetic context also makes the boundary case ambiguous under the same symbolic contract. Lean 4.36.0 checked all four named facts with the same empty axiom lists as the archived output. It establishes the corresponding facts about the mathematical model, with no native compiler correspondence theorem.

For synthesis, retain operation, implementation and binding as separate candidate layers. Add an independently established source and runtime relation before reasoning about a general backend from this finite result. Retain same-profile contextual interpretation and exact pins as premises. Prefer distinct canonical domains and explicit staged migration with verification. New evidence of equivalent effectful or recursive execution whose full typed inputs remain equal but whose observation differs would falsify the proposed sufficiency of the current identity boundaries.

## Reproduce

The [replay runner](INTEGRATED-IDENTITY-REPLAY-01/check.py) verifies each normal runner against the plan baseline and launches it under its recorded environment. It runs digest migration at `2a780731513f21c0028bf43e94bfae9d37041ac5` with the exact published fixture overlay. It records an evidence digest for every comparison. Seven JSON ledgers and the Lean axiom output matched byte for byte. The native ledger differed only in kernel version, 6.18.64 versus 6.18.57. All binaries, canonical keys and observation rows agreed. The host used CPython 3.12.14, Node 24.22.3, Git 2.56.1, Debian GCC 14.2.0-19 and Lean 4.36.0. The focused graph test command additionally passed 33 tests. [Replay receipt](INTEGRATED-IDENTITY-REPLAY-01/evidence.json)

```sh
fixture=research/semantic-representation/RT-05/INTEGRATED-IDENTITY-REPLAY-01
out=$(mktemp -d "$PWD/.rt05-integrated.XXXXXX")
python3 -B "$fixture/check.py" "$LEAN_436" "$out/evidence.json"
(cd research/PROTOTYPES/DEPENDENCY-GRAPH-01 && python3 -B -m unittest \
  tests.test_spg_representation tests.test_spg_admission tests.test_semantic_graph tests.test_persistence)
```

The earlier storage studies retain both byte ledgers and their reproducible evidence comparisons. This recheck adds a categorical cross-study comparison. Q1–Q3 pass for these pinned fixtures. Q4 passes for the stated controls and independent observation recount. The replay shares the typed models and input corpus with the published experiments. The new recount independently handles arithmetic boundaries and observation correlation but does not take the place of source-to-machine proof. Q5 passes because the recommendation bounds the alternatives and keeps unresolved identity and schema decisions open. Mermaid syntax was inspected as source.

## Identity policy comparison at lifetimes and recursive edges

The [exact lifetime pilot](RT-05-OPERATION-LIFETIME-2026-11-25.md), [typed transition pilot](RT-05-EVOLUTION-AND-LINEAGE-BOUNDARIES-2026-11-25.md) and [catalog publication pilot](RT-05-STABLE-ID-PUBLICATION-2026-11-25.md) reproduce at the plan baseline with CPython 3.12.14 and hash seed 37. Together they compare the following options for LL-002.

| Authority and identity | Rename and revision | Split and merge | Historical execution |
| --- | --- | --- | --- |
| Content-only address issued deterministically by the encoder | A discoverability-only rename may preserve a value key. A semantic revision changes it. Identical values can represent different managed occurrences. | Exact values can be shared. Assignment to independently managed successors needs an explicit lineage relation. | Resolves the old value bytes if retained. An address alone supplies no current retention or execution authority. |
| Authored identifier scoped to an authorized catalog | Preserve an identifier if the same slot and lifetime have an explicit continuity decision. | Issue fresh successor IDs and keep exact predecessor and selection links. Admission must check authority, collisions and tombstones even for manual IDs. | Resolve the exact published pair under the active archive policy. The actor asserting a name alone cannot replace a stored pair. |
| Generated identifier issued by the catalog publisher | Allocate under the same namespace and publication checks. A generated ID avoids reliance on the display name. | The fixture uses current generation, present predecessors and disjoint fresh IDs, with terminal retirement of consumed IDs. | The same archive-policy requirements apply. Generation and allocation protocol do not themselves provide readable historical objects. |

The exact-pair resolution matched all 112 checkpoints. Substitution by latest stable ID gave eight wrong exact targets and 16 unexpected denials. Reuse of the original alias yielded 12 wrong targets, 40 unexpected denials and eight unexpected admissions. Resolving by active equal bytes gave four wrong targets, 20 unexpected denials and four unexpected admissions. The checked lifecycle requires namespace authority and exact selection state. It gives no throughput or security ranking for real distributed allocators. A production authority mechanism and retention obligations remain separate decisions.

For LL-001, the candidate `OpHash` payload is the domain and schema version, exact interface digest (including observable calling semantics), exact public contract digest (including ordered observations) and the applicable semantic profile. The candidate `ImplHash` binds the same admitted interpretation through its exact operation or provided-contract inputs, the canonical typed body and its ordered exact references. A provider change can preserve `OpHash` while changing the binding; a native build closure also pins the artifact and relevant target and tool inputs. A normalization-only rename preserves graph bytes; a public-name change may modify the interface when the admitted profile includes it. For recursive groups, bind exact member payloads and local selectors inside one separately versioned group and exact outgoing group references outside. The checked fixed-topology changes need no cyclic hash preimage. Dependency closure and guard selection still matter for executing operation calls.

The conditional recommendation is a scoped allocator with explicit lineage and archived exact-pair resolution when a retention policy permits it. Prefer typed operation and implementation envelopes with separately recorded binding authority. Reverse the recommendation if a production admission profile can reconstruct predecessor/successor and archived observations from a simpler identity without introducing the recorded false admissions or denials. [Candidate wire comparison](RT-05-CBOR-IDENTITY-AND-MIGRATION.md) gives the exact two-format re-encoding evidence and preserves the independent architecture choice.
