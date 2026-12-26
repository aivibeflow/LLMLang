# RT-00 archived static provider behavior and recorded exports

**Stage 0, [corpus-claim-evidence](../../registry/stage-0.json), ARCHIVE-SEMANTICS-01.**
Seven bounded findings supported. Both global criteria remain open.
No decision requested. No change to ADR-039 or cache policy.

All three warm replacements changed the recorded result at argument 7
from 8 to 16 while preserving the request, response and emitted source.
The archived C members independently produce these values. An admission
key limited to those three fields would miss the change. This establishes
a counterexample to key sufficiency, without demonstrating an actual
cache hit or proving which binary executed historically.

## Evidence and scope

Before either command, the live Git ref for [PR 1102](https://github.com/aivibeflow/LLMLang/pull/1102)
matched the clean checkout at 274e707f3a41549b5ee1b613d0c576313626018c,
tree 79c9b9e1e9bca8e36d80f3fcc296a108d88a8331. See the [run record](raw/run.json)
for the observed ref, host, versions, exact commands, Unix start times
in nanoseconds, monotonic costs, exits and output hashes. The
[protocol](protocol.md) fixes eligibility, controls, checks and limitations.
Use [RT-11](../../../toolchain-and-collaboration/RT-11/STATIC-IMPORT-CONTRACT-01/REPORT.md)
at 6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9. The three compressed
receipts first, raw and clean are pinned individually in [check.py](check.py).
Group 81 of the [toolchain ledger](../TOOLCHAIN-RESIDUAL-01/ledger.json)
did not establish the members' behavior. Equality of reported file
digests alone would leave that question unresolved.

~~~mermaid
flowchart LR
  A[30 embedded archives] --> B[30 fresh links]
  A --> C[30 instruction decodes]
  B --> D[90 signed results agree]
  C --> D
  D --> E[Compare argument 7 with recorded second export]
  F[Historical build identities] --> G[Three warm key collisions]
  E --> G
~~~

Only the C client ran afresh. [run.py](run.py) linked each embedded archive
separately. The checker used GNU gzip and objdump to reconstruct the
increment from the sole member and predicted the vector independently.
Both paths share Git, Python JSON, archived inputs, local toolchain and
host ABI. Request and response equality use parsed values. Source
comparison uses the emitted text. Neither path authenticates historical
ELF bytes, producer execution or the recorded scalar probe.

## Findings by proposition

[Membership and results](ledger.json) bind each registered proposition,
source class, falsifier, decision and limit to one-based lines in
[native observations](raw/native.jsonl) and [verdicts](raw/verdicts.jsonl).
Each line's subject identifies the receipt, phase and arm. Within each
receipt the zero-based index into the original rows array is the native
line number minus one modulo ten. There were no failed predicates.

|ID|Observed comparison|Consequence within scope|
|---|---|---|
|A|18 prime, edit or repeat deliveries returned (−12, 1, 8) and 12 replacement or unoptimized deliveries returned (−4, 9, 16) at (−13, 0, 7). All 90 calls agreed with decoded addition.|Two distinct archive digests implement the expected increments at these inputs.|
|B|30/30 calls at 7 matched the recorded second export.|The members explain the observed values, conditional on historical binding.|
|C|30/30 archived scalar probes returned 41 with exit zero and empty stderr.|The scalar probe alone misses the provider edit.|
|D|15/15 warm and fresh vectors agreed within phase.|No paired discrepancy on the three arguments.|
|E|3/3 warm edit and replacement pairs retained the three key fields but changed the second result.|Resolve current provider content before trusting this projection.|
|F|3/3 warm pairs changed both archive digest and reported artifact digest.|The output identity change remains receipt evidence only.|
|G|9/9 warm retained steps matched preceding archive content.|Content equality does not establish inode continuity or avoided compilation.|

The 30 occurrences repeat two archive identities. They supply no
independent population estimate, failure rate or timing comparison.
The additional inputs check the provider directly and have no historical
LLMLang export comparison. No claim extends to overflow or foreign proof.

## Execution, controls and reproduction

One registered pass each, without amendment, retry or failure. The
producer took 18.324054388 s and checker 5.185775758 s, together
23.509830146 s of command wall time excluding setup and reporting.
Each stayed within 120 s and exited zero with empty
[producer stderr](raw/native.stderr) and [checker stderr](raw/verdicts.stderr).
The checker emitted its verdicts only after rejecting all eight mutations
in controls() against the independently reconstructed stream. These
removed the first observation, appended a duplicate, reversed order,
or altered the first archive hash, subject, native vector, recorded
value or response equality flag. Rejection is evidenced by control flow
and successful exit. The original checker emits no individual mutation
log. Development fixtures in [dev.py](dev.py) contribute no observations.

For fresh reproduction use the [registered commands](protocol.md#reproduction-and-stopping-rule)
at the published revision with both Git commits available and new output
paths. To verify output digests and regenerate the ledger alone from
the repository root at this report revision, run

~~~sh
D=research/research-management/RT-00/ARCHIVE-SEMANTICS-01
python3 -B "$D/ledger.py" | cmp - "$D/ledger.json"
~~~

**c3 remains open.** Seven distinct propositions refine a single group.
Three of the seven RT-11 containers supplied delivery streams. The
syntax and expression attempts, other studies, and all unreviewed
propositions in [the queues](queues.tsv) retain their scope. Next
separate the two attempts' failure stage and diagnostic claims from
delivery claims, checking both against their command and producer code.

**c4 remains open.** The ledger distinguishes direct behavior, archived
observations and comparisons. Independent reconstruction of the original
ELF and verification of actual binding would require the original artifact
bytes or separately scoped reproduction. No whole cell or criterion closes.
