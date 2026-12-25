# RT-03 · Cancellation while holding a returned owner

**source-paths-and-cleanup/c3 remains open.** The ordinary native path
composes ownership return, cancellation and nested cleanup failure in
one worker. On both revisions the ordinary verifier refused a termination
budget before analysis. No source-linked exhaustion verdict was obtained.

## Question and scope

Can the stock verifier bound the same cleanup that runs when a peer
cancels a suspended owner? The [previous settlement](../RT03-TYPED-SETTLEMENT-STOCK-01/findings.md)
tested retention separately from cancellation. Here the peer waits until
the returned descriptor has been checked live. This makes loss of the
obligation during the transfer observable. [ADR 052](../../../../draft/adr/052-ownership-and-memory-model.md)
motivates checking destruction and publication order. These observations
do not adopt a failure policy for a panicking destructor.

The [prospective protocol](protocol.json), [authored bodies](bodies.json),
[C observer](provider.c) and [runner](check.py) were published and
remote-checked at `463e2b42b0cee2a8752f2fa325128b7487df83f5` on
`e4e198e988302e2c3ad586bb58f5b5b3440362d4`. The runner uses the
[preceding harness](../RT03-TYPED-SETTLEMENT-STOCK-01/check.py) for
stock MCP calls and initial package setup. Two sibling versions change
the worker's step count and version label. No product code was patched.

## Obligations and observations

The diagram follows the single descriptor. A separate sentinel owner
with fd −2 in the disposer records exit from the caller scope without
closing any descriptor. The nested helper owns no second copy of the
resource.

```mermaid
flowchart TD
    A["Worker acquires pipe end"] --> B["Move owner into release with separate loan"]
    B --> C["Retaining error returns live owner"]
    C --> D["Suspend, peer requests cancellation"]
    D --> E["Dispose calls finish with 2 or 3 steps"]
    E --> F["Close once and observe closed"]
    F --> G["Caller witness, peer observes ready, cancelled pair result"]
    E --> H["Overflow, unwind to caller witness, exit 101"]
    E --> I["Loop, external timeout, outcome unknown"]
```

In both [initial](attempt1.json.gz) and [clean repeat](repeat.json.gz)
receipts the ordinary server accepted the changes, verified and committed
them, then a fresh server imported and built the exact committed snapshots.
Each run used a new process. The common event prefix was
`10 37 40 42 71 20 30 60` followed by two or three `61` events.
These mark acquisition, loan payload 7, injected status −7, open descriptor,
same live returned fd, readiness for cancellation, peer request about to
issue, disposer entry and each helper step. The C fixture provides real
pipe and descriptor probes, an injected retaining result and mode inputs.
The worker, move, match, suspension, cleanup loop and arithmetic are
authored LLMLang.

| Mode | Exact suffix on both versions | Result per run |
| --- | --- | --- |
| 0 | 50 51 69 80 90 | Close attempted and observed closed, sentinel dropped, peer saw completion and closed state, pair returned cancelled worker and successful peer. Exit 0. |
| 1 | 62 69 | Nested addition overflowed before close. The caller sentinel ran during unwind. Exit 101 with overflow diagnostic. No observed release or peer completion. |
| 2 | 63 | Helper entered the loop. The observer returns zero on every condition probe. No later event by the 3 s deadline. **Unknown** after termination by the harness. |

All six predicted process outcomes matched in each pass. An additional
worker reused the original moved owner. In each pass authoring succeeded
and native compilation refused it with E0382, leaving no process to run.
The [independent checker](audit.py) derives expected sequences separately
from execution, checks authored bodies, applied scopes, primitive calls,
commit/import/build links and diagnostics. It rejects omission, duplication,
stale edit, wrong build subject, changed exit, spurious close and removed
obligations. See [first audit](audit.json) and [repeat audit](repeat-audit.json).
The authored edit operations, identities and verification reports agree
across passes. Snapshot IDs and executable digests differ across fresh
runs. Each audit checks snapshot continuity within its own run. No
byte-identical build or independent human review is claimed.

## Missing analysis and next discriminating test

Each of the three ordinary reports per pass had 19 distinct assumed
primitive call edges, status `ASSUMPTIONS_RECORDED` and empty `checks`.
These include the retaining attempt, recovery, yield, cancellation and
completion wait boundaries. Native success was `unchecked`. All three
matched `termination_budget=1` requests returned `InvalidArguments`.
[RevisionInput](../../../../draft/src/server/lib.rs#L3199) denies unknown
fields. Its optional process switch invokes [process cases](../../../../draft/src/server/lib.rs#L2326)
and supplies no cleanup termination bound. The two or three steps here
are program work. Neither those steps nor the process deadline exhaust
a maintained analysis budget. The missing component is admission and
bounded analysis of the cleanup reachable through cancellation of the
returned owner, with revision-specific unfinished obligations.

Once supported, run the same two worker bodies with a cleanup loop
unrolling limit of one and then three. Require explicit unresolved
continuations at one, distinguish the two finite counts at three,
preserve the panic edge and retain the stalled path as unknown unless
a cycle is justified under the external condition. Reject reuse across
worker identities. This remains unmeasured. The observed schedule does
not establish all races, the internal instant of terminal publication,
or descriptor disposition after process death. A synthetic error does
not establish kernel close failure behavior.

## Reproduction

Use the frozen commit in a clean checkout with the ordinary Boogie/Z3
environment. The receipts record Rust/Cargo 1.85.1, GCC 14.2.0, binutils
2.44, Z3 4.13.3, archive and binary hashes. Each pass allows 90 s per RPC
and one process per revision and mode. The clean repeat reused the built
server. Run the audit commands from the findings checkout.

```sh
d=research/language-design/RT-03/RT03-TYPED-CANCEL-UNWIND-01
cargo build --locked --manifest-path draft/build/server/Cargo.toml
PYTHONHASHSEED=37 python3 -B "$d/check.py" \
  --server draft/build/server/target/debug/llmlang-server \
  --output /workspace/fresh.json.gz
python3 -B "$d/audit.py" /workspace/fresh.json.gz
python3 -B "$d/audit.py" "$d/attempt1.json.gz" "$d/repeat.json.gz" | cmp "$d/audit.json" -
python3 -B "$d/audit.py" "$d/repeat.json.gz" | cmp "$d/repeat-audit.json" -
```

Hosted diagram rendering was not checked. The registry adds evidence
only. No existing criterion, verdict or shared plan row changes.

Both registry and transition checks passed against the requested base
`e4e198e9`. The broader comparison to local `origin/main` at `15083af0`
passed transitions but flagged an unrelated unassigned RT-13 report
(`RT-13-LLMLANG-WEB-DEPLOYMENT-AND-BROWSER-JS.md`). That study was left
untouched. The fetched #1098 tip `45563ba0` had no intervening draft or
RT-03 changes. These observations remain pinned to the original base.
