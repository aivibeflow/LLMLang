# One parsed source across four source-to-publication candidates

[PLAN §6.4](../../../PLAN.md#64-synthesis-from-vectors-to-complete-specifications) compares integrated candidate specifications under common requirements. The [earlier enumeration](INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md) evaluates 576 combinations for one bounded workflow. The [four-profile audit](PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md) holds the exact publication gate fixed with 32 behavioral cases. This follow-up joins the [parsed source and full 768-case resource corpus](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md) with that gate. The comparison tests source-to-publication composition through exact observations, immutable objects and a local authority transaction. It leaves whole-language performance and implementation rankings open.

## Complete candidates within the measured contract

Each bundle contains the closed typed source fragment, one execution policy, the exact provider and scoped action identity, an explicit outcome with effect order and ownership, an artifact stored in Git, and an SQLite selection transaction with expected parent and publisher generation. The comparative binding and build options are defined separately in the earlier enumeration. This fixture implements one exact binding envelope and one publish path for each source policy.

| Bundle | Execution policy | Declared observable |
| --- | --- | --- |
| C1 | Immutable state and effect description | One fixed delivery order, exact output, full trace and returned settlement |
| C2 | Imperative state under one owner | Same fixed order and observable, with mutations encapsulated by the owner |
| C3 | Actor mailbox with an explicit delivered message sequence | All six deliveries, with one exact full observation per delivery |
| C4 | Synchronous handler requiring every used effect clause | Same fixed order and observable, with explicit authorization of handler operations |

```mermaid
flowchart LR
    R["One typed source and 768 inputs"] --> Q["Interpret with C1, C2, C3 or C4"]
    Q --> T["Check control flow, effects, ownership and exact delivered order"]
    T --> F["Bind result, journal, settlement and source into a Git tree"]
    F --> A["Check provider, declared order set, publisher generation and parent"]
    A --> |"Applicable"| P["Append atomic local selection in SQLite"]
    A --> |"Mismatch"| K["Keep the prior selection and history"]
```

The parsed source evaluator records branch decisions across 11 call sites and four branches. Its independent trace controls and archived per-order digests remain in scope. Each publication snapshot includes the execution view, typed evaluation journal and returned settlement. One process builds and reads immutable Git trees in a disposable catalog. An SQLite WAL transaction is the only local publication authority applied here. Revocation and recovery scenarios are ordered calls. The fixture neither runs a real LLMLang runtime for these four profiles nor measures concurrent publishing races.

## Common comparison and sensitivity

All 24,576 joint checks match the expected dispositions for 768 inputs × four profiles × eight checks. Every case first publishes, then retains the previous selection during six attempts, then publishes an exact retry. The six attempts distinguish scalar-only evidence, reversed trace, old provider, incomplete schedule evidence, revoked generation and stale parent. The incomplete schedule attempt produces an idempotent already-selected response in C1, C2 and C4, where the one supplied order is exact. All 768 C3 attempts with that same one-order packet refuse because they require all six. History contains exactly two successful selections for each profile/case. Git's object check passes.

Every actor case admits six distinct full outcomes. Across those six, 480 cases have one scalar balance and 288 have two. An exact single ordered observation suffices for the fixed-order candidates. It cannot cover C3's admission envelope even when a scalar projection happens to be invariant. Restricting C3 to a governed order or changing its advertised observation from full trace to a scalar would create different bundles with different properties. Accepting one evidence packet for two different declared scopes would fail the checked gate.

| Common criterion | Comparable finding and remaining unknown |
| --- | --- |
| Coherence | The four bundles reach one exact local selection boundary if schedule scope is represented. A one-order publication envelope fails for the full C3 scope. |
| Correctness | All fixed-order candidates agree with the independent finite checker on complete outcomes. C3 checks each named order. Production translation, physical resource lifetime and general fairness stay conditional. |
| Expressiveness | Every candidate expresses the same two requests, one cancellation and bounded settlement. C3 also admits all six orderings by design. Coverage of other application domains is unknown. |
| Simplicity | C1 carries an immutable description, C2 and C3 share one mutable owner, and C4 names every handled operation. No independent human or agent difficulty ranking was measured. |
| Feasibility | Each candidate executes on the shared host and common catalog under the experimental parser. Full candidate implementations and target availability remain open. |
| Performance | No paired whole-pipeline times or costs were collected for this experiment. |
| Incremental behavior | Exact parent, provider and scope each prevent stale reuse. Comparable native within-candidate edit cost remains unknown. |
| AI-agent usability | Same source shape can expose the same typed inputs. No isolated live comparison of changes, repair or token cost is available. |
| Interoperability | Common profile observations fit the exact catalog envelope. No common foreign ABI route was implemented for all four execution policies. |
| Evolvability | Exact provider rebinding retains an inspectable history under applicable evidence. General version changes and multi-parent migrations need their own tests. |

The recommendation is conditional on the hard application requirements. If one fixed order and exactly one ordered response are mandatory, retain C1, C2 and C4 as admissible and require a separately supported order restriction for C3. If all six actor schedules must be represented, use a schedule-indexed observation and evidence envelope. Every current candidate needs that extension if it advertises more than one order. Authority, exact scope and completed settlement are admission conditions. They remain necessary under any weighting of speed, simplicity or usability. Among admitted fixed-order candidates, unknown criteria allow different rankings and the present data supply no defensible numerical weight or dominance claim. The study therefore reports the common measured behavior and the missing measurements instead of scoring generic language suitability.

## Reproduce

Use CPython 3.12.14, Git 2.56.1 and SQLite 3.53.1 on the pinned study checkout. The [runner](PARSED-PUBLICATION-01/run.py) records exact source bytes, replay inputs and observed disposition frequencies. The [receipt](PARSED-PUBLICATION-01/evidence.json) summarizes the complete finite run, records exact hashes and binds all 6,144 retained selection rows through a digest. GitHub diagram rendering remains unverified. The diagram was checked against the actual interpreter, immutable evidence and catalog gates.

```sh
fixture=research/research-management/planning-and-synthesis/PARSED-PUBLICATION-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" > parsed-publication.json
cmp "$fixture/evidence.json" parsed-publication.json
```

[Dependency map](../RESEARCH-DEPENDENCY-MAP.md) · [Option matrix](../RESEARCH-OPTION-MATRIX-01.md) · [Scope of the independent earlier enumeration](INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md)
