# RT-20 — Exact selection evidence for a verified caller migration

**Study:** `verified-caller-migration`, criterion `c4`.
**Experiment:** `EXACT-SELECTION-EVIDENCE-01`.
**Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.
**Status:** New independent, bounded archival analysis; c4 remains open.
**Protocol:** [Pinned input roster and falsifiers](protocol.json)
registered at `9718d462503ed25cc46b1b1990fe8d8b8e8c5372` before the comparison. The
[runner](run.py) was published at `afc361ff455731cdcc41643f45e2ff30ffa301e9` before measurement.

## Question and method

Which observations distinguish the complete caller migration from a
normally verified candidate that keeps an old entry point or public
binding? The original [ordinary omission experiment](../RT-20-ORDINARY-CALLER-OMISSIONS.md)
produced six published packages, including two controls per cohort,
and separately read their actual Git exports. The earlier
[action-review experiment](../RT-20-CIP-ACTION-REVIEW-AND-PUBLICATION-BOUNDARY.md)
used a real Git gate but fixture action records. This follow-up
compares five projections against the archived ordinary evidence:
status; status with the verified call roster; that graph with the
API's entry/export selectors; that graph with the physical Git
entry/binding selectors; and a conjunction of both selector views,
exact action labels/order and the prepared snapshot/commit/tree.
The full control is the prepared fixture reference, not general
authority to publish.

In addition to the six untouched archived cases, the rerun creates
ten explicitly synthetic controls in memory. For each cohort these
replace only the API entry, only the Git binding, the reference's
commit while leaving the tree field unchanged, the order of the last
two action labels, or the last verified edge. None is an executed
operation. The same-tree replacement tests inconsistent receipt
fields and does not assert that the donor commit really has that
tree. The experiment asks about layers that can detect the observed
differences, not about a production validation route.

~~~mermaid
flowchart LR
    P["Declared exact action sequence and candidate"] --> J["Conjunction"]
    V["Verification status and exact call roster"] --> A["API entry and exports"]
    V --> G["Git entry and bindings"]
    A --> J
    G --> J
    J --> O["Scoped fixture qualification"]
~~~

The figure shows information compared by the checker. It does not
show a Toolchain mutation, admission decision or Git transaction.

## Results

| Projection | Accepted / 16 observations | What it missed |
| --- | ---: | --- |
| Ordinary verification status | 16 | Both real selection omissions in each cohort; all synthetic substitutions |
| Status and exact verified call roster | 14 | Both real omissions; preserved edges do not establish which entry and binding were chosen |
| Roster and API selectors | 8 | Includes two Git-only altered controls |
| Roster and Git selectors | 8 | Includes two API-only altered controls |
| Both views plus action order and prepared identities | 2 | None in the fixed roster; accepts the two unmodified complete controls |

The [independent checker](audit.py) does not import the runner. It
checks all 16 verdict vectors; independently joins each archived
public binding to its interface, function, required contract and
canonical body; and checks the selected entry against the separate
API observation. The old/new observed pairs for entry then public
binding were `(38,38)`, `(38,37)`, `(37,38)` for fixture 37
and `(92,92)`, `(92,91)`, `(91,92)` for fixture 91, in
complete / omitted binding / omitted entry order. These are constant
results independently reconstructed from archived exact source
records, not native execution. All six candidates report
`VERIFIED`; the four incomplete candidates do not implement the
complete authoring intent. The complete cases are the only controls
with both requested selectors and the full prepared identity.
[Verdicts](evidence.json) · [Independent summary](summary.json).

## Limits and next discriminating test

This research gate compares archival records against a fixed
reference; it does not establish observation authority, literal
execution of every action, safe arbitrary reordering, exact prepared
Git identity for a new request, a live compare-and-swap, or a
native publication guarantee. Running the full check against
synthetic input is not evidence of rejecting such inputs through a
real production endpoint. Leave criterion c4 open. The next useful
test is the ordinary supported Toolchain path once it consumes an
approved plan: vary a real entry and binding separately, with
legitimate positive controls, and verify no mutation for an
incomplete plan before apply and no Git ref movement for a mismatched
prepared identity before publication. Preserve native source/graph
and ref observations under one authorised operation. This comparison
does not adopt an architectural policy.

## Reproduce

Run with Python 3.12.16. The archived observations retain the
original toolchain build and tool versions; the audit does not
rebuild it. At the comparison, the remote protocol and run script
were read back and the exact observations were checked against their
pinned Git blob IDs. The cloud environment was read-only: each
cohort ran the checker in memory under hash seeds 37 and 91 and
then ran the distinct independent checker; no fresh clean-checkout
CLI run was performed here.

~~~sh
root=research/toolchain-and-collaboration/RT-20
study="$root/EXACT-SELECTION-EVIDENCE-01"
in="$root/ORDINARY-CALLER-OMISSIONS-01"
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" "$study/protocol.json" \
    "$in/evidence-37.json" "$in/evidence-91.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$out/evidence-$seed.json" "$study/evidence.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" \
  "$root/ORDINARY-CALLER-REVISION-COMMIT-01/bodies.json" \
  "$in/evidence-37.json" "$in/evidence-91.json" | cmp - "$study/summary.json"
~~~
