# Recommendation reversals for ordered resource observations

- **Registry study ID:** [`synthesis-recommendations`](../registry/synthesis.json)
- **Research item:** Synthesis, `SCOPED-RECOMMENDATION-REVERSALS-01`
- **Status:** Completed for six affected questions on one bounded workload
- **Outcome:** Conditional, with scope and cost discriminators
- **Decision status:** No decision requested
- **Baseline:** `b0ae39a1fa128ba60835521341728a0e5a5d2086`, PR #1090
- **Evidence type:** Exact archived experiment joins, independent arithmetic and one typed witness replay
- **Updated:** 2026-12-20
- **Normative boundary:** Exploratory only

## Problem and hypotheses

The [architecture recommendations](ARCHITECTURE-RECOMMENDATIONS.md) call for one explicit contract across source, execution and publication. Three subsequent results now distinguish conditions inside that recommendation. The [schedule enumeration](SCHEDULE-SPECIFICATION-SPACE.md) separates one complete result from a result indexed by a set of deliveries. The [two-order actor experiment](TWO-ORDER-ACTOR-PUBLICATION.md) tests both exact narrowed and full publication endpoints. The [matched fixed-order costs](FIXED-ORDER-PARSED-ROUTE-COSTS.md) observe three shared-interpreter routes before and after canonical packet encoding. This follow-up asks which change in requirements, scope or measured preferences would actually reverse a recommendation on their common input.

The hypothesis is that changing the required observation roster can alter route eligibility even when costs are held fixed. A cost preference could change among routes with matching scope when CPU weight, unavailable costs, or endpoint changes. The two questions require separate tests. This study pins the original LL question headings, evidence joins, tie rule and smallest retained semantic witness before recomputing the outcomes.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Observed result and independent check | Remaining work |
| --- | --- | --- | --- |
| c1 · Associate 29 LL questions with scoped recommendation, alternatives and limits. | Existing scope or prior decision authority changes without evidence. | The [original recommendations](ARCHITECTURE-RECOMMENDATIONS.md) retain their registered role. | This report adds six affected-question deltas. |
| c2 · Revisit each affected question after integrated comparison. Publish supported trade-offs, reversal conditions and unresolved ties with the smallest distinguishing test. | Wrong observation or scope gets a cost score, exact archive joins fail, or continuous thresholds disagree with independent checks. | All fixed cost samples share the exact workload envelope with the actor scope comparison. Independently rebuilt 96 actor scope/action keys, retained one exact equal-balance and unequal-settlement witness, and derived practical CPU/heap weight breakpoints. [Protocol](SCOPED-RECOMMENDATION-REVERSALS-01/protocol.json) · [Receipt](SCOPED-RECOMMENDATION-REVERSALS-01/evidence.json) | The complete c2 criterion stays open for affected decisions outside this fixture and unresolved production correspondence, common endpoint costs and adopted priorities. |

## Prior evidence and alternatives

The exact comparison starts from the [original parsed source-to-publication experiment](PARSED-PROFILE-PUBLICATION-COMPARISON.md), where C1, C2 and C4 each claim one fixed delivery and C3 claims all six. The intermediate actor experiment tests two allowed deliveries against the same existing local gate. An equal scalar projection across delivery choices can be useful for diagnostics. It cannot serve as an exact packet for a guarantee covering every ordered effect and settlement. Comparing complete schedules and comparing costs among fixed-order routes remain separate alternatives because both experiments depend on what the consumer requires.

The action identity in the local experiment binds the source, candidate, case, provider and exact labelled roster. A reissue of an approved selected projection yields an appropriately narrower action scope. An existing broad packet fails the direct equality check against the narrower request. This is evidence about the measured publication action and its receipt. The accepted canonical operation and implementation distinction remains governed by [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md). Existing Git and Toolchain authority boundaries remain governed by [ADR-014](../../../draft/adr/014-git-semantic-merge.md) and [ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md).

## Formal model and assumptions

A complete fixed result includes the balance, ordered events, typed journal and returned settlement for each lease. A schedule-indexed claim binds a complete observation to each allowed delivery label. Here a delivery is a permutation of A, cancellation and B. The tested roster scopes are the one fixed order `axb`, the two distinct labelled results for `axb` and `xab`, and the full six orders.

A route is compared for performance only when its recorded requirement and observed workload match the requested scope. Where cost records exist, the anchored ratio for an observed metric is the median of paired route-to-C2 ratios. Paired means measured in the same seed, boundary and route-order block. The score at CPU weight (w) uses (-wln r_{CPU} - (1-w)ln r_{heap}). Higher scores favor lower cost. A leader is any route within (ln(1.03)) of the best score. The heap observation is traced peak live Python bytes. The clocks and traced heap were measured in separate sweeps.

The previously declared illustrative missing-axis bound permits a pairwise score contribution of (pmln(1.25)) at full mass. For a route with observed score gap (g), its lowest missing weight allowing a practical tie is (max(0,(g-ln(1.03))/(g+ln(1.25)))) under the assumed favorable missing contribution. This formula reports sensitivity and assigns no value to any unmeasured production dimension. A separate CPU-only calculation uses the raw median paired difference and an additive constant to state the omitted route-minus-C2 CPU cost change that would produce parity. This is a distinct model from weighted ratio scoring.

```mermaid
flowchart LR
  D[Required roster and exact complete observation] --> E[Select compatible evidence scopes]
  E --> A[Check current local authority and exact action]
  A --> C{Matched cost observations available?}
  C -->|Yes| P[Compare measured terms and score sensitivity]
  C -->|No| U[Keep cost undecided]
  P --> X[State conditional result and test that could reverse it]
  U --> X
```

The cost test follows the admissibility and applicability checks. The comparison neither uses a score to relax a hard condition nor assigns actor routes timing measured on a fixed interpreter slice.

## Experiments and method

**Fixture:** The [protocol](SCOPED-RECOMMENDATION-REVERSALS-01/protocol.json) binds the source commit and an already staged actor receipt by immutable Git blob and SHA-256. The [runner](SCOPED-RECOMMENDATION-REVERSALS-01/check.py) reads archived inputs by those pins and checks the materialized interpreter and preparation inputs against their exact bytes. It compares all supporting input digests across the candidate ledgers and recomputes local action and selection identities for the 48 dual-scope publication cases. It independently recalculates scalar and settlement partitions on the 768 common inputs, then executes the first exact witness in both actor orders. The resulting typed trace digests must match the original archive.

**Tool versions:** CPython 3.12.14 and Git 2.56.1 for analysis, and the pinned prior raw measurements. Exact rational medians come from 12 process-clock and six peak heap sweeps per route, boundary and original replay. Continuous crossings are solved on the log-score lines. An independent weighted geometric-ratio calculation checks 1,001 weights per boundary/replay and the earlier five-weight results are reproduced. This is analysis and one restricted semantic replay. There are no new performance measurements.

**Expected output:** Exit code 0 and byte-identical receipt for both analysis hash seeds. Thresholds in the table are rounded. The [machine-readable analysis](SCOPED-RECOMMENDATION-REVERSALS-01/evidence.json) retains exact input ratios, interval endpoints and tie membership, fixed numerical display precision and the complete witness. The table suffices to display the four analytic threshold cases.

```sh
fixture=research/research-management/planning-and-synthesis/SCOPED-RECOMMENDATION-REVERSALS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" > "$out/$seed.json"
  cmp "$fixture/evidence.json" "$out/$seed.json"
done
```

## Results and evidence classification

### Requirement changes

| Required observation | Route that meets the exact requirement in the tested model | Cost and reversal |
| --- | --- | --- |
| One complete fixed result for `axb` | C1, C2 and C4 | Matched interpreter and packet costs are available. Requiring a second separately indexed delivery makes these exact fixed scopes insufficient. |
| Exact ordered result for each of `axb` and `xab` | C3 with the declared two-order guard and local gate | No matched cost measurement. Requiring all six deliveries makes the narrow packet inapplicable. A checked projection can produce a new exact narrow action when the narrower requirement is actually current. |
| Exact ordered results for all six deliveries | C3 with the full declared scope | No matched cost measurement. Exchanging the broad and narrow packets directly refuses on both endpoints. |

All 96 narrower and wider action IDs were independently reconstructed using the same canonical source identity used by the cost runs. The actor catalog has 48 refusals for each direction of direct scope exchange, each swapped-order trace control, each altered settlement control and each retired-generation control. Exact projected reissue recovers the selected narrow tree under its own scope on all 48. These are scoped local gate results. They cannot establish the wider requirements in LL-009 or LL-023.

The independent transition model agrees with the actor receipt on the complete scalar/settlement partition. There are 648 equal-balance pairs, including 264 with different exact settlements. All 768 pairs keep the same return/release dispositions in the two chosen orders. In the first equal-balance and different-settlement case, both balances are zero, neither job has a grant, both leases are released, and nothing is retained. A's settlement is `denied` under `axb` and `cancelled` under `xab`. Both actual typed evaluations match their archived digests. This small case distinguishes settlement reason and order without a changing balance, physical resource or provider.

### Cost reversals within the fixed scope

| Boundary | Original replay | C1 stays in the 3% tier through CPU weight | Additional C1-minus-C2 CPU cost for median parity | Additional C4-minus-C2 CPU cost for median parity |
| --- | ---: | ---: | ---: | ---: |
| Interpreter | 37 | 0.07764 | −9.46 μs/case | +2.23 μs/case |
| Interpreter | 91 | 0.08329 | −11.25 μs/case | −1.55 μs/case |
| Interpreter and packet | 37 | 0.22733 | −13.30 μs/case | −1.42 μs/case |
| Interpreter and packet | 91 | 0.20388 | −13.37 μs/case | +1.56 μs/case |

C1 is outside the leading tier in all four measured comparisons once CPU weight exceeds 0.22733, using the exact threshold in the receipt. C2 and C4 share the leading tier whenever C1 has fallen outside it, except for seed 37's interpreter measurement above CPU weight 0.79398. In that interval only C4 remains in the tier. The paired C4/C2 process CPU difference spans zero in every measurement cell. The additive CPU column shows the favorable omitted cost shift needed to reverse median parity, with a negative entry favoring the named route in the omitted work. It cannot estimate the omitted persistent publication or production runtime cost.

Under the illustrative missing-axis bound, at equal measured weights C1 could reenter the leading tier with 13.2–22.2% missing weight across cells. Under CPU-only measured weights, the corresponding lower limits are 30.1–38.4%. That sensitivity and the C2/C4 replay variation preserve the unresolved ranking.

### Affected LL questions and smallest distinguishing tests

| Pinned question | Scoped trade-off or reversal | Smallest next distinguishing test and remaining tie |
| --- | --- | --- |
| **LL-001 · canonical OpHash envelope** | A claim changing from one order to two needs a different exact action scope even at the same source, provider and scalar value. The independently checked change here concerns publication identity. | Hold the existing source operation and implementation identities fixed while changing only the required observable roster and require the production receipt to distinguish the claims. This does not select whether any final OpHash field must change. |
| **LL-009 · registry trust, provenance, licensing and retention** | Applicability changes when local authority retires, even with identical typed observations and selected bytes. Local history can persist alongside that refusal. | Replay one real authorized request and then its authentic retirement through the maintained authority path with identical artifact and checked claims. Retention, licensing and organizational trust still need separate evidence. |
| **LL-014 · LLMLang-facing POSIX API** | A scalar-only surface loses the distinction between A being denied and A being cancelled in the retained witness. Both modelled leases release. An API promising exact reasons needs them in its observable. | Use the witness with an independently observed real owned handle and the same adapter contract. Check returned reason, close action count and caller ownership. The shape of a portable POSIX API and behavior under failed close remain open. |
| **LL-018 · POSIX concurrency and environment semantics** | A guaranteed fixed delivery makes three routes eligible in the fixture. A required set of two or six orders changes the eligibility result to the matching schedule-indexed actor scope. | Exercise a maintained scheduler with one allowed delivery on each side of the cancellation cut and one excluded proposal. Confirm actual admission, cancellation acknowledgment and cleanup before broadening the abstract guard's scope. |
| **LL-020 · LLVM backend and semantic boundary** | No measured shared-interpreter speed difference justifies dropping the typed effect/settlement journal at a lowering boundary. The C2/C4 preference reverses across observed points and endpoint choice. | First check the two-order witness's exact reference and native observations as a correspondence gate. Then compare the tied routes on the unchanged 768-case fixed scope to the same end-to-end endpoint, with the same practical tolerance after checking the typed results. |
| **LL-023 · complete LLM patch planning and validation-gated commit** | A full actor packet is valid for its exact scope and insufficient for the different narrow publication request until it is explicitly reissued. The prior gate also preserves expected predecessor. | Keep the provider and source unchanged, apply one exact roster change, and try the old packet, a freshly validated projection, and a stale expected predecessor through the ordinary audited commit path. The local envelope and catalog supply no general Toolchain patch-planning conclusion. |

## Decision boundary and draft impact

The retained recommendation is to settle observation scope and applicable authority first, then compare costs at common endpoints with explicit priorities. Eligible fixtures change when the roster requirement changes. None of the derived breakpoints selects a complete LLMLang candidate, updates a draft decision or relaxes an accepted gate. The remaining recommendation work is recorded under the [synthesis registry](../registry/synthesis.json).

## Limitations and unresolved questions

The actor safety and ownership results use a proposed-order guard and logical resource representation. They do not demonstrate a production scheduler or physical lifetime. The cost records use the same experimental parser, evaluator and encoder on one host and do not include persistent publication. Their two replays and recorded ranges do not provide statistical confidence bounds. The assumed missing-score range is illustrative. Native endpoint confirmation, portable resource behavior, a currently approved issuer and appropriate weighting remain necessary before any production ranking. The workflow diagram was checked against the runner, with hosted rendering left unverified.
