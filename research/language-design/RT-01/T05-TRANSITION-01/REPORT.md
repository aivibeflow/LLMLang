# RT-01 T05 migration distinguishes shared pricing from a local copy

**Study** [sealed-assignment-calibration c3](../../../research-management/registry/stage-7.json),
T05-TRANSITION-01. Completed for this public starter on 2026-12-26
(executor UTC). The observations support the registered prediction.
Keep c2 and c3 open. No language or admission rule changes.

## What the exercise establishes

A published T03 checkout can move to the [T05](../../../../agent-test-tasks/examples/T05-shared-pricing-package.md)
shared pricing package through workspace edits. In the successful reference
arm the exported quote was the only remaining checkout function. Its single
call used the pricing export and the required contract. A separate control
declared the same dependency but called a local implementation. **Both
returned identical bytes for every public input.** The independent reader
identified the local copy from the call edge and package function tables.
A numeric oracle and a dependency declaration alone would miss this defect.

```mermaid
flowchart LR
  A[T03 checkout version 1] --> B[Wrong argument]
  B --> R[Publication refused]
  A --> C[Shadow checkout version 2]
  A --> D[Shared checkout version 2]
  C --> L[Local target 6a59d0491d20]
  D --> P[Pricing target 8af83e52bca7]
  L --> E[Matching quote words on 80040 inputs]
  P --> E
```

The diagram follows the observed edits in three isolated stores. The two
version 2 publications are distinct snapshots. Hash prefixes identify the
implementations in the [summary](evidence/summary.json). Both calls require
contract `fb8e290a7a766bc94a98c43b51f98d7a8cdb6d3a161730a02801e73e707595b7`.

## Denominators and controls

The table counts explicit verify_workspace responses. Elapsed seconds sum
the recorded MCP tool and resource durations. The list below gives SHA-256
of each copied C shared image before loading, checked again after use.

| Arm | MCP records | VERIFIED | REJECTED | MCP elapsed seconds | Native words |
|---|---:|---:|---:|---:|---:|
| wrong | 15 | 2 | 1 | 18.728 | 0 |
| shadow | 25 | 5 | 0 | 22.314 | 160042 |
| shared | 24 | 5 | 0 | 19.836 | 160042 |

- shadow checkout `449ef3406035b0c821f4bf53eb1e6d1e0f9e2d35caa7de28d14a00d0d073c097`
- shadow pricing `56886ec01b6a9f8f2c9ee81c1f885bab4d952e897129c910b02a45f356196a29`
- shared checkout `91e09cb6a2d4c426282062e35ef0966bbd08f692a1c780c24757264378b53210`
- shared pricing `1a08cb23714b441723c9469fac5e7fef0b305f81b70dd394d1fac96222801ef4`

The single serial collection took 63.602 seconds including setup and
shutdown. Five daemon sessions produced 64 request records. All three
initial checkout and provider pairs verified. All three stale helper
removals returned Conflict. Each corrected change used the same expected
revision as its refused attempt. The wrong arm passed unit price instead
of gross, received REJECTED and failed commit with VerificationFailed.
It produced no native stream. No verify_workspace response was UNKNOWN.

The two published variants removed the original functions and contracts.
Each fresh store refused checkout without pricing, then imported both
pinned packages, verified the resolved call and built both C exports.
The independent [reader](assess.py) checked 80,002 pricing results and
80,040 checkout results per published arm, covering both Boolean values.
All **320,084 of 320,084** signed 64-bit values matched the registered
arithmetic oracle. The two pricing streams were identical, as were the
two checkout streams. The separate pricing tests directly exercised the
provider even in the shadow arm. They do not imply that its checkout used
that provider.

The two pricing builds used the same snapshot
`94620651ff25a6f0fb8ff49932579f7d8e8846d474ec51ee0d9f0dd23ae65e5f`
and yielded different image digests. The protocol checks each load and
observable behavior. It makes no bit-reproducible build claim. The transient
images were discarded as planned. Offline readers can verify the archived
receipts and streams but cannot independently attest the loaded images.
The table and direct byte comparisons use [counts.py](counts.py), added
after collection. No timing comparison or statistical generalization is
warranted from this single deterministic task.

## Provenance and reproduction

The coordinator confirmed publication on PR #1102 before collection.
The remote-tracking branch in the integration checkout contained the
protocol revision. The isolated checkout fetched that exact object and
matched clean commit `4226e85ad1f7b96635de3615986389b533b169b4`, tree
`bafcac0de5e35e0022b4528f85508d5c8141d8f4`. All ten [input pins](inputs.sha256),
four tool file pins and the retained server digest passed before measurement.
The [run log](evidence/run.log) records Linux x86-64, CPython 3.12.16,
Boogie 3.5.5.0, .NET 8.0.22, Z3 4.13.3 and the server digest. This uses the
retained executable from `8bb2bb9998dc4fca33b0143faebf12d687cc64c5`.
One execution followed the [published protocol](PROTOCOL.md#registered-collection)
with no amendments or retries.

The [collection](evidence/collection.tar.gz) contains all 107 files,
including events.jsonl per arm, both SPG result directories, four image
receipts, four raw streams and the original summary. Replay offline in this
directory with assertions enabled.

```bash
set -eu
(cd evidence && sha256sum -c SHA256SUMS)
out=$(mktemp -d)
tar -xzf evidence/collection.tar.gz -C "$out"
cmp "$out/summary.json" evidence/summary.json
python3 -B assess.py registered "$out" | cmp - evidence/summary.json
python3 -B counts.py "$out"
```

## Limits and next test

The [earlier provider replay](../RT-01-T05-T06-PROVIDER-REPLAY.md) created
new consumers. This run began from an imported checkout and tested deletion
of its previous policy. The provider was supplied by the organizer. No
participant authored it. The checker is separate code reading recorded MCP
evidence, without a second solver or blind reviewer. Unlike
[T06](../T06-DURABLE-HANDOFF-01/REPORT.md), T05 allows changing consumer
bodies. The observed success leaves frozen consumer replacement and atomic
activation unresolved. Require independent review of the public starter
and its controls before any separately authorized, disjoint evaluation.
No sealed work or participant assessment occurred.
