# RT-19 — Recover an authorized edit after a lost response

- **Registry study:** `toolchain-workspace-recovery`, criterion c3.
- **Experiment:** APPLY-RECEIPT-RECOVERY-01.
- **Status:** Executed for eight local daemon and client combinations.
- **Baseline:** `6b5302ce55425fd1a172938040e2d907486f6428`.
- **Evidence:** Ordinary Toolchain API and independent durable catalog observations.
- **Decision status:** No architecture decision requested.

## Problem and hypotheses

A development client can lose an edit response while the daemon is
writing the new workspace. Retrying must safely distinguish an edit
that has reached durable state from one interrupted before that point.
A workspace revision, source change and request receipt should appear
together. The two branches should converge on exactly one accepted
revision, including when a different authorized MCP client sends the
retry.

The [preregistration](APPLY-RECEIPT-RECOVERY-01/protocol.json)
fixes the two process cuts, two stores, both client transitions and
falsifiers. The hypothesis fails if a restarted client sees a partial
edit or receipt, a stored edit advances again, or the exact retry
returns an acknowledgment inconsistent with the durable state.

## Prior art and alternatives

The [ordinary workspace recovery study](RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md)
already observed staged and published package recovery at
`commit_workspace`. Its successful pre-interruption edits also
exercised exact acknowledgment replay. The
[persistent-store benchmark](RT-19-PERSISTENT-STORE-BENCHMARK.md)
compares timings for those package publication cuts. The present
work interrupts an ordinary source edit earlier at
`apply_change_set`, before package acceptance and output. A
retry rule based solely on current revision could treat a successful
lost response as an unusable stale request. A durable reply tied
to the exact request preserves that distinction.

## Formal model and assumptions

The initial authorized workspace has revision zero. The request
sets its first version and adds an exact scalar caller, helper and
contract. The helper returns 43. Successful application persists
revision one and a receipt indexed by the workspace and request
key. This receipt records the digest of the expected revision and
operations, and the original result. A separate sibling workspace
uses the same textual key to apply a helper returning 45. Both
transport clients act as the same authorized local caller with an
ephemeral token and independent MCP initialization.

The replay reuses the [earlier timing observer](PERSISTENT-MCP-WORKSPACE-RECOVERY-01/checkpoint.c)
to stop the process after a completed stage marker. Its parent
reads the ordinary JSON file or the SQLite state row in read-only
mode, then terminates the stopped process. Restart runs the
unchanged server without instrumentation. The stage marker occurs
after constructing the replacement state and before the storage
call. The persist marker occurs after that call returns.

```mermaid
flowchart LR
    A["Authorized edit of revision zero"] --> B["Build candidate state"]
    B --> C["Persist revision, source and receipt"]
    C --> D["Reply to client"]
    B -. "Exit before store" .-> E["Restart sees revision zero"]
    C -. "Exit before reply" .-> F["Restart sees revision one"]
    E --> G["Other MCP client retries and stores one edit"]
    F --> H["Other MCP client retries and receives saved result"]
    G --> I["Inspect exact revision and source"]
    H --> I
```

The diagram separates application state from response delivery.
The process exits are local to the disposable daemon. They supply
no observation about power loss or writes at an actual Git ref.

## Observations

| Checkpoint | Cells per replay | Catalog before exit | Restarted API | Exact retry |
| --- | ---: | --- | --- | --- |
| After candidate state construction | 4 | Revision zero, no receipt, zero functions in target workspace | Revision zero | Stores revision one and the matching response |
| After the durable store returns | 4 | Revision one, receipt and exact stored helper | Revision one | Returns the already recorded response at revision one |

Each row crosses JSON and SQLite with both bundled-to-independent
and independent-to-bundled client transitions. All eight requests
lost their transport response. Each retry matched the durable
response and exposed the exact helper body, selected caller
and contract identities at revision one. The independent catalog
reader recomputed the digest from the preregistered expected revision
and operations. The two arms differ in receipt presence before
retry. After retry, their exact semantic observations agree.

### Rejected requests

All eight documented same-key, different-payload controls returned
`Conflict`. A subsequent unchanged request still returned the
correct acknowledgment. In all eight cells, the sibling retained
its separate request receipt and selected body even though it used
the same textual key. This is an observation about workspace
scope for one authorized caller. Principal separation, Git
worktree coordination and physical durability remain open.

## Reproduction

Use the pinned Linux x86-64 Toolchain binary built at
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14
and GCC 14.2.0. The [runner](APPLY-RECEIPT-RECOVERY-01/check.py)
checks exact server inputs against its executing binary provenance,
pins both client implementations and validates the reused observer.
The [receipt](APPLY-RECEIPT-RECOVERY-01/evidence.json) preserves
the independent read-only projection, exact response, request
digest, revision and call pins for each cell. It excludes the
ephemeral token and session headers. Hash seeds 37 and 91 produce
byte-identical results. The table presents categorical counts
without a latency chart. The diagram was checked against phase
order, with hosted rendering left untested.

```sh
study=research/toolchain-and-collaboration/RT-19/APPLY-RECEIPT-RECOVERY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
jq -e '
  .cases | length == 8
  and ([.[] | select(.cut_durable_state.receipt == null and .restart_revision == 0)] | length) == 4
  and ([.[] | select(.cut_durable_state.receipt != null and .restart_revision == 1)] | length) == 4
  and all(.[]; .retained_edit.revision == 1
      and .same_key_other_payload.code == "Conflict"
      and .same_key_sibling_unaffected)
' "$study/evidence.json"
```

## Limitations

The experiment observes a complete store call and an ordinary
process restart. It cannot establish how the same storage changes
survive power loss. The receipt tests use one server, one authority,
a single small scalar workspace operation and no real Git worktree
synchronization; they do not measure competing distributed writers.

## Decision boundary and traceability

[ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md)
separates workspace edits, MCP sessions and accepted snapshots.
The observed local edit receipt survives a lost response across
the named process cuts. The next integrated test would bind
the same authorized operation and exact response to a persisted
Git worktree generation, actual ref, and external edit, with
both process exits replayed. Criterion c3 remains open for
that boundary and for permission comparisons beyond the tested
shared authority. [PLAN §7.6](../../../PLAN.md#76-toolchain-server-and-semantic-development-api-rt-19) · [Stage 7 registry](../../research-management/registry/stage-7.json)
