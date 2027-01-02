# Native reuse across rollback and redo of a consumed contract

**RT-11 · FIXED-TOOLCHAIN-REUSE-01 · compiler-invalidation/c2 · 2026-12-26**

The maintained MCP `build_package` route reused four complete Linux
cdylib actions in each series. Rollback and redo both hit after the
first consumed edit missed. All 14 successful warm/fresh pairs matched
byte for byte in both ELF and C header. Both withdrawal pairs refused
the request before lookup. This meets the registered test on this
fixed-toolchain profile. It gives no evidence of function-level reuse
on a novel edit or of safe reuse across toolchain changes.

## What changed and what ran

[Protocol and pipeline diagram](protocol.md) · [Schedule](schedule.json) ·
[Fixture](../STATIC-IMPORT-CONTRACT-01/fixture.json) · [Backend](../../../../draft/src/server/native/shared_action.rs)

The required range changed from 40–41 to 41–42. The caller's published
body named the new required hash, its implementation changed and its
verified call pointed to that hash. The provider still returned 41.
The [prior withdrawal study](../PRIMED-ARCHIVE-WITHDRAWAL-01/QUALIFIED-REPLAY.md)
observed a launch on every delivery. Here both arms enabled the
two-entry cache. Fresh always used a new daemon and state directory.
The comparison holds relative compiler source naming fixed.

| Pair | Warm action in each series | Fresh action | Reason |
| --- | --- | --- | --- |
| Prime | Compile | Compile | Empty caches |
| Edit | Compile | Compile | New required hash changes emitted source |
| Rollback | Restore | Compile | Original action still resident |
| Redo | Restore | Compile | Edited action still resident |
| Repeat | Restore | Compile | Unchanged edited request |
| Withdraw | Refuse | Refuse | Missing selected archive |
| Recover | Compile | Compile | Same source, different staged archive |
| Repeat B | Restore | Compile | Replacement action resident |

The first edit invalidated one whole compiler action for the new
request without evicting its predecessor. The caller symbol changed
from `5efbe766…` to `24471ccb…` and its definition moved across
`2605c62e…` in generated Rust. Both A products nonetheless had ELF
digest prefix `566bfc6d064feb`. These two warm edit misses (one per
series) were redundant in hindsight at the byte level. The exact
source key could not admit them without establishing equivalence
before compilation. There were zero resident exact-key misses. A
future test could compare a separately validated symbol normalization
against these cases. No normalization was used here.

Withdrawal preserved the previous callable warm product. That stale
file returned [41, 8] and never counted as a new success. Recovery
invalidated one action per warm series, with new ELF prefix
`d0add06730ef50` and [41, 16] in both arms. All headers retained
prefix `cc6e4a14d577cb`. None of the eight hits disagreed with the
fresh artifacts, launch history or export probes. The probes cover
only the scheduled calls. Build status remained unchecked.

## Observations, controls and cost

[First raw capture](first.json.gz) · [Replay raw capture](replay.json.gz) ·
[Observer](observe.py) · [Independent checker](audit.py) ·
[Full paired costs and decisions](audit.jsonl) · [Table generator](costs.py)

The separate checker reconstructed the package predicates and verified
calls from saved tables and files. It rebuilt each action digest from
observed compiler inputs and the target state path, compared launch
records against server timing events and checked products and probes.
Each series rejected all six substitutions (wrong snapshot, added
launch, wrong action event, false delivery during withdrawal, stale
probe and stale product). This is independent logic on shared captures.
The observer runs at the rustc boundary. There was no separate kernel
process tracer. Equal ELF bytes were compared live and archived by
digest. They cannot be independently executed from the receipts.

Each row totals eight requests, including the refusal. Archive preparation
is outside RPC. Key, restore and miss are inside RPC. The rustc interval
includes the observer and is nested in miss. Do not add nested columns.

| Series | Arm | Launches | Hits | Refusals | Archive ms | RPC ms | Key ms | Restore ms | Miss ms | rustc ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First | Warm | 3 | 4 | 1 | 303.956 | 9586.270 | 9.174 | 101.282 | 6594.944 | 6566.124 |
| First | Fresh | 7 | 0 | 1 | 1763.023 | 24781.698 | 1.480 | 0.000 | 20789.911 | 20554.555 |
| Replay | Warm | 3 | 4 | 1 | 395.383 | 9963.874 | 1.218 | 209.445 | 6698.498 | 6662.792 |
| Replay | Fresh | 7 | 0 | 1 | 1417.192 | 19141.042 | 19.004 | 0.000 | 16887.060 | 16782.776 |

Internal setup took 30.266 and 58.872 seconds within totals of 88.145
and 106.027 seconds. [Outer commands and exits](commands.jsonl) record
979.671 s for the [offline build](build.log), 92.263 and 112.033 s for
collection and 1.663 s for audit, totaling 1185.630 s before rounding.
All four exited zero. No omissions, retries or paid runs. Preparation,
development and reporting are outside these timers. Recovery RPC was
slower warm in both series. The single graph, fixed warm-first order,
shared host load and repeated requests preclude a population speedup
estimate or independent-task confidence interval.

## Publication and reproduction

The coordinator confirmed publication on PR #1102 before collection.
[Preflight](preflight.log) recorded the locally tracked
`origin/research/registry-completion-wave-2` head, matching detached
checkout and tree `3e4deadb6b35e2ab15ae54315bd6bbe6900a81c6`.
The [runner](run.py), observer, checker, schedule, protocol and backend
matched the prepared files. No amendment or held-out selection.
Use the protocol commands at the pin with an isolated offline Cargo
home and fresh target. The exact executable digest is in the command
receipt. The local shared tools supplied Rust/Cargo 1.85.1, .NET
8.0.22, Boogie 3.5.5 and Z3 4.13.3. Python was 3.12.16.

To inspect the archived output from the result checkout, the following
audit command emits the two JSON arrays in [audit.jsonl](audit.jsonl).
The cost command prints the above table and per-pair RPC times.

~~~sh
d=research/toolchain-and-collaboration/RT-11/FIXED-TOOLCHAIN-REUSE-01
PIN=8bb2bb9998dc4fca33b0143faebf12d687cc64c5
timeout 120 python3 -B "$d/audit.py" "$PIN" "$d/first.json.gz" "$d/replay.json.gz"
python3 -B "$d/costs.py"
~~~

```research-verdict
{
  "study": "compiler-invalidation",
  "criterion": "c2",
  "protocol": {"commit": "8bb2bb9998dc4fca33b0143faebf12d687cc64c5", "path": "research/toolchain-and-collaboration/RT-11/FIXED-TOOLCHAIN-REUSE-01/protocol.md"},
  "observations": [
    "research/toolchain-and-collaboration/RT-11/FIXED-TOOLCHAIN-REUSE-01/first.json.gz",
    "research/toolchain-and-collaboration/RT-11/FIXED-TOOLCHAIN-REUSE-01/replay.json.gz"
  ],
  "independent_check": "research/toolchain-and-collaboration/RT-11/FIXED-TOOLCHAIN-REUSE-01/audit.py",
  "controls": "Each series rejected six substitutions and refused both missing-archive requests before lookup.",
  "paired_analysis": "Fourteen delivered pairs matched both files and probes. Two withdrawal pairs agreed on refusal. Both series exercised one graph.",
  "cost": "Six warm and fourteen fresh compiler launches. Outer build, collection and audit totaled 1185.630 seconds without retries.",
  "outcome": "Both consumed reversals hit in each series. The first edit changed the caller symbol and source order but yielded identical ELF bytes. Replacement changed the ELF and probe.",
  "limitations": "Opt-in Linux x86-64 cdylib cache on an immutable toolchain. Whole-action reuse only. Fixed order and shared observations."
}
```
