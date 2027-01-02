# RT-00 CSV-CLAIMS-01 · Which response projections hide state changes?

Stage 0, corpus-claim-evidence/c3. Freeze before decoding any table.
The [nine-ledger reconciliation](../RT-00-COMPILER-RESIDUAL.md) assigned
2,769 primary groups and all support paths. The [mixed-record supplement](../RT-00-EMBEDDED.md)
left the distinct propositions in compressed results unresolved. An earlier
group can state a mismatch count or one example without saying which
incorrect states are indistinguishable by the whole reply.

## Population and decision

Take **every** case-sensitive `.csv.gz` path under research at
6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9, tree
426c4486c9ee80b6ae3a73b73bf8c6ab5eb51958. The [pins](pins.json) bind
16 public tables, four producers, drivers, receipts and report subjects.
Reconcile against the historical inventory and language ledger at
fbacbf870357cfd8451e69e05202149b12a1667e. No warning or outcome selection.
Exclude sealed tasks. Only use Git blobs named here and the two prior
ledgers. Do not execute producers. Preflight covered filenames and object
availability, prior findings and producer schemas only.

For every archived nonreference output compare each line with the reference
at the **same** one-based input ordinal. The null for each variant is that
every differing output changes the reply. One unequal suffix with equal
reply refutes it. Report equal, visible and hidden counts separately,
including zeros. A zero hidden count applies only to that archived domain.
A reference difference does not by itself establish which output is right.

~~~mermaid
flowchart LR
  A["Historical input ordinal"] --> B["Reference output"]
  A --> C["Variant output"]
  B --> D["Exact changed output columns"]
  C --> D
  D --> E["Equal"]
  D --> F["Changed reply"]
  D --> G["Same reply with changed state"]
  H["Numeric replay from pinned Git paths"] --> I["Compare memberships and witnesses"]
  D --> I
~~~

## Claim coordinates

Each row and output column gives a recoverable equality or inequality
claim keyed by task, variant, input ordinal and column. The compact
ledger partitions by input width and exact set of differing output
columns. No deduplication by value. Within a bucket each included column
differs and every other column agrees. Retain the count, first ordinal,
SHA-256 of all member ordinals in order as unsigned big-endian eight-byte
words, and the first input, reference and variant vectors. Recompute the
predicate on the pinned tables to expand any bucket. The empty column list
means equality. Shapes in pins.json give input width, output width and
reply width. Output columns start at one, excluding inline inputs.

| Prior language row | Ordered input | Reply | Ordered suffix |
| --- | --- | --- | --- |
| 88 T07 | Inline total, available, held, sold, operation, quantity | tag | available, held, sold, total |
| 90 T08 | two totals, stocks, orders, five command words | tag, net | two stocks then two orders of phase, item, quantity, member, net |
| 94 T10 | two totals, member, one to four ordered item/quantity pairs | tag, net | two stocks then cancel flag and two stocks then ship flag and two stocks |
| 110 T20 | three totals, stocks, orders, four command words | tag and three result words | three stocks then two or eight orders of existence and four triples for original, held, shipped, released |

Stocks use available, held, sold. T20 prefix traces and two-slot grid
must stay separate. For each distinct nonempty mask review the affected
fields and first witness against the report and prior ledger spans.
Record exact prior text locations, subject, outcome and falsifier.
Mark repeated only if all three match, split changed propositions and
preserve undecided overlaps. Report compact per-column claims separately
from any conclusions about conservation, retry, provenance or correctness.
Do not infer unique new prose claim counts from mask counts.

## Run and refusal

From repository root in two clean worktrees of the published commit,
one run each with Git 2.56.1, CPython 3.13.5 and GNU gzip 1.13.
Use different empty external output paths and retain elapsed times,
tool versions, stdout hashes, exits and stderr. Substitute absolute paths.

~~~sh
d=research/research-management/RT-00/CSV-CLAIMS-01
timeout 300 /usr/bin/python3 -B "$d/run.py" > "$FIRST"
timeout 300 /usr/bin/python3 -B "$d/run.py" > "$CLEAN"
cmp "$FIRST" "$CLEAN"
timeout 300 /usr/bin/python3 -B "$d/audit.py" "$FIRST" "$CLEAN" > "$AUDIT"
~~~

Stop on first error, retain partial evidence, no retries. Require identical
outputs, exact historical digest matches, strict alignment and exhaustive
numeric reconstruction with a second decoder. The runner compares bytes
from Python gzip against advertised raw hashes. The audit reads by Git path,
uses GNU gzip and CSV integers and rebuilds all buckets from subtraction.
Reject omitted task or mask, altered columns, count, first ordinal, membership
digest, witness, prior number and substituted reference hash. These nine
controls test ledger integrity only. Both readers share the historical row
order assumption and pinned field semantics. No independent execution
provenance or reference correctness follows. A successful pass inventories
these paired comparisons only. Other formats, independent assertions in
the same files and full source verification remain outside. Keep c3 and
c4 open regardless of the result. No decision or implementation changes.
