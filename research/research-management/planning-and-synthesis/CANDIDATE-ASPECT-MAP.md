# Which candidate requirements have evidence on the same workload?

**synthesis-aspect-coverage / c2 · CANDIDATE-ASPECT-MAP-01 · retrospective source and archive audit**

The inventory covers every integrated row of the [option matrix §4](../RESEARCH-OPTION-MATRIX-01.md#4-integrated-candidate-vectors)
at `5a2c4f882d21ec1762543102c81a3f91a9ff2870`. All four routes agree on one
ordered observation per input. None supplies all the guarantees of its
bundle. **Withhold integrated claims in all 30 profile × aspect cells.**
The [requirements table](CANDIDATE-ASPECT-MAP-01/requirements.tsv) gives each
requirement, observed subset, specific gap and next discriminating test.
The [full matrix and case ledger](CANDIDATE-ASPECT-MAP-01/observations.json)
expands these to each profile, including the three C3 scopes, with exact
experiment, route, orders, source hashes and per-cell verdict.

## Completion test and alternatives

> For each candidate map the semantics, type, ownership, effect and security requirements to the same workload and assumptions. Identify gaps and withhold claims where evidence applies to a different profile.

The [protocol](CANDIDATE-ASPECT-MAP-01/protocol.json) tests whether every
requirement has a traceable bounded result or explicit gap. A lost row,
wrong subject or surviving mutation would leave c2 open. The earlier
[scope ledger](SAME-WORKLOAD-ASPECT-COMPOSITION.md#synthesis-aspect-coveragec2)
identified the routes. This audit checks their exact input and packet
intersection and accounts for the unimplemented parts of each bundle.
The four candidates are the named architecture hypotheses. Combinations
of binding, build and publication choices within the earlier bounded
workflow are separate specification-space cells. No unnamed combination
inherits a result here.

A scalar-only comparison would erase differences in cancellation and
ownership. Combining the strongest separate results would also hide
differences in delivery and authority. The following join keeps both
constraints visible.

```mermaid
flowchart LR
    W[Same source, case and logical provider] --> V[Typed journal, events and lease outcomes]
    V --> S{Exact profile and order set?}
    S -->|No| X[Withhold transfer]
    S -->|Yes| G{Matching local selector and generation?}
    G -->|No| X
    G -->|Yes| L[Local evidence only]
    L --> M[Check remaining bundle requirements]
    M --> H[Withhold integrated claims for missing evidence]
```

## Common assumptions and exact experiments

The [source](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/workload.py)
uses two requests a and b and cancellation x targeting either. Take both
balances 0 and 2, both targets, all four grant subsets, cleanup depths
(0,0), (1,2), (2,1) and 16 job pairs (delta ±2 and retain bit independently).
These 768 cases exhaust this fixture. Cancellation precedes permission and
nonnegative-balance checks within each request. Each successful evaluation
returns both dispositions even on denied requests. The [parser](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/parser.py)
checks argument and result types at 11 sites. Substituting Int hops for
Role job in update was refused in the archive. The [interpreter](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/run.py)
uses bounded recursion, one logical provider, and no physical release.
A typed journal here records calls, branches and cleanup depths under
that shared checker. It cannot establish soundness.

| Key and retained input | Exact comparison and limits |
|---|---|
| P · [parsed publication](PARSED-PUBLICATION-01/evidence.json) | Four original routes × 768. [Timeline](PROFILE-PUBLICATION-AUDIT-01/run.py) uses profile/case, generation 1 then a changed provider and expected predecessor at generation 2. Only the first provider is common to the other studies. |
| A · [same workload](SAME-WORKLOAD-ASPECT-COMPOSITION-01/raw.json.gz) · baseline `489f4f227125481d5ae194185a82c8ef04a6b109` | [Runner](SAME-WORKLOAD-ASPECT-COMPOSITION-01/check.py) records 768 subjects, baseline profile digests, six single omissions at axb and 48 catalog subjects. Case/profile selector, generation 1 then retirement. |
| B · [guarded actor](TWO-ORDER-ACTOR-PUBLICATION-01/evidence.json) · `e279317eaba866ceb51f742d388fceec832a7ef7` | [Guard and catalog](TWO-ORDER-ACTOR-PUBLICATION-01/check.py) admit axb and xab. Selector hashes case and roster, active generation 2i+1 for zero-based stratum i. Earlier guard refusals are archived aggregates. |
| C · [singleton](END-TO-END-FIXED-ORDER-PUBLICATION-01/raw-37.json) and [second seed](END-TO-END-FIXED-ORDER-PUBLICATION-01/raw-91.json) · `ad8b3581c1f4bf499921d878af320ab6bb0d26ca` | [Preparation and controls](END-TO-END-FIXED-ORDER-PUBLICATION-01/run.py) compare the fixed view across 768 cases. Separate single/case and full/case selectors at generation 1 in the scope controls. No timing extrapolation. |

A, B and C select the same 48 cases by sorting balance, target, grant
string and depths, taking job pair i modulo 16 in sorted order. The other
720 have no such crossed catalog test here. All bind the digest of P's
source manifest, case, profile, provider (“reference provider and scope 1”)
and roster in the action. The packet also includes the complete schedule
views. Equal packet bytes across experiments do not transfer local
selection history. Each uses its own experimental Git/SQLite catalog.

## Aspect matrix and exclusions

Each row uses the preceding assumptions. Entries describe bounded support
and the missing requirement. The shared type control applies to all rows.
A's omission controls on the actor route concern axb alone.

| Profile and experiment | Semantics | Types | Ownership | Effects | Security |
|---|---|---|---|---|---|
| C1 pure, axb · A/P | Immutable frame, explicit failures. General purity open | Checked calls, no capability typing | Completed and retained sets, no linear client | Descriptions only, delivery missing | Grants and C1 selection, no trusted enforcement |
| C2 linear_owner, axb · A/P | Sequential store, no concurrent memory result | Shared types, no borrow analysis | Outstanding roles removed, no alias or failed-release check | Ordered writes, no foreign failures | C2 selection, unsafe boundary and authorization open |
| C3 actor, all six permutations · A/P | Six distinct full traces per case, no fairness | Local types, no mailbox protocol | Single logical owner, no process transfer | Each order logged, no retry semantics | Full receipt, no sender authentication |
| C3 actor, axb and xab · B | Two distinct traces, supplied guard only | Same calls, no protocol transition check | Settlements per order, no sender reuse check | Cancellation differs, delivery enforcement open | Narrow receipt, no isolated policy enforcement |
| C3 actor, axb · C | One fixed view, no schedule generalization | Shared checker, no protocol evolution | Ordered dispositions, no transfer check | One trace, redelivery unknown | Singleton selection, no broader authorization |
| C4 handler, axb · A/P | Synchronous dispatch, nesting unknown | Runtime guard, no static effect rows | Pending roles on refusal, recovery unknown | Prefix preserved, automatic rollback unsupported | Clause presence and C4 selection, no external authority |

The [bundle definitions](../RESEARCH-OPTION-MATRIX-01.md#3-normalized-decisions)
add dependencies to each row. These alternatives remain hypotheses.

| Candidate | Aspect obligations | Unjoined representation, verification and execution |
|---|---|---|
| C1 | S-A strict pure core, T-A effects and capabilities, Q-A trusted mediation of untrusted proposals | R-A or R-C, V-A, B-A then B-C |
| C2 | S-B imperative state, T-B ownership and borrowing, Q-A or Q-B sandbox with signed evidence and human authorization | R-A, V-A/V-C, B-A or B-B then native |
| C3, each roster | S-C isolated processes, T-C protocol types, Q-B or Q-C process isolation with declarative policy | R-A/R-C, V-A plus trace/model checking, B-B/B-C |
| C4 | S-D handled functional operations, T-A with handlers, Q-A trusted mediation | R-A/R-C, V-A or V-C, B-A with explicit runtime handlers |

Fixture hashes settle neither R-A stable entity identity nor R-C scoped
occurrences. Finite checks illustrate V-C testing only, without general
unknown handling or V-A verified projections. The experimental interpreter
illustrates B-A behavior. No maintained interpreter correspondence, B-B
bytecode or B-C native mapping follows. The [rollback fixture](OWNED-EFFECT-ROLLBACK-COMPATIBILITY.md)
covers C2/C4 byte and release failures on other inputs. The [typed caller](TYPED-CALLER-PUBLICATION-COMPATIBILITY.md)
uses a different graph and provider contract. Neither fills any cell here.

## Independent reconstruction and findings

[Collection](CANDIDATE-ASPECT-MAP-01/collect.py) joins historical rows.
The [oracle](CANDIDATE-ASPECT-MAP-01/audit.py) imports none of those
implementations. It extracts §4 separately, constructs the product,
derives cancellation from positions and the branch path from grants and
balance, reconstructs every journal, lease outcome and trace, then builds
Git blob and tree IDs from expected packet bytes. It checks the prior
two-generation history digest, current selections, narrow and singleton
roots, omission prefixes and crossed decisions. Shared dependencies are
the source convention, JSON serialization, Git object format and archived
data. The prose requirements are manual source interpretation. Their
coverage and attachment are machine checked, their meaning remains
reviewable against §3–4.

* All 4,608 order traces matched. In 480 cases all six balances agree,
  in 288 there are two balances. Every case has six distinct full views.
  Even the first case (zero, target a, no grants, depths zero, both jobs
  −2 and release) distinguishes denial at axb from cancellation at xab.
* A gives 3,924 reached refusals and 684 unused omissions out of 4,608.
  In 576 refusals a logical write precedes the missing operation. Physical
  rollback remains unmeasured. The other three routes ignore this option.
* A retains 192 selections. Of 768 ordered packet comparisons, 192 repeat
  and 576 refuse across profiles. All 192 retired retries refuse. B and C
  match their own packet roots across all 48 cases. B's aggregate
  3,072 excluded deliveries equal four per case. Individual guard attempts
  cannot be reconstructed from that count.
* Seven rejected mutations cover omission, duplicate, stale bundle,
  wrong route, equal-size roster substitution, verdict promotion and
  wrong subject. No unresolved discrepancy. This is a census with no
  sampling interval, paid calls, participant data or live security testing.

## Decision boundary and next test

Keep the wider [aspect research](../../../PLAN.md#65-synthesis-status)
in progress. Accepted [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md)
and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md)
govern ownership and target capabilities. Synthetic grants establish
neither. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
require native verification and independently checked evidence for applicable
claims. No proof, product decision, ranking or draft change follows.
For the next comparison bind this same typed source to an ordinary
provider, preserve cancellation order, check external write and lease
discharge against the journal, and require matching authorized receipts.
A missing event or changed roster must prevent reuse. See the TSV for
the branch-specific controls. Reopen the mapping on a new candidate,
changed inputs or evidence that contradicts a cell.

## Reproduction and quality review

Protocol `857521cddc0bc57cfd9a0eee06f2e14f13156141` was verified on
`work-1098-synthesis-aspects-dec25` before extraction. Clean checkout
`78b6a887f450fbe5ffe3ba5603eb482b030f692a`, CPython 3.12.14, Git 2.56.1.
Both seeds matched byte for byte. No original trial was rerun or
retroactively registered. The [historical chronology](SAME-WORKLOAD-ASPECT-COMPOSITION.md#replay-and-registration-checks)
still limits claims about prior registration. Hosted diagram rendering
and independent human review are unverified.

```sh
set -e
a=research/research-management/planning-and-synthesis/CANDIDATE-ASPECT-MAP-01
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$a/collect.py" | cmp - "$a/observations.json"
  PYTHONHASHSEED=$seed python3 -B "$a/audit.py"
done
```

Output per seed

```text
4 bundles 6 profiles 30 withheld cells
6144 earlier history rows {'6/1': 480, '6/2': 288}
34 pins 768 cases 4608 traces 48 catalog subjects
{'already-selected': 192, 'authority': 192, 'identical': 684, 'profile': 576, 'refused': 3924} 576 refusals after write
7 controls rejected
```

```research-verdict
{
  "study": "synthesis-aspect-coverage",
  "criterion": "c2",
  "protocol": {"commit": "857521cddc0bc57cfd9a0eee06f2e14f13156141", "path": "research/research-management/planning-and-synthesis/CANDIDATE-ASPECT-MAP-01/protocol.json"},
  "observations": ["research/research-management/planning-and-synthesis/CANDIDATE-ASPECT-MAP-01/observations.json", "research/research-management/planning-and-synthesis/CANDIDATE-ASPECT-MAP-01/requirements.tsv"],
  "independent_check": "research/research-management/planning-and-synthesis/CANDIDATE-ASPECT-MAP-01/audit.py",
  "outcome": "All four named bundles and six scoped profiles mapped across five aspects with explicit exclusions and follow-ups.",
  "limitations": "Retrospective finite source and archive audit only. All integrated production claims withheld."
}
```
