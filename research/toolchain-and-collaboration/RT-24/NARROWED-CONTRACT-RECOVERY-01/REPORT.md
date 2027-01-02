# Narrowed caller contract across Git and Toolchain recovery

**Stage 4 study** `snapshot-mapping-recovery/c2`. **Disposition** Partial.
**Research source** `cff071db40ba73fabcec20ce30dcfef644dc615f`,
verified Draft #1098 head. **Preregistration** `f2f388538ef6c6e1e9c241ee086749c526936f7d`
and exact fixture refinement `e78eb0f1ea8d4521ca203c340797cd1042321302`.
Both were published before execution. [Protocol](protocol.md) ·
[Raw evidence](raw.json.gz) · [Independent audit](summary.json)

## One history and its required caller change

The current [r12 replay](../GIT-SPG-PUBLICATION-CUTS-01/REPORT.md)
tested the two publication cuts using a local scalar edit with an
unchanged tracked dependency. This replay uses a single new cross-package
history on maintained SQLite and the independent loopback MCP client.
The Git parent tracks the original provider and caller packages. The
Toolchain seed also contains the separately published narrowed provider
at version 2. Every caller arm starts from copies of this seed and the
identical clean Git parent.

The provider's body is the scalar `return 43` in both releases. Its
provided Contract and implementation ID stay exact. Its selected public
guarantee narrows from [42,43] to [43,43]. The caller originally requires
the old public Contract and advertises [40,43]. Advancing just its
version and dependency pin returned `ValidationFailed` with
`unresolved call contract`; the workspace revision and request record
stayed unchanged. The successful edit selects the new dependency,
changes the exact required Contract in the local call, retires the old
caller implementation and selects a new public binding guaranteeing
[43,43]. The old interface declaration remains available as unbound
data. Each publication used ordinary verification.

~~~mermaid
flowchart LR
    P["One Git parent with provider 1 and caller 1"] --> S["One SQLite seed with provider 2 also available"]
    S --> A["Apply the same narrowed-caller edit"]
    A --> C["Publish caller 2 through ordinary commit"]
    C --> G["Explicit Git child records provider 2 and caller 2"]
    G --> I["Cold import from the selected Git child"]
    A -. "2 process cuts" .-> R["Verify durable restart projections"]
    C -. "5 process cuts" .-> R
    I -. "2 process cuts on one exact child" .-> R
~~~

The audit rehashed the raw Git commits, trees and included blobs, bound
the selected public interfaces to their recorded Contract rules, and
reconstructed the selected call triples from the package tables.
The provider implementation stayed exact. The caller implementation
and required Contract changed, and the verified and cold-imported
call edges matched that change. The common Git parent was
`d2ab4e92a22efd03055be6a4e13f0c335fc74306`.
All seven apply and commit arms retained that exact HEAD, index,
tree and tracked bytes through restart and ordinary retry.

## Observed process cuts

Every cut used a real daemon stop at an existing successful timing
marker, followed by SIGKILL and an actual lost response. Each case
reopened its own preserved SQLite state without the observer.

| Cut after completed stage | State at interruption | Observed recovery and retry |
| --- | --- | --- |
| Apply stages replacement state | Revision 0, no receipt | Retry stores revision 1 once |
| Apply persists replacement state | Revision 1 and exact receipt | Retry returns the stored reply |
| Commit writes package tables | Staged tables, no package metadata or journal | Restart removes staging; retry publishes |
| Commit writes package metadata | Complete staged package, no journal | Restart removes staging; retry publishes |
| Commit writes pending journal | Complete staging and journal, old catalog | Restart clears both; retry publishes a fresh exact snapshot |
| Commit publishes package | Export and journal present, old catalog | Restart installs the exact export in the catalog; commit retry returns `Conflict` |
| Commit persists state | Export, journal and new catalog present | Restart retains the exact subject and clears the journal; commit retry returns `Conflict` |
| Import stages replacement state | Caller snapshot absent from catalog | Lookup returns `MissingReference`; exact retry imports the nominated snapshot |
| Import persists replacement state | Caller snapshot present in catalog | Lookup succeeds; exact reimport returns the same snapshot |

The two completed commit cuts preserved the interrupted snapshot IDs
and all exported bytes. Each of the seven caller arms then made a
separate Git child and cold-imported its exact package bytes. The real
Git child remained external to the ordinary Toolchain lifecycle.
The audit required all children to have the same original parent,
provider 2 bytes, acknowledged edit and selected caller edge. Their
caller snapshots can differ because a new verification run can record
a different check time.

Only the child from the preregistered commit-persist arm was admitted
to both cold-import cuts. Its exact Git commit was
`ea83712d87dfa6c0c670b569b3e0ac5198a47446`, and the selected caller
snapshot was
`8b8f9b56f41f6a8e6549a96eabe0103741b47b4a25baf8822ad5199222d3a6e8`.
Both import arms recovered that exact caller subject with the same
provider 2 snapshot. A separate crossed control attempted to import
that caller with only provider 1 available and received
`MissingDependency`. The four altered-evidence controls were refused.

## Remaining criterion and route

| Surface | Result |
| --- | --- |
| RT-19 ordinary Workspace, ChangeSet and catalog | Observed apply, publication and import restart cuts on one prepared history |
| RT-20 required caller migration | Observed repin-only refusal, verified narrowed binding and exact imported caller edge |
| RT-22 Git and worktree authorization | Observed direct local Git state and external commit. Maintained MCP exposes no joint repository/worktree preparation for these inputs. |
| RT-23 coordinated mapping, ref and recovery | No maintained operation binds the exact expected Git parent, worktree generation, mapping revision and verified caller decision to one recoverable publication. The ordinary `commit_workspace` request with `expected_git_parent` returned `InvalidArguments`. Zero coordinated cuts observed. |

Criterion `c2` stays open for that missing operation, the other lineage
alternatives and unresolved conflicts. These process interruptions
cover the listed stage boundaries. They supply no observation inside
a Git transaction, during physical power loss or at a remote ref.
The [Stage 4 plan](../../../../PLAN.md#45-end-to-end-semantic-merge-and-synchronized-commit-lifecycle)
and [ADR-014](../../../../draft/adr/014-git-semantic-merge.md) retain the
implementation and benchmark deferral.

## Reproduction

Use the pinned source, Linux x86-64 and the same prepared daemon as r12,
whose SHA-256 is
`70823ae56b6038707a768520efd091b3ef590924517001aed16266ee63f169d8`.
The runner verifies exact server, library and build tree identities
between the pinned source and the prepared daemon's source. It builds
the pinned RT-19 timing observer and records its digest. The host used
Python 3.12.14, Git 2.56.1, Boogie 3.5.5.0, .NET 8.0.428 and Z3 4.13.3.
Keep the ordinary verifier environment available.

~~~sh
study=research/toolchain-and-collaboration/RT-24/NARROWED-CONTRACT-RECOVERY-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" --server "$LLMLANG_SERVER" \
  --scratch "$out/run" --output "$out/narrowed.json.gz"
python3 -B "$study/audit.py" "$out/narrowed.json.gz"
python3 -B "$study/audit.py" "$study/raw.json.gz" | cmp "$study/summary.json" -
~~~

Fresh verification can change exact snapshot and Git IDs. The audit
checks all joins against the identities captured within the same run.
Mermaid rendering was outside the local checks.
