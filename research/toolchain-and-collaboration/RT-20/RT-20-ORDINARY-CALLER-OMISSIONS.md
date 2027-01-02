# Ordinary caller migration with single omitted operations

**Study** `verified-caller-migration/c4` · **Experiment** `ORDINARY-CALLER-OMISSIONS-01` · **Baseline** `526c21d5f04f326be34cda3009377d90fd5528e0` · **Updated** 2026-12-20

**Status** Scoped experiment completed. The wider criterion remains open.
**Evidence** Actual Toolchain requests, SQLite state, exported SPG and independent Git reads · **Decision** Exploratory.

## Question

Which missing operations in a direct-caller migration become ordinary
Toolchain failures? Can the remaining operations describe a valid
package whose selected entry point or public interface differs from the
complete requested change? These are separate selections. The entry
point is the chosen root for running the package. A public binding names
the implementation exposed through an interface. Both may point to
the same caller, or to two callers whose call obligations separately
verify. [Preregistration](ORDINARY-CALLER-OMISSIONS-01/protocol.json) at
`a181fc94a19c3ee3b1e239b3bad0cb75a2c5b121`.

The [earlier revision replay](RT-20-ORDINARY-CALLER-REVISION-COMMIT.md)
substitutes an incompatible provider for a previously verified caller
and verifies an independently valid sibling. The
[on-demand receiver replay](RT-20-ON-DEMAND-EFFECT-RECOVERY.md) tests a
dependency-only edit and the compatible repair. The current comparison
holds one direct caller shape fixed and removes each operation in
turn. It tests which differences can remain once the retained caller
and the revised one each have a valid exact contract.

## Design

Two base packages have the same shape and distinct provider constants,
37 and 91. Their complete migrations request 38 and 92 respectively.
Each complete change set uses the existing typed version, contract,
provider, caller, interface, bind and entry point operations in that
order. Every single-omission candidate and the complete reference has
an independently opened workspace in its own fresh SQLite catalog
using the same published base. The experiment submits ordinary
authorized requests to the maintained loopback API.

For each applied edit, the harness first tests stale revision 0, then
checks revision 1 using the normal verifier and commit operations.
Every ambiguous selection is read back through the ordinary workspace
interface. After an accepted Toolchain publication, the fixture
explicitly records its returned physical export in a separate local Git
commit. A Git object read independently rejoins each public interface,
binding, selected entry, provider body and required result rule with the
semantic observations. For the refused cases the read checks saved
catalog bytes, exported files and Git state. Package coordinates and
artifact paths are isolated per scenario.

~~~mermaid
flowchart LR
    B["Same verified base per cohort"] --> A["Complete list or one omitted action"]
    A --> C{"Ordinary apply"}
    C -->|Missing typed producer| D["Atomic MissingReference"]
    C -->|Applied| V["Stale control and verify revision 1"]
    V -->|Original coordinate already used| F["Commit Conflict"]
    V -->|New coordinate and valid obligations| P["Publish exact SPG package"]
    P --> G["Separate Git commit and independent object reads"]
    G --> S["Compare entry point and public binding"]
~~~

The four unresolved producers are the declared contract, new provider,
new caller and new interface. The verifier reads concrete selected
providers and exact required contracts for both graph edges in every
applied revision. The independent [audit](ORDINARY-CALLER-OMISSIONS-01/audit.py)
reconstructs the body and result rule from the pinned canonical source,
checks exact binding and entry identities, and derives the paired
outcomes from the archives without importing the runner.

## Results

| Change set | Apply, both cohorts | Current revision 1 commit | Selected entry and public implementation |
| --- | --- | --- | --- |
| Complete | Accepted | Published with `VERIFIED` | New entry, new public binding |
| Omit contract, provider, caller or interface | `MissingReference` for each | Unreached | Base retained |
| Omit version | Accepted | `Conflict` after explicit verification of the candidate | Original coordinate still names the base snapshot |
| Omit bind | Accepted | Published with `VERIFIED` | New entry, old public binding |
| Omit entry selection | Accepted | Published with `VERIFIED` | Old entry, new public binding |

The four producer omissions each fail after the version edit was
already offered in the same ordered operation list. All eight
refusals left the saved logical SQLite catalog, package destination and Git
state unchanged. The two version omissions verify the exact new
caller at revision 1, then the commit gate refuses the already
occupied `1.0.0` coordinate. That refusal leaves the current
candidate open with its prior verification report and creates no
package export. All eight stale revision-0 commit requests refuse.

The complete and two selection-omission variants share the same
old and new typed graph edges within each cohort. The six accepted
exports have matching ordinary and independent physical Git source
observations across 282 member reads. Each cohort's three reports
cover distinct snapshot identities and Git trees. Missing the bind
retains public provider result 37 or 91 while the entry calls the
new 38 or 92 provider. Missing the entry operation retains the old
entry result while the public interface selects the new result. These
are source and exact required-contract observations. Native execution
is outside this comparison. [Fixture 37](ORDINARY-CALLER-OMISSIONS-01/evidence-37.json)
· [Fixture 91](ORDINARY-CALLER-OMISSIONS-01/evidence-91.json)
· [Independent summary](ORDINARY-CALLER-OMISSIONS-01/summary.json).

The results separate ordinary typed dependency validation, coordinate
uniqueness, proof of the current candidate and satisfaction of the
author's complete selection intent. An orchestration policy can record
the exact planned entry and binding actions and compare them with
the exact published graph and Git tree. The
[research action review adapter](RT-20-CIP-ACTION-REVIEW-AND-PUBLICATION-BOUNDARY.md)
previously studied such an explicit action-evidence roster. The
maintained full Change Impact Plan input, integrated authorization
and coordinated Git commit remain the missing c4 route. This scope
adds executable evidence for omissions within the ordinary profile.
[ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md)
· [PLAN §7.7](../../../PLAN.md#77-llm-patch-planning-caller-migration-hash-propagation-and-verified-commit-rt-20).

## Reproduction

Use the pinned maintained server built at
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14,
Git 2.56.1 and the existing ordinary verifier environment on Linux
x86-64. The copied SQLite state is disposable and only the local
fixture process writes Git. An initial harness attempt assumed a
single identifier in an exported binding row. The corrected observer
joins on the actual composite binding fields and compares the public
interface and implementation against the Toolchain view. Archive
counts use only the final two complete fixture runs.

~~~sh
study=research/toolchain-and-collaboration/RT-20/ORDINARY-CALLER-OMISSIONS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" \
    --server "$LLMLANG_SERVER_RESEARCH" --fixture "$seed" --output "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json" | cmp - "$study/summary.json"
python3 -B "$study/audit.py" | cmp - "$study/summary.json"
~~~

The archive preserves exact physical member hashes within each
replay. Fresh Git commit and artifact histories can have different
identities. The categorical table expresses the complete finite
roster. A timing comparison was outside the preregistration.
