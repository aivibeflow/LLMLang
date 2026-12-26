# Exact publication for a two-order actor scope

- **Registry study ID:** [`synthesis-aspect-coverage`](../registry/synthesis.json)
- **Research item:** Synthesis §6.1, `TWO-ORDER-ACTOR-PUBLICATION-01`
- **Status:** Completed for the bounded parsed workload and local publication cohort
- **Outcome:** Supported within the declared and tested scopes
- **Decision status:** No decision requested
- **Baseline:** `e279317eaba866ceb51f742d388fceec832a7ef7`, PR #1090
- **Evidence type:** Executable typed-model replay, independent trace checks and local Git/SQLite observations
- **Updated:** 2026-12-20
- **Normative boundary:** Exploratory only

## Problem and hypotheses

The [parsed candidate comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md) checks one fixed order for C1, C2 and C4, and compares single-order evidence with the full six-order C3 actor claim. The [schedule specification-space study](SCHEDULE-SPECIFICATION-SPACE.md) enumerates intermediate rosters without executing them at the publication boundary. This study picks one previously unexercised two-order actor scope and runs it through the same parsed workload, an explicit delivery guard and the actual earlier Git/SQLite gate.

The hypothesis is that the exact two-order claim composes with the existing local gate when the selected evidence names both allowed orders and their corresponding complete observations. Exact claims about another roster, even a matching superset under the same provider, lack this scope. A separately validated reissue can construct the precise narrower claim from suitable broader observations. Equal final balance alone is insufficient when the claim includes the ordered resource effects and settlements.

## Completion criteria and evidence

| Criterion and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| c1 · The parsed comparison connects four restricted source profiles to a common publication gate. | Preserve the existing type and scope restrictions. | Existing criterion is met by its registered evidence. | [Parsed comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md) | No new c1 claim. |
| c2 · For each candidate, map the semantics, type, ownership, effect and security requirements to the same workload and assumptions. Identify gaps and withhold claims where evidence applies to a different profile. | Failed type or trace correspondence, a guard that evaluates an excluded delivery, or acceptance of a wrong-scope or retired-generation packet would refute this composition. | All 768 cases agree with the independent fixed-order or actor trace check within their declared orders. In 48 strata, the two roster scopes publish separately. Every wrong-scope, changed-view and retired-generation control refuses. | [Protocol](TWO-ORDER-ACTOR-PUBLICATION-01/protocol.json), [runner](TWO-ORDER-ACTOR-PUBLICATION-01/check.py) and [receipt](TWO-ORDER-ACTOR-PUBLICATION-01/evidence.json). The runner checks the separately written trace oracle and old typed digests, recomputes action identities, and checks both reopened catalogs and Git objects. | c2 remains open for actual enforced schedules, source-to-artifact and physical ownership correspondence, and approved security and publication authority across the complete candidates. |

## Prior evidence and alternatives

[RT-03](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md) supplies the common annotated resource source, typing, evaluator and bounded observations for two requests and cancellation. [The four-profile gate](PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md) supplies a common candidate envelope with exact source, input, provider, schedule, observation and action identity, along with a Git tree and local transactional selection. It checks the current generation, exact payload and expected predecessor. The experiment reuses those implementations and verifies that the input files and archive match their retained content pins. It adds one guarded intermediate scope and new mismatch tests at the gate.

Allowing all six orders yields the established schedule-indexed actor claim. Declaring two orders yields a different claim over the same source and provider. An alternative policy can deliberately reissue a narrowed claim by checking the exact approved projection and binding a new action. Sending the wider packet directly leaves the wider scope and action in effect. This distinction matters even when the two scopes have the same scalar observations. A production policy that accepts supersets without reissue would need its own exact projection, trust and applicability rules.

## Formal model and assumptions

A delivery label lists the order of request A (`a`), cancellation (`x`) and request B (`b`). The narrowed actor fixture admits `axb` and `xab`. Its guard receives a fully specified delivery sequence and tests membership before entry to the existing actor evaluator. The guard is an experimental adapter around the parsed evaluator. It relies on a declared roster and cannot enforce scheduling of live messages.

A complete observation contains balance, ordered events and payloads, retained lease roles, typed evaluation journal, and the explicit outcome and disposition returned for each request. Expected observations come from the trusted aggregate of the fixture trace oracle and the archived per-order typed digests. The local publisher uses a selection subject derived from the typed case and its exact schedule set so two different scopes can coexist. The earlier envelope's action identity includes the ordered label set. The Git tree binds the canonical bytes of the observations. The local SQLite generation is checked separately. It advances across cases, and retirement attempts use the former generation after the local policy becomes inactive.

```mermaid
flowchart LR
  T[Typed source and case input] --> D[Proposed delivery and declared roster]
  D -->|Allowed| M[Shared evaluator and exact view]
  D -->|Excluded| S[Refuse before evaluator entry]
  M --> V[Check independent trace and archived digest]
  V --> E[Bind schedule labels and ordered views to evidence tree]
  E --> P[Check exact expected scope and local generation]
  P -->|Exact| Q[Record scope selection]
  P -->|Mismatch or inactive generation| R[Keep earlier history]
```

The transport for a complete view is schedule-indexed even when both scalar balances match. Reissuing a narrower packet uses its own action and stored object. The full packet remains separately selected under the six-order subject.

### Aspect mapping on the common workload

| Candidate scope | Semantics and type | Ownership and effects | Local authority evidence and residual |
| --- | --- | --- | --- |
| C1 immutable description, `axb` | The same restricted parser and finite trace oracle check all 768 inputs. | The frame returns one ordered effect description and exact lease settlement per request. No concrete lease was acquired. | Earlier exact fixed-order packet checks apply. No new C1 publication path is asserted. |
| C2 imperative owner, `axb` | The shared parser and evaluator preserve the reference view in the fixed order. | One mutable owner maintains the modeled balance, cancellation and leases. The independent checker verifies each write and settlement. | Same scoped fixed-order gate, with aliasing and actual runtime ownership still open. |
| C4 handler, `axb` | The same admitted typed calls are routed through its explicit effect roster. | It checks and forwards executed effects, then returns the same exact ownership view. | Same scoped fixed-order gate, with foreign effects and isolation still open. |
| C3 actor, two declared orders | Both proposed allowed deliveries execute on all 768 cases. The adapter refuses each of the four remaining deliveries before evaluator entry. All use one parsed type system. | Each allowed order has independently checked effects and lease outcomes. All 768 pairs differ in complete trace. | New exact two-order Git/SQLite packet checks cover 48 cases. Actual scheduling, authentication and remote authority remain open. |
| C3 actor, all six orders | Full scope is still distinct. All six views rerun on the same 48 publication cases. | Each full-scope endpoint matches its reference and exact stored per-order digest. | Six-order evidence publishes into its own local subject. Each roster rejects direct use of the other's packet. |

## Experiments and method

**Fixture:** [Protocol](TWO-ORDER-ACTOR-PUBLICATION-01/protocol.json), [RT-03 source](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/workload.py), [archived typed corpus](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/evidence.json) and [prior exact gate](PROFILE-PUBLICATION-AUDIT-01/run.py). The semantic cohort is the full 768 cases. The publication cohort stratifies by starting balance, cancellation target, grants and cleanup depth pair. It chooses one of the 16 job pairs in each of 48 strata by the preregistered cyclic rule. Every job pair occurs three times in the selected cohort. The runner also replaces a role argument with a numeric operand in the same source shape and verifies type refusal before interpretation.

**Tool versions:** CPython 3.12.14, Git 2.56.1 and SQLite 3.53.1, using WAL in a disposable catalog on Linux. The runner keeps the exact checked input digests and retained selected roots. It compares SQL state before and after every failed transaction, independently recomputes action and schedule scope, verifies the selected trees and reopens the catalog. Two Python hash seeds run the identical finite cases.

**Expected output:** Exit code 0 and identical summary receipt, with 528 gate calls and 96 retained history rows. The table presents the categorical results and denominators, so an additional chart is unnecessary.

```sh
fixture=research/research-management/planning-and-synthesis/TWO-ORDER-ACTOR-PUBLICATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" --scratch "$out" > "$out/$seed.json"
  cmp "$fixture/evidence.json" "$out/$seed.json"
done
```

## Results and evidence classification

The independent trace and typed journal oracle agreed with 2,304 fixed-profile observations, 1,536 narrowed actor observations and 288 full-scope actor observations on the publication stratum. The dispatcher refused 3,072 excluded deliveries without entering the actor evaluator. Every narrowed case had two distinct complete observations. Of 768 cases, 648 shared one scalar balance across the two allowed orders and 384 shared the same explicit returned settlements. In 264 cases the scalar agreed while the settlements differed. The receipt retains an exact equal-balance witness and the digest of all narrowed views.

| Local catalog challenge | Scenarios per chosen case | Total across 48 cases |
| --- | ---: | ---: |
| Publish exact narrow and exact full packets to separate scope subjects | 2 | 96 committed rows |
| Omit an order, include an extra order, replace an order at equal roster size, or exchange full and narrow packets in either direction | 5 | 240 scope refusals |
| Swap the two schedule-labelled views, or change only one returned settlement while retaining the original trace and balance | 2 | 96 exact-observation refusals |
| Submit exact narrower evidence with the retired local generation | 1 | 48 authority refusals |
| Reissue narrow evidence by projecting the verified full packet into the trusted two-order request | 1 | 48 idempotent matches |

The two current exact packets have distinct action and tree IDs. The validated two-order reissue initially recreates the already-selected two-order tree and does not append a new row. After the generation retires the same tree cannot publish. The reopened catalog retains both rows, with their original scopes, trees and generations. Git object integrity checking succeeds for the disposable archive. The receipt retains the exact rows' scope/action/tree identities by case.

## Decision boundary and draft impact

The result shows that a separately modelled two-order scope can compose through the existing exact local gate on this closed workload. It supports keeping scope and ordered observation separate from scalar success. No candidate semantics, callback ABI, scheduler or authority protocol is adopted. The [Stage 6 synthesis registry](../registry/synthesis.json) stays open. The workflow diagram was checked against the runner. Hosted diagram rendering was not exercised.

## Limitations and unresolved questions

The type system and traces belong to one restricted interpreter and independent finite oracle. The same source is not compiled through four independent maintained front ends. The guard checks an offered order, so it does not prove fairness, starvation freedom or actual actor roster enforcement. The model has neither resource failures nor foreign aliasing. Local authority and its expected payload are trusted fixture inputs. These checks do not qualify authentication, authenticated retirement, remote evidence reuse, crash handling or concurrency. The next integrated test should bind one actually enforced scheduler profile to the same exact source and artifact, demonstrate compiled resource and effect correspondence, and apply the currently approved authority rules at that exact endpoint.
