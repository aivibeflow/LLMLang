# RT-24 Ordinary Toolchain and Git snapshot-mapping boundary

**Registry study ID:** `snapshot-mapping-recovery` in the [Stage 4 registry](../../research-management/registry/stage-4.json)

- **Research item:** RT-24, `RT-24-ORDINARY-WORKTREE-MAPPING-01`
- **Status:** Completed for current scope
- **Outcome:** Supported within scope, with coordinated recovery open
- **Decision status:** Existing [ADR-014](../../../draft/adr/014-git-semantic-merge.md) deferral applies
- **Baseline:** `3970ac7ac8e7a0e2df70bf5278aca3b5629460a8`, PR #1090
- **Evidence type:** Mixed, executable observations and archived model comparison
- **Updated:** 2026-12-20
- **Normative boundary:** Exploratory only

## Problem and hypotheses

RT-24 has process-cut evidence for a local candidate mapping and Git protocol. This study asks whether the ordinary Toolchain and Git interfaces exhibit the same distinctions between editing presentation, changing a selected provider, and recreating an occurrence at the same path. A snapshot is the immutable Toolchain SPG identity. A Git tree identifies tracked paths and their contents. An occurrence is a particular lifetime of an entry, so equal contents after deletion and recreation cannot establish continuity. An exact caller edge contains the caller identity, the callee implementation hash and the required contract hash.

The experiment projects three archived histories onto the maintained interfaces. The public provider selection can change from a function returning 42 to a function returning 43 while an existing caller still requires and invokes the old exact pair. An external tracked alias can change its presentation independently of an existing snapshot. Identical Git trees before deletion and after recreation can retain identical alias bytes even though Git records distinct commits. The [preregistered protocol](ORDINARY-WORKTREE-MAPPING-01/protocol.json) records falsifiers and bounds. The positive run motivated a separately declared follow-up control for explicit incompatible retargeting.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence link and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| c1 · Three identity models covered common Git histories. A separate publication fixture exercised lost replies after a validated tree was published. | A new ordinary-package projection alone provides no lineage-policy comparison. | Existing criterion met by its registered evidence. | [Common histories](RT-24-COMMON-IDENTITY-HISTORIES.md) and [RT-23 exact-tree receipt](../RT-23/RT-23-EXACT-TREE-COMMIT-RECOVERY.md). | No new c1 claim. |
| c2 · Against the same histories, check snapshot mapping, required caller changes and recovery after each interrupted update across RT-19, RT-20, RT-22 and RT-23. Preserve unresolved conflicts and the ADR-014 deferral. | Exact original caller pair persists across reselection. Old alias fails the exact join against the changed snapshot. Explicit retarget with the old contract fails. A matching maintained mapping/ref/generation endpoint with tested interruption cuts would change the open boundary. | Two published and independently reimported package snapshots per replay, one rejected incompatible retarget, one external alias rename and one deletion/recreation per replay. Fresh authoring produced different exact snapshot IDs. Git and package replay used separate ordinary interfaces. Native combined interruption/recovery observations in this experiment total zero. | [Receipt](ORDINARY-WORKTREE-MAPPING-01/evidence.json). Read public SPG call graph and ordinary package export independently. Compare pinned Git blob, raw worktree bytes and fresh clone. Archive join covers three histories and all three candidate schemes. | Remains open. Exercise exact selected-input, lineage approval, caller evidence, tree/ref and generation binding through one coordinated interface. Replay all relevant interruption cuts and conflicts with their exact receipts. |

## Prior art and alternatives

The [RT-19 interchange boundary](../RT-19/RT-19-INTERCHANGE-AND-PUBLICATION-BOUNDARY-2026-11-25.md) distinguishes a validated package export from publication at a Git ref. Its [external edit study](../RT-19/RT-19-WORKTREE-EXTERNAL-EDITS-2026-11-25.md) separates checkout bytes from canonical tracked contents, including filters and attributes. The current experiment narrows the input to one regular text file without attributes. [RT-20](../RT-20/RT-20-LLM-PATCH-PLANNING-AND-HASH-PROPAGATION.md) treats changing an exact call edge as a separate compatibility action. [RT-22](../RT-22/RT-22-LLMLANG-GIT-REPOSITORY-AND-WORKTREE-MCP.md) proposes Git and worktree discovery and editing surfaces. [RT-23](../RT-23/RT-23-MAPPING-TREE-PUBLICATION.md) tests preserving an authorized exact mapping in the committed tree using a candidate coordinator. Durable Git receipts have additional native Git coverage in [RT-24 synchronized worktree and recovery](RT-24-SYNCHRONIZED-WORKTREE-AND-RECOVERY-2026-11-25.md).

The [historical mapping protocol](RT-24-SNAPSHOT-MAPPING-RECOVERY.md) compared stable entity, scoped slot, and explicit lineage. A stable entity identifier requires separate issuance and continuity policy. A scoped slot can match a location while distinguishing a changed lifetime. An explicit lineage declaration can preserve continuity when supported by evidence and leaves missing mappings unresolved. A snapshot-level package key serves recovery of exact immutable records and contains too little information to select among these alternatives. The maintained API and candidate coordinator answer different parts of the composition question. [ADR-014](../../../draft/adr/014-git-semantic-merge.md) supplies the architectural boundary and defers semantic merge-related implementation. [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) supplies the exact semantic object scope.

## Formal model and assumptions

`(snapshot, provider, caller-edge)` is the tuple claimed by a synthetic external JSON alias. Exact matching compares this tuple literally and checks the selected file bytes against the trusted source revision. Alias text is a presentation field. Commit identity also includes history metadata, including the parent. Equal trees and alias bytes can therefore identify distinct commits. The comparison fixture uses SHA-1 Git object IDs and UTC fixed Git commit dates. Neither the alias contents nor Git parentage assigns language-level authority. Git has no repository-local attributes or hooks in this fixture. The package verifier status is accepted as an observation made by the maintained gate in this environment.

```mermaid
flowchart LR
  W[Ordinary MCP package workspace] --> A[Publish exact verified package snapshot]
  A --> I[Fresh catalog imports exact package snapshot]
  E[External edit of a tracked alias] --> T[Ordinary Git commit and exact blob]
  T --> G[Fresh clone recovers alias bytes]
  A --> J[Independent exact tuple comparison]
  T --> J
```

The two replay routes meet only in the independent tuple comparison. The diagram shows where an integrated coordinator would need to bind the authorized package, exact tracked input and history, and checked caller effects.

## Experiments and method

**Fixture:** Inline scalar package and Git alias in [check.py](ORDINARY-WORKTREE-MAPPING-01/check.py), with a fixed archived [source receipt](SNAPSHOT-MAPPING-RECOVERY-01/evidence.json) read from the baseline Git object. The [protocol JSON](ORDINARY-WORKTREE-MAPPING-01/protocol.json) fixes the historical cohort and source pins.

**Tool versions:** Linux x86-64 Debian 13, CPython 3.12.14, Git 2.56.1. Prepared server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, binary SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. Source comparison to the experiment baseline yields no diff under `draft/src` and the pinned server Cargo files. The verifier environment supplies Boogie 3.5.5, .NET 8.0.419 and Z3 4.13.3 from the existing tool cache. Their executable SHA-256 values are respectively `d5c8bb87daac2646d29af778b689841838f657c6880b56dd0b79cc28265bdd82`, `d9f0b8455e9402bfbd91de629d561e3d249d747f623054df25e48a5f33bdd09f` and `3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc`.

**Expected output:** Exit code 0 for each run and the comparison. The runner asserts the exact same-run receipts and gate outcomes. The comparator independently checks the pair of exact receipts and emits a deterministic invariant summary. The actual raw receipts omit temporary paths and preserve the observed IDs and verification timestamps. The workflow diagram and results table show discrete outcomes across three history projections, so a measured chart would add no information.

Run from a repository with the archive pin and maintained MCP test harness. Use the pinned binaries from the preparation manifest or the existing cache. Capture each replay outside the repository. Compare the resulting summary with the committed receipt. The historical raw receipts can also be compared directly.

```sh
study=research/toolchain-and-collaboration/RT-24/ORDINARY-WORKTREE-MAPPING-01
tool_cache="$(git rev-parse --path-format=absolute --git-common-dir)/llmlang-research-goal/tools"
for seed in 37 91; do
  BOOGIE="$tool_cache/boogie-3.5.5/boogie" \
  DOTNET_ROOT="$tool_cache/dotnet-8.0.419" \
  Z3="$tool_cache/z3-4.13.3/usr/bin/z3" \
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$tool_cache/cargo-target/debug/llmlang-server" > "/tmp/rt24-ordinary-$seed.json"
done
python3 -B "$study/compare.py" /tmp/rt24-ordinary-37.json /tmp/rt24-ordinary-91.json \
  > /tmp/rt24-ordinary-summary.json
cmp "$study/evidence.json" /tmp/rt24-ordinary-summary.json
python3 -B "$study/compare.py" "$study/replay-37.json" "$study/replay-91.json" \
  | cmp "$study/evidence.json" -
```

## Results and evidence classification

| History | Archived model result | Experimental result on ordinary interfaces |
| --- | --- | --- |
| Presentation rename | All three schemes preserve the exact caller pin. | `entry_a` changes to `entry_b` in a dirty worktree. The new bytes differ from the pinned Git blob. A normal commit changes the Git tree while the claimed package snapshot and exact caller tuple stay equal. |
| Body edit | The three schemes require compatibility evidence for a retarget. | The public `provider` binding changes from scalar 42 to scalar 43 under a public contract with no rules. The new published version has a distinct snapshot. Because the old provider remains in the package, the old caller body and its original required contract stay byte-for-byte equal. A separate workspace explicitly retargets the caller to 43 while requiring `result == 42`. The ordinary commit gate rejects it with `VerificationFailed`, category `provider-guarantee`. Both earlier package versions remain inspectable. |
| Same-value recreation in the slot | The scoped slot reports a changed lifetime. Stable entity and explicit lineage leave the retarget unresolved for the archived inputs. | Remove and recreate the tracked alias file. The resulting Git commit differs while the tree is identical to the pre-removal tree. The alias still names the original snapshot and provider. The surviving content identity leaves occurrence continuity unresolved. |

The public `tools/list` response contained ten workspace and package tools. `commit_workspace` accepted workspace ID, expected revision and optional process-case checking. Its schema contained none of the tested mapping, ref, tree, or worktree generation fields. The package side recovered two exact snapshot IDs and verified the resulting graph and binding from current exports after fresh catalog imports. The Git side recovered the exact final commit and tracked bytes in a clone using independent object copies. An old alias naming the first package fails the exact join against the second package, even though that package still contains the old caller edge.

A fresh reauthoring of either fixed semantic input produces a different ordinary Toolchain snapshot identity. Across the two recorded replays, the only changed export digests are `verification_runs.json`, `verification_runs.index.json` and `package.json`. The 10 run rows in version 1 and 12 in version 2 match by obligation and all remaining record fields after comparison separates `checkedAt` and its derived `runId`. Other export digests and exact caller edges match across the two replays. At the source pin, `commit` records verification history before computing the published identity, `snapshot_id` hashes the serialized full Program, and `run_row` uses the recorded wall-clock timestamp in its identity. The alias includes the exact old snapshot ID, so its tracked Git tree also changes across fresh authoring despite the fixed Git dates. Exact recovery from the original package export remains stable within each replay. The coordinator must therefore distinguish the exact export already used by the publication attempt from independently reauthoring the same semantic inputs. This observation covers the pinned package representation and measured verifier route. [Server commit and snapshot source](../../../draft/src/server/lib.rs) · [Verification run source](../../../draft/src/server/verification_runs.rs) · [Raw replay 37](ORDINARY-WORKTREE-MAPPING-01/replay-37.json) · [Raw replay 91](ORDINARY-WORKTREE-MAPPING-01/replay-91.json)

The three archived histories contribute 9 history/policy pairs and 36 recorded process-cut rows within the earlier seven-history, 84-cut study. The runner reads these archival rows from their exact source, and the original experimental protocol supplies their recovery evidence. The ordinary replays comprise four exact package reimports and two clones outside that protocol. The ordinary replay claims cover scalar canonical semantic bodies and the gate's observed results. They supply no native execution or independently checked proof theorem.

## Decision boundary and draft impact

The synchronized protocol and lineage schemes are research alternatives. The observed ordinary package identities and the native Git comparisons constrain the scope of a future exact recovery receipt. No draft change or decision is requested. The existing registry evidence keeps c2 open and tracks the remaining integration test. [Stage 4 registry](../../research-management/registry/stage-4.json) · [ADR-014](../../../draft/adr/014-git-semantic-merge.md)

## Limitations and unresolved questions

The experiment uses different package bytes from the archival model and projects the three named discriminators. Its ordinary API inventory is scoped to the pinned binary and public response. The accepted ADR-014 rule applies to implementation work, and the candidate Git coordinators remain separate experimental paths. A remaining test must bind exact authoritative lineage and caller evidence to the actual maintained publication route, including expected parent, selected tree and worktree generation. To close c2, replay the entire intended history and interruption set through that composition, including the three schemes' differing recreation decisions and unresolved divergent edits. The current evidence supports keeping exact immutable caller pins during provider selection and rejecting incompatible explicit migration. Choice of lineage policy and production coordinated recovery remain open.
