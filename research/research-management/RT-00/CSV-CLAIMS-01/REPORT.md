# RT-00 paired replies and state in compressed CSV tables

**Seven of nine variants have output differences that a reply-only
comparison misses.** For example, T08 row 1 returns shortage and zero net
on both sides. Only the variant writes order 1 as held for one unit of
item 1. Comparing the two stocks as well would still miss that change.

The [protocol](protocol.md) was published at
`65251e58de0ff480bdb463e19fe5613c94b39c02` before decoding. All 16
public research paths ending in `.csv.gz` at
`6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9` were available.
[Inputs](pins.json) include four report identities and
their producer, driver and evidence blobs. This is an inventory of
archived observations. No producer or sealed task ran.

## Comparison

A pair is one variant and reference output at the same input ordinal.
Equal covers every output field. Visible means at least one reply field
changed. Hidden means only fields after the reply changed. The reply is
the tag for T07, tag and net for T08 and T10, and all four result words
for T20. Each optimization pair contributed only one saved stream.

| Task and variant | Equal | Visible | Hidden | Nonempty masks by width |
| --- | ---: | ---: | ---: | ---: |
| T07 sale_restock | 97,405 | 0 | 8,855 | 1 |
| T07 shortage_debits | 79,695 | 0 | 26,565 | 1 |
| T08 claim_failed_id | 162,240 | 0 | 3,968 | 4 |
| T08 double_ship | 166,016 | 0 | 192 | 2 |
| T10 check_each_line | 57,816 | 19,884 | 0 | 7 |
| T10 partial_debit | 61,434 | 0 | 16,266 | 3 |
| T10 per_line_rebates | 75,248 | 2,452 | 0 | 3 |
| T20 borrow_other_order | 987,164 | 0 | 2,531 | 7 |
| T20 return_already_shipped | 980,608 | 0 | 9,087 | 17 |
| Total | 2,667,626 | 22,336 | 67,464 | 45 |

~~~mermaid
flowchart LR
  A["2,757,426 pairs"] --> B["2,667,626 equal vectors"]
  A --> C["89,800 differing vectors"]
  C --> D["67,464 same reply"]
  C --> E["22,336 changed reply"]
  E --> F["9,460 reply alone changes"]
  E --> G["12,876 suffix also changes"]
~~~

The [ledger](raw/first.json) partitions all pairs into 65
groups including 20 empty masks. Summing row counts times output widths
gives 89,372,838 cell comparisons. Summing counts times changed column
counts gives 337,707 unequal cells. These are paired coordinates, with
repeated reference rows across variants. They are neither independent
samples nor a population estimate. The reply-sufficiency hypothesis fails
for each positive hidden count and survives only the two all-visible
T10 comparisons on these inputs.

## Review against earlier claims

The [field review](review.tsv) lists all 45 nonempty masks,
their first ordinals, exact changed field values and replies, and report
lines. The [formatter](review.py) only labels saved vectors.
For any mask, a different column set at a member ordinal, an earlier
witness, or a changed membership digest defeats that exact proposition.
The [prior ledger](../LANGUAGE-RESIDUAL-01/ledger.json) is pinned at
`fbacbf870357cfd8451e69e05202149b12a1667e`. The nine aggregate
difference counts coincide with the report totals. The older reports
compare to their own oracles. Here the comparator is the archived
reference. Equality of counts alone leaves exact oracle overlap undecided.

* **88.1, lines 1–43.** [T07 lines 24–28](../../../language-design/RT-01/RT-01-T07-NATIVE-STOCK-LEDGER.md#L24-L28)
  already show the two first state differences. Row 161 repeats the
  available/sold swap behind the ledger's sale finding. Row 1 changes
  available from zero to −1. Split the reply claim from conservation.
  Both masks exclude the tag and total across their entire memberships.
* **90.1, lines 1–47.** [T08 lines 26–30](../../../language-design/RT-01/RT-01-T08-ORDER-COMPOSITION.md#L26-L30)
  describe failed reservation and double shipping. Rows 1, 2, 13 and
  14 split the order-only changes into 992 each by slot and whether
  membership changes. Phase, item and quantity differ in each. Rows
  1,371 and 39,619 show the reverse distinction, 96 per product with
  only held and sold changed. The broad composition claim cannot
  substitute for either frame check.
* **94.1, lines 1–47.** [T10 lines 25–32](../../../language-design/RT-01/RT-01-T10-BASKET-COMPOSITION.md#L25-L32)
  distinguish three failures. The earlier 1,006-cent example does not
  identify a unique input. Row 18,712 returns that amount for a
  different basket rejected by the reference. Individual checking
  changes just tag and net in 7,008 pairs, and also affects A or B
  stock projections in 6,438 each. Partial debit changes only A's
  available and held fields across all three projections for widths
  7, 9 and 11. Rebates change net alone at those widths. A tag-only
  check would miss another 2,452 differences.
* **110.1, lines 1–48.** [T20 lines 23–31](../../../language-design/RT-01/RT-01-T20-SPLIT-FULFILLMENT.md#L23-L31)
  already separate conservation from exact state. Reachability of 24,742
  states is a separate proposition. Across the 989,680 two-slot rows
  borrowing changes warehouse held/sold and the other order's held/shipped
  fields in 2,530 cases across six masks. Cancellation changes available/sold
  and shipped/released for each of seven nonempty warehouse subsets in
  each slot, 9,084 cases. Among the 15 eight-slot prefix rows, borrowing
  differs once at 989,688 and cancellation three times at 989,684,
  989,694 and 989,695. At 989,694 order 8 loses ten shipped A units
  to released with identical reply. Combining widths would obscure these
  distinct subjects.


## Reproduction and limits

Run the [registered commands](protocol.md#run-and-refusal) at the published
revision in two clean worktrees, with local historical Git objects,
CPython 3.13.5, Git 2.56.1 and GNU gzip 1.13. Compare the resulting JSON
to [first](raw/first.json), [clean](raw/clean.json) and [audit](raw/audit.json).
At the results revision run `python3 -B review.py | cmp - review.tsv` here
to check the separately derived presentation.

[Receipts](raw/execution.jsonl) retain elapsed nanoseconds, statuses and
hashes. The first run took 34.902 s and clean replay 33.087 s. Both
matched historical uncompressed digests and produced identical bytes.
The [independent audit](audit.py) took 87.540 s. It decoded by historical
path with GNU gzip and integer CSV, reconstructed the masks, counts,
ordered membership hashes and first vectors and matched both runs.
The two selections share row order and schemas. Timing describes this
host only. All steps including cmp exited zero with empty stderr.
Before execution, comparing the whole tree with the original local
proposal and then the wider management directory exposed intervening
OS-09 changes. The published RT-00 tree, Stage 0 registry and patch ID
matched the proposal. No measurement was repeated.

All nine ledger mutations failed comparison, covering a missing task,
missing mask, changed columns, count, first ordinal, membership digest,
witness, prior group number and substituted reference hash. These are
integrity checks on the reconstructed ledger. They cannot authenticate
original execution, detect a shared historical row permutation or
establish the correctness of the reference.

**c3 and c4 remain open.** Keep full output comparisons for these
fixtures. Every changed mask is a separate field-level refinement of
the cited group. The counts do not enumerate distinct prose claims.
A separate check would have to derive each expected transition and
producer ordering independently before crediting correctness. Other
compressed formats, executable assertions and remaining mixed claims
in the [earlier review](../RT-00-EMBEDDED.md) retain their prior scope.
No language, evidence policy or ADR change follows.
