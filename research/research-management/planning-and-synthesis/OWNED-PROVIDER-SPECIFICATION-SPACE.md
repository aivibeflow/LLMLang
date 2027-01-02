# Owned-provider selection and complete observations in the specification space

- **Registry study ID** `synthesis-specification-space`, criterion c2
- **Research item** OWNED-PROVIDER-SPECIFICATION-01
- **Status** Complete for this finite extension. Criterion c2 remains partial.
- **Outcome** Supported within the scoped observation and binding model
- **Decision status** Exploratory, no architecture selected
- **Baseline** `d2f666da4f4bb7cb84c3a8be6277c52367cf7df6`
- **Evidence type** Finite configuration enumeration and historical executable evidence audit

## Problem and hypotheses

A specification that selects an owned-resource operation needs to describe
its provider and the outcomes visible to a caller. Different implementations
can share an admitted result shape while a failed release leaves distinct
ownership or visible events. A useful specification space must express when
a receipt stands for a particular route and when retained observations justify
comparing two different routes. The hypothesis is that exact provider scope,
ordered effects and retained ownership separate those uses on two existing
finite workloads. A substituted provider, dropped required field or match
across unrelated workloads would falsify the admitted classes.

## Prior art and alternatives

The [first integrated enumeration](INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md)
has a single owned-result workflow with eight abstract choices, including
provider binding and observation projection. The [schedule extension](SCHEDULE-SPECIFICATION-SPACE.md)
adds finite scheduler/observation classes. The [archive extension](ARCHIVE-REUSE-SPECIFICATION.md)
constrains reuse of selected library artifacts. This study pairs source-derived
transfer order and specific provider identity for a native caller, and compares
local ownership and handler representations on a second workload. It tests
strict receipt matching and a common-observation claim, with contract-only and
reduced observations as deliberate controls. A caller concerned only with
scalar results might choose a different demand and would need to justify what
it can omit.

## Formal model and assumptions

The [native owned-result study](../../compiler-and-translation/RT-13/RT-13-BOUND-OWNED-PROVIDERS-2026-11-25.md)
provides eight request subjects. They cross two source transfer orders, two
selected provider objects and two native caller routes. One provider reports
a retained obligation for some cleanup errors and the other consumes it. The
C and Rust callers use the same provider object for each matched comparison.
Their recorded complete trace includes descriptor observations.

The [ordered rollback study](OWNED-EFFECT-ROLLBACK-COMPATIBILITY.md) provides
two additional subjects. They are a compiled owned-state route and a resumed
local handler using the same ordered inputs and effect outcomes. Its three
control traces omit the release event in either route or discard a failed
release owner in the handler. A missing receipt makes a fourth control offer.
The two workloads have different contracts and input domains. Both illustrate
cleanup but have no common execution scope.

```mermaid
flowchart LR
    N["Owned-result provider study"] --> T["Native group: exact transfer order and provider object"]
    B["Ordered rollback study"] --> O["Rollback group: exact contract and ordered inputs"]
    T --> F["Require complete effects and ownership observations"]
    O --> F
    F --> R["Exact-route claim: same subject"]
    F --> C["Observation claim: two routes within one recorded group"]
    U["Different workload or incomplete receipt"] --> X["Claim excluded"]
```

The diagram shows how each workload supplies its own comparison groups. The
other workload can illustrate a similar distinction without supplying evidence
for the same claim. An explicit pin and an already resolved exact snapshot
have the same selection consequence inside this model. Their authoring,
resolution, durability and authority remain distinct concerns. Equivalence
classes contain only the subjects whose complete observations agree under
the recorded scope. No inferred cross-workload or arbitrary runtime
substitution enters the classes.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Observed result and independent check | Remaining work |
| --- | --- | --- | --- |
| c2 · Extend enumeration to remaining language vectors with constraints, classes and reasons for exclusions | Matching provider, transfer or observation scope differs among admitted pairs, a fault meets the full claim, or a decision family is unaccounted for | The complete cell table and independent admitted-pair construction agree. Raw rollback rows distinguish omitted effects from discarded owners. Pinned COR-13 receipts distinguish provider and transfer scopes. The exact matrix census accounts for every decision row. [Evidence](OWNED-PROVIDER-SPECIFICATION-01/evidence.json) · [Census](OWNED-PROVIDER-SPECIFICATION-01/families.json) | The covered decisions remain bounded to these profiles. Extend to the stated residual families and validate the ordinary same-caller integration. |

## Experiments and method

The [protocol](OWNED-PROVIDER-SPECIFICATION-01/protocol.json) and
[family roster](OWNED-PROVIDER-SPECIFICATION-01/families.json) are
published at `1a8ac740`. The [revision audit](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported
pre-replay revisions
`831f7c3ca107e0eac3634eee74cb6bf8ffdac8e3` and
`59911e702bf27a2da1b4d3886d4438376665d4de`.
The protocol binds all seven historical inputs by baseline path and Git
object ID. The experiment enumerates 10 requested subjects, 14 offers,
three selection rules, two claim forms and four observation projections.
The classifier records every violated constraint for each cell. A separate
construction uses identities and membership in five preregistered
two-member groups to derive the set of admissible cells. A checker compares
exact cell identities, then reads the full rollback rows to compare effects,
owner and the retained scalar fields. The historical native counts come
from pinned aggregate records. The checker corroborates route and trace
identity, provider binding and the native denominator from the original
fixture's factors. This replay did not rebuild or execute either workload.

## Results and evidence classification

| Claim | Evidence class | Result for all 3,360 model cells |
| --- | --- | ---: |
| O-01 · Same requested subject and exact complete route receipt | Model result | 20 supported cells |
| O-02 · Same complete recorded observations in one comparison group | Model result | 40 supported cells |
| O-03 · At least one required condition absent | Model result | 3,300 excluded cells |

There are 10 exact subject pairs and (5 	imes 2^2 = 20) ordered pairs
within the five groups, including self-comparisons. Each pair has two
applicable exact selection rules and one full projection. The two claims
are distinct axes in the product. The 60 supported cells count model
configurations. They do not count implementations, native builds or
production receipts. A table communicates the small categorical counts
without a chart or timing axis.

| Historical comparison | Checked observation | Result |
| --- | --- | ---: |
| O-04 · Native provider rebind | Paired complete trace and descriptor rows in each transfer order, retained aggregate | 5,720 of 20,992 changed per order |
| O-05 · Release event omitted on either rollback route | Recomputed full tuple and projections | 392 of 784 fail full agreement in each route. All agree after dropping effects. |
| O-06 · Failed release owner discarded | Recomputed full tuple and projections | 196 of 784 fail full agreement. All agree after dropping ownership. |
| O-07 · Both positive rollback routes | Recomputed full tuple | 784 of 784 agree in each route |

### Negative results, rejected options and UNKNOWN

Even the full release-event sequence can survive the loss of a retained
owner. A scalar projection of primary error, cleanup bitset, optional
value and final byte hides all three control differences in these inputs.
Changing the native provider while keeping the caller and declared
contract fixed changes both the language trace and descriptor observations.
At a purely modelled boundary, none of the cross-workload, changed
transfer, wrong provider or missing receipt offers supports either claim.
Failure counts in the machine receipt overlap because a single cell may
violate several constraints.

## Limitations and threats to validity

The census matches all 59 normalized decision rows exactly once. Six have
a narrow slice in the new enumeration. Fourteen are associated with an
earlier bounded slice. Thirty-nine fall outside these enumerations. A
census label describes the relationship to the covered fixtures. It does
not validate the remaining alternatives within any row. The roster gives
an exclusion reason and a discriminator for every group, including syntax
and lexical tools, numerical and literal behavior, types and ABI evolution,
authority and persistent workflows, or concurrency and cleanup.

Exact same-host executable evidence was inherited at pinned scopes. The
native records preserve aggregates, so this extension cannot reconstruct
all 20,992 native pairs from raw output. No source-level proof,
maintained end-to-end design, remote service, general alias analysis,
heterogeneous runtime authority, or asynchronous cleanup was exercised.

## Decision boundary and recommendation

Preserve exact provider selection and retain the observation fields a
particular consumer demands when comparing these candidates. The data
identify one sufficient grouping for the two observed fixtures. They leave
language-wide binding, evaluation semantics, authority and architecture
unselected. A next discriminating test uses one ordinary typed caller
with the same selected provider on both direct and snapshot-resolved
routes. Force an ordinary retained release failure, compare the checked
provider/action subject and complete ordered effects and owner receipt,
then place outputs under an actual caller's continuation. Observable
equivalence across a proposed broader class would require its own
matched evidence.

## Draft impact and traceability

This experiment refines the research links among type/effect behavior,
implementation identity and trace closure in the
[option matrix](../RESEARCH-OPTION-MATRIX-01.md) and
[dependency map](../RESEARCH-DEPENDENCY-MAP.md), especially DEP-004,
DEP-007, DEP-016 and the profile requirement in DEP-039. It leaves the
scope and status of
[ADR-052](../../../draft/adr/052-ownership-and-memory-model.md),
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [PLAN §6.5](../../../PLAN.md) intact.

## Reproduction and quality-gate review

**Fixture** [Exact source pins](OWNED-PROVIDER-SPECIFICATION-01/protocol.json),
[summary receipt](OWNED-PROVIDER-SPECIFICATION-01/evidence.json) and
[compressed cell table](OWNED-PROVIDER-SPECIFICATION-01/cells.tsv.gz).
**Tool versions** CPython 3.12.14, Git 2.56.1, Linux x86-64.
**Expected output** Both seeded runs reproduce the committed receipt and
the uncompressed cell table byte for byte.

```sh
study=research/research-management/planning-and-synthesis/OWNED-PROVIDER-SPECIFICATION-01
out=$(mktemp -d)
gzip -dc "$study/cells.tsv.gz" > "$out/archived.tsv"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --cells "$out/$seed.tsv" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
  cmp "$out/archived.tsv" "$out/$seed.tsv" || exit 1
done
```

Q1–Q3 are checked for this bounded scope by the pinned protocol, pair
derivation and two deterministic replays. Q4 has a separate logical
construction over shared inputs and a raw-versus-aggregate comparison.
Q5 records the residual scope and decision limits. Hosted rendering and
independent human review remain pending.
