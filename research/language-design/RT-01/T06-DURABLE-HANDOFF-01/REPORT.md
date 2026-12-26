# RT-01 T06 selection failed for the compatible provider

**Registry study** [sealed-assignment-calibration c3](../../../research-management/registry/stage-7.json).
T06-DURABLE-HANDOFF-01 completed for this public starter on 2026-12-26
(executor UTC). The selection-only route is **refuted** for both consumers.
Keep c2 and c3 open. No normative change or decision requested.

## Test and result

[T06](../../../../agent-test-tasks/examples/T06-replace-the-pricing-provider.md)
allows a dependency selection while freezing both consumers. The
[protocol](PROTOCOL.md) required both consumers to select and verify 74
and neither consumer to verify a selection of 93 or 51. The compatible
replacement 74 has the same contract as the original implementation.
Both edits failed before a new call could be verified. Do not admit this
starter for evaluation on this route.

All six edits returned `ValidationFailed` with `missing callee contract`.
The [independent reader](assess.py) completed and returned
[compatible_only = false](evidence/summary.json). The four negative rows
match the narrow nonacceptance predicate. **Zero** of those four demonstrate
modular rejection. In particular, no consumer proof against 93 tested gross
zero and no consumer proof against 51 tested its weak guarantee.

| Offer | Same contract | Same implementation ID | Pin refusals | Verified old calls after restart | MCP request seconds |
|---|---|---|---|---|---|
| 93 | No | No | 2/2 | 2/2 | 53.102 |
| 51 | No | No | 2/2 | 2/2 | 34.364 |
| 74 | Yes | No | 2/2 | 2/2 | 28.852 |

Each row covers checkout and receipt in one fresh JSON store. Times sum
the recorded tool and resource request durations per store, excluding
startup and teardown. Total elapsed collection time was 120.805 seconds.
The [descriptive table script](describe.py) was added after collection.
It also checks the embedded base identifiers against the archived SPG
functions. There is one task and fixed order, so these are counts and
observed times without population estimates or speed comparisons.

All six missing-dependency controls failed as planned. The 24 verification
calls returned VERIFIED across 12 initial checks (base provider, two
consumers and one offer per store), six checks after refused edits and six
checks after restart. Each offer verified against its own contract.
For both consumers the revision stayed at zero, version 1 remained pinned
and each reported call named the old implementation. All six pairs of
resource reads agreed across shutdown and restart, with six distinct daemon
PIDs. No UNKNOWN or REJECTED verdict was observed. Verification of the
unchanged workspaces supplies no proof about the proposed replacement.

## Why the positive control matters

```mermaid
flowchart TD
  A[Both consumers call implementation 8af83e52bca7] --> B[Stage pricing version 74]
  B --> C[Same contract fb8e290a7a76, new implementation 6a59d0491d20]
  C --> D[Pin rejected during validation]
  D --> E[Restart retains version 1 and the original call]
```

The diagram follows the positive control. Prefixes abbreviate SHA-256
identifiers in [functions.json inside the archive](starter.tar.gz).
The old implementation is embedded in both canonical bodies. Even the
matching contract on 74 leaves that implementation identifier unresolved.

Source inspection after collection explains this observation. At the
retained server revision, [changes.rs](../../../../draft/src/server/changes.rs#L1621)
checks the expected pin and updates the candidate manifest.
[Dependency resolution](../../../../draft/src/server/lib.rs#L615) uses
package name and binding version. [Obligation construction](../../../../draft/src/server/obligations.rs#L76)
looks up the callee by implementation hash before checking the required
contract. Its missing lookup emits the observed text. The source links
point into the protocol tree. For the exact binary source use
`git show 8bb2bb9998dc4fca33b0143faebf12d687cc64c5:draft/src/server/lib.rs`
at lines 581–607. The linked changes and obligations files match that
revision. This is a source diagnosis, without an instrumented internal trace.

The [prior replay](../RT-01-T05-T06-PROVIDER-REPLAY.md) could update
embedded call identifiers by editing functions. That would violate the
frozen-body condition here. The next engineering test should establish
whether a supported interface binding can select a new implementation
outside the unchanged consumer body while preserving the required contract
and rechecking the selected provider. Require explicit rejection for the
two bad offers and exact call evidence for 74 under a new published protocol.
Do not infer atomic activation, clean native replay, Git recovery, principal
isolation, independent review or private calibration from this test.

## Provenance and offline reproduction

The coordinator confirmed publication on PR #1102 before collection.
The clean local checkout matched commit
`adaf524ebfed76fce954403d7e1c3419a855d67e`, tree
`c41a51fa53ffd5c6379586a26c87958b22683f49`. One registered execution
followed the [frozen commands](PROTOCOL.md#execution-and-evidence) with
no amendments or retries. The [log](evidence/run.log) records all seven
input checks, four tool checks, the retained server digest, OS, versions
and time. Linux x86-64, Python 3.12.16, Boogie 3.5.5.0, .NET 8.0.22,
Z3 4.13.3. The executable came from
`8bb2bb9998dc4fca33b0143faebf12d687cc64c5`, separate from the protocol
revision. No binary from a later branch was tested.

Replay the 79 [event records](evidence/events.jsonl) from this directory.
The six session records, header and 72 requests include all refusals.
The reader checks event consistency independently of the runner, without
an independent solver or attestation of the transport.

```bash
set -eu
(cd evidence && sha256sum -c SHA256SUMS)
python3 -B assess.py registered evidence | cmp - evidence/summary.json
python3 -B describe.py
```
