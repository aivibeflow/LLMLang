# RT-24 · A matching public binding can conceal a lost caller migration

Stage 4, snapshot-mapping-recovery/c2, 2026-12-25. Partial executable
evidence. The [protocol](protocol.md) was pushed and the remote SHA
ff82561737c5ac926423ed554322a52ed76272f9 read back on the isolated
work-1098-snapshot-mapping-dec25 branch before measurement. Source
3f7becc0a3a0486b712d73020f523fd63d0a18db. No architectural decision.

**A clean Git child and a matching public binding did not guarantee the
requested caller migration.** In seven of nine process cuts the catalog
ended with the child’s old entry point. In the other two the catalog
recovered the requested new entry while Git still selected the old one.
All nine final workspace commit attempts returned Conflict.

## One matched history

[RT-20](../../RT-20/CHAIN-INTENT-01/REPORT.md) tested omissions without
moving Git. [RT-19](../../RT-19/ADVANCED-HEAD-PUBLICATION-01/REPORT.md)
advanced Git with a different function body during recovery. Here the
competitor has **the same new public main**. We reused only the base,
full and subset operation arrays from the RT-20 archive. Every arm began
from a copy of one closed SQLite seed with the same revision-zero
workspace. The independent HTTP MCP client used ordinary owner access.
The intent below is an experimental expectation, never an approval.

~~~mermaid
flowchart LR
    P["Git parent and verified 1.0.0"] --> A["A requests both new callers"]
    P --> B["B requests only new main"]
    B --> G["Git child selects old wrap and new main"]
    A --> C{"A exported at interruption?"}
    C -->|No| I["B import wins, A remains open"]
    C -->|Yes| R["Restart commits A, B import conflicts"]
~~~

The diagram summarizes final selections after restart and explicit import.
A requires new wrap → new main → new add. Each call pins the exact new
callee and requires result 38. Both generations remain addressable.
B changes main and add but retains the old entry wrap → old main → old
add with result 37. These values follow from the constant bodies and
direct calls. Both candidates bind the same new public interface to main
and passed ordinary verification. B was published in a separate seed copy.

| Physical selection | Snapshot | Entry |
| --- | --- | --- |
| Parent 58b72fd94136e4255ac068d862ee4966c86f2d9b | 56a4db2d411650e185677cd7d4823b5d06b4ba2e9791740a4b9d7d979fdf7a4f | Old wrap |
| Child 005aac45d0b74fea5bf7754832786142d58e12d5 | e4244bddd0bccf258f6828cd24cbf1444bc2b3fa25f257c9a23d20a3762995c4 | Old wrap |

The direct child also changes payload/release.json from 1 to 2. Each
local fast-forward used that same child. For apply and commit it ran
during downtime. For import it preceded the interrupted B import with A
already verified. The [summary](summary.json) gives exact implementation,
contract and recovered snapshot IDs. Verification timestamps can change
A’s snapshot between arms. Its desired binding, entry and pins are fixed.

## Recovery evidence

The observer stopped the daemon at passed timing markers, followed by
SIGKILL and lost transport. Each row ran once. After restart we imported
B, replayed A’s exact edit, verified it if interrupted during apply,
attempted A commit and read all catalog snapshots through inspect_spg.

| Completed step at interruption | Durable observation and restart | Final selection |
| --- | --- | --- |
| Apply stage state | Revision 0, no receipt. Replay created revision 1 | B |
| Apply persist state | Revision 1 and exact receipt survived | B |
| Commit write package tables | Staging lacked package.json. Restart removed staging | B |
| Commit write package metadata | Complete staging discarded | B |
| Commit write pending journal | Staging and journal cleared, no A publication | B |
| Commit publish package | Export and journal, old catalog. Restart installed A | A |
| Commit persist state | Export and new catalog survived, journal cleared | A |
| Import stage state | B absent at restart, retry imported B | B |
| Import persist state | B present at restart, reimport returned B | B |

When B won, import reported unchecked and A hit a binding version conflict.
When A won, B hit that conflict and A reported workspace already committed.
The exported A bytes survived both cuts. A discarded staging directory
establishes local cleanup only. The Git child remained current throughout
restart and replay. No case restored both domains to the parent.

## Independent checks and limits

The [audit](audit.py) loads no producer. It uses earlier independent
[Git](../GIT-SPG-PUBLICATION-CUTS-01/audit.py),
[receipt](../NARROWED-CONTRACT-RECOVERY-01/audit.py) and
[chain](../../RT-20/CHAIN-INTENT-01/audit.py) checks. It rehashes Git
commits, trees and all blobs, checks index and tracked inventories,
derives operation lists and both generations’ direct identities, checks
call compatibility obligations and verification runs against the exports,
and reconstructs each selected package snapshot from inspect_spg rows
and the predicted selection using the [server serialization](../../../../draft/src/server/lib.rs#L3091).
The initial checker included empty constants and exports maps omitted
from the persisted program. Correcting that conversion left observations
unchanged. At the tables-only cut no metadata was observed. Only the
table checks apply there. Five archive mutations covering omission,
duplication, stale Git, wrong caller and changed verdict were rejected.
These checks share earlier research code and trust the daemon and solver.

RT-19 recovery and RT-20 caller selection are observed on the same
histories. RT-22 and RT-23 remain external Git observations. The ten-tool
schema exposes path-only import and workspace, revision and optional
process cases for commit. No maintained operation joined the exact Git
parent, generation, mapping revision, selected file and authorized caller
plan. Zero coordinated cuts. The mapping above is reconstructed evidence.
Keep c2 open for the other lineage alternatives and unresolved conflicts.
When supported, repeat with a durable joint receipt and test refusal of
B before publication plus recovery after ref movement. Preserve the
[ADR-014 deferral](../../../../PLAN.md#45-end-to-end-semantic-merge-and-synchronized-commit-lifecycle).
No semantic merge, authority simulation, power loss or mid-ref crash tested.

## Reproduction

Linux x86-64, Python 3.12.14, Git 2.56.1, Cargo 1.85.1, Boogie 3.5.5.0,
.NET 8.0.428, Z3 4.13.3 and cc. Server SHA-256
190d0f17dfb98ea1e2ccdd2bddb9444e94d396ecdf9d580e98c9524b90cc8398.
[First run](raw.json.gz) and [clean checkout repeat](repeat.json.gz)
each completed nine of nine cells within 900 seconds with no harness
retries or paid calls. The repeat at 8a4954def053dc55ece357767a4fd3c6b9f36269
used the same compiled binary and passed the same audit. These paired
cuts carry no independent failure-rate estimate. Mermaid rendering untested.

~~~sh
set -eu
p=research/toolchain-and-collaboration/RT-24/CHAIN-HEAD-01
python3 -B "$p/audit.py" "$p/raw.json.gz" | cmp - "$p/summary.json"
python3 -B "$p/audit.py" "$p/repeat.json.gz"
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
out=$(mktemp)
timeout 900 python3 -B "$p/run.py" "$out"
python3 -B "$p/audit.py" "$out"
~~~
