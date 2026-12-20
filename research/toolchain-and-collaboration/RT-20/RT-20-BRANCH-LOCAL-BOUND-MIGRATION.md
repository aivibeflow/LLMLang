# Branch-local bound caller migration with two exact targets

**Study** `verified-caller-migration/c3` · **Experiment** `BRANCH-LOCAL-BOUND-MIGRATION-01`
**Baseline** `ef8dd373c13216569ab910e8aab776897324e63c` · **Updated** 2026-12-20
**Status** Complete for the closed two-branch scope. The wider criterion remains open.
**Evidence** Actual Toolchain, exported SPG and native observations · **Decision** Exploratory.

## Question and setup

When one caller can invoke different bound methods in two runtime
branches, which identities change after the first method is rebound
and the second implementation is retained? A bound method is a local
callable value combining a receiver with its selected operation.
The caller here creates and invokes that value inside each branch.
The question separates caller body identity, selected callee identity,
the versioned interface and the evidence needed for each call. This
distinction matters when calculating which caller evidence applies
after a dependency edit.
The [protocol](BRANCH-LOCAL-BOUND-MIGRATION-01/protocol.json)
and [canonical bodies](BRANCH-LOCAL-BOUND-MIGRATION-01/bodies.json)
appear with the results at `8f7fe567`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not
verify the reported earlier `06924acd0c07e4fe029b6553b3c0a257453a9d29`.

The [guarded split](RT-20-VERIFIED-GUARDED-CALLER-SPLIT.md) checks
Boolean selection between direct callees. The
[bound receiver rebind](RT-20-BOUND-RECEIVER-EFFECT-MIGRATION.md) and
[on-demand repair](RT-20-ON-DEMAND-EFFECT-RECOVERY.md) each observe
one selected bound operation with a scheduling change. The new test
keeps two operations reachable in one caller. Selection is governed
by the sign of an input. The exact record starts at 5. The left
method adds 2 in the original provider and 18 after the rebind.
The right method adds 12 in both releases. Both method interfaces
retain the same required and provided empty contract.

The ordinary provider creates and binds two shared methods in
version 1. Version 2 rebinds only the left method and reuses the
same record identity and right implementation. Two ordinary
consumer snapshots pin their corresponding provider versions and
use the same scoped chooser source. Both open beside a separate
control that repins the existing old chooser through an ordinary
workspace edit. That control reaches an admitted edit and its graph
is read without publishing it. A second control places the selection
inside a value expression and calls the joined method outside the
branch. Its refused workspace and graph are compared before and
after. This separates the admitted branch-local form from the wider
indirect callable value boundary.

~~~mermaid
flowchart LR
    I["Signed selector and exact record"] --> S{"Selector less than zero"}
    S -->|Yes| L["Local bound call to left method"]
    S -->|No| R["Local bound call to right method"]
    L --> A["New left callee in version 2"]
    R --> B["Same right callee in version 2"]
    A --> C["New left compatibility subject"]
    B --> D["New right compatibility subject with new version pin"]
~~~

The source closes the two syntactic sites for this fixture. The
record graph exposes their selected implementations and contract
references but does not classify general variables carrying arbitrary
callable values. The [reverse inventory comparison](RT-20-REVERSE-COVERAGE-BY-CALL-KIND-2026-11-25.md)
keeps these coverage boundaries separate.

## Exact identity and execution results

| Observable | Provider 1 | Provider 2 | Independently checked relation |
| --- | --- | --- | --- |
| Chooser canonical source and scoped `ImplHash` | Original | Same | Recompute the implementation digest from source, typed signature, provided contract and Linux target scope |
| Left selected provider | Original method, observed result 7 | Revised method, observed result 23 | Implementation changed under the same public interface identity |
| Right selected provider | Original method, observed result 17 | Same method and result 17 | Implementation and public interface identities stayed equal |
| Binding versions selected at both call sites | 1 | 2 | Recompute both version identities and exact selected binding roster digests |
| Required and provided function contract | Shared empty contract | Same | Recompute exact canonical contract identity |
| Compatibility subjects | Two | Two | Both context and obligation hashes change, including the unchanged right implementation |

The [audit](BRANCH-LOCAL-BOUND-MIGRATION-01/audit.py) independently
rebuilds the two provider implementation identities, canonical
interface and contract identities, selected structure binding
material, caller implementation identity and each compatibility
context and obligation hash from exported rows. The compact binding
context includes the selected provider version, exact interface and
contract, the native compilation target and actual binding scope.
Consequently a stable right callee still has a different compatibility
context after selecting the new provider version. The ordinary
dependency-only edit advances revision 0 to 1 and produces the
same two selected edges as the separately published new consumer.
The retained original snapshot is reread after the newer
publication and its data match exactly.

The value-join control returns `ValidationFailed` with
`call_bound requires a local bound method value`. Workspace revision
0 and its graph are unchanged. This is a boundary of the maintained
bound-method representation. The experiment therefore supports two
exact branch-local calls in this finite fixture and keeps the general
checked-callable source form as a separate question.
[Implementation identity ADR](../../../draft/adr/020-immutable-objects-and-implhash-calls.md)
· [Checked callback source design](../../../draft/adr/077-checked-callback-contract-syntax.md).

Two independent replays each build both selected versions at O0 and
O3 in fresh Linux x86-64 catalogs. A separately compiled
[C observer](BRANCH-LOCAL-BOUND-MIGRATION-01/observe.c) calls the exact
ordinary C export at `INT64_MIN`, −1, 0 and `INT64_MAX`. It reads the
two distinct left values at the negative points and the unchanged 17
at the other two. Eight actual builds yield 32 native calls across
16 distinct version, optimization and input combinations. The two
consumer workspace reports are `NO_OBLIGATIONS` and the emitted
artifacts are `unchecked`. Each compatibility row is present
without a call-specific verification run. Native execution checks
the four fixed inputs and the audit checks the exact obligation
subjects. Discharged call compatibility, arbitrary target discovery
and complete c3 action coverage remain open. The categorical
comparison does not require a timing chart.
[Seed 37](BRANCH-LOCAL-BOUND-MIGRATION-01/evidence-37.json)
· [Seed 91](BRANCH-LOCAL-BOUND-MIGRATION-01/evidence-91.json)
· [Audit summary](BRANCH-LOCAL-BOUND-MIGRATION-01/summary.json).

## Reproduction

Use the exact ordinary Toolchain built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14,
Rust 1.85.1, GCC 14.2.0 and the existing local Toolchain
environment. The initial C build setup lacked an explicit native C
export declaration. The final runner adds the ordinary System V
export on the same chooser, then uses its generated header. Only
the resulting two complete replays contribute counts. The independent
audit permits different ELF SHA-256 values on fresh temporary paths
and requires equal retained semantic rows, headers, native
observations and catalog dispositions.

~~~sh
study=research/toolchain-and-collaboration/RT-20/BRANCH-LOCAL-BOUND-MIGRATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" \
    --output "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json" | cmp - "$study/summary.json"
python3 -B "$study/audit.py" | cmp - "$study/summary.json"
~~~

No language or gate implementation changed. The diagram was
checked against the archived route and structural controls.
