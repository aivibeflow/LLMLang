# Narrowed public contract on one Git and SPG recovery history

**Study** `snapshot-mapping-recovery/c2`, Stage 4. **Experiment**
`NARROWED-CONTRACT-RECOVERY-01`. **Baseline**
`cff071db40ba73fabcec20ce30dcfef644dc615f`, exact Draft #1098 head.
[Current r12](../GIT-SPG-PUBLICATION-CUTS-01/REPORT.md) tested a local
scalar edit with a separately tracked dependency. This protocol uses
one new cross-package history, with the exact same Git parent and one
required local caller migration. No runtime receipts are joined to r12.

## Frozen history and independent expectations

Use the pinned ordinary Toolchain and independent loopback HTTP MCP
client from RT-19. One completed SQLite catalog and Git repository seed
all arms. Author the scalar provider with a fixed implementation and
provided contract, returning 43, and one public interface. The public
guarantee narrows from [42,43] in provider version 1 to exactly 43 in
version 2. Version 2 does not carry the retired public contract.
Publish provider 1 and a caller 1 that calls its exact provider
implementation with the old required public Contract. The old
caller advertises the distinct interval [40,43], which keeps the old
required Contract out of its local declarations. The seed Git parent tracks the complete
provider 1 and caller 1 package directories, on clean HEAD/index/tree.
Prepublish provider 2 in the Toolchain catalog and retain its exact
bytes. The Git parent still tracks only provider 1 and caller 1.

Open one local caller workspace from caller 1 in the seed. The exact
target ChangeSet advances the caller binding version and dependency,
authors a caller that pins the narrowed guarantee, retires the old
implementation and old export binding, and selects a new public
interface with that exact guarantee. Its semantic result is still 43.
Its old direct edge must not survive as a selected caller route.
A control that only advances version and provider dependency retains
the old required Contract and must be refused without any acknowledged
revision or receipt. Use a separate disposable copy for the control.
The complete migration must verify and publish through the ordinary
commit. Preserve independent facts from the package tables and MCP
call graph. Expected exact scalar bodies and contracts are in
[fixture.json](fixture.json).

## Native cut roster and restart outcomes

Pause the disposable process at the existing successful timing marker
using the exact RT-19 timing observer, record raw persisted state and
files, then kill the daemon. Require an actual lost RPC response. Resume
the same store without the observer. Use one attempt per named cut,
90 seconds per RPC, 20 seconds to observe the stop, 30 seconds per
Git command. Record a diagnosed tooling failure before at most one
retry. No unobserved internal states are injected.

| Maintained completed timing marker | Exact state at stop | Expected restart and retry |
| --- | --- | --- |
| `apply_change_set/stage state` | Old revision, no receipt | Old revision; same request performs the edit once |
| `apply_change_set/persist state` | New revision and exact request receipt | New revision; same request returns stored reply |
| `commit_workspace/write package tables` | Staged SPG tables, metadata absent, journal absent | Staging removed; retry publishes |
| `commit_workspace/write package metadata` | Complete staged export, journal absent | Staging removed; retry publishes |
| `commit_workspace/write pending journal` | Complete staged export and journal; catalog still old | Staging and journal removed; retry publishes |
| `commit_workspace/publish package` | Export visible, journal present; catalog still old | Exact exported snapshot recovered; commit retry returns `Conflict` |
| `commit_workspace/persist state` | Export visible; both catalog and journal name the target | Same target retained, journal cleared; commit retry returns `Conflict` |
| `import_package/stage state` | Caller snapshot absent from fresh catalog with exact provider 2 | Target absent; retry imports the exact Git-selected package |
| `import_package/persist state` | Caller snapshot present in fresh catalog with exact provider 2 | Target stays present; exact reimport returns same subject |

The five commit arms use an identical acknowledged ChangeSet prefix.
The two apply arms reach the same exact edit after retry and can
ordinarily finish publication. At each pre/post-restart check Git
HEAD, index and tracked bytes must still select the original parent.
After each completed ordinary publication, an explicit external Git
commit records the exact provider 2 and caller 2 package bytes. A
fresh clone must recover that exact tree and both selected snapshots
through ordinary import, preserving the one narrowed call edge. A
fresh attempt importing the target caller with only provider 1 must
fail. The two import cuts fork the exact child, exact imported
provider and empty caller catalog derived from the preregistered
`commit_workspace/persist state` arm. Confirm these joins by full
object IDs, package inventories and unchanged package coordinates.
No contemporary exact identity is presumed from an older receipt.

Check physical staging, final export, pending record, catalog,
workspace revision and receipt independently of the response. The
audit must verify the complete roster, recompute the intended edge
and old/new Git association from package evidence, and refuse an
omitted cut, altered durable state and mismatched Git/SPG subjects.
Early ordinary retries may generate new verification history and
snapshot IDs. The two completed commit cuts must preserve exact
interrupted snapshot and bytes. Fresh valid imports must preserve
the nominated exact subject.

The RT-22 repository operation and RT-23 synchronized commit and
mapping generation have no supported shared route in the ordinary
schema under test. Record the implemented schema and those missing
rows explicitly. Git recording here is external and separate. No
prototype emulation of coordinated recovery, remote authorities,
power loss or wider lineage conflict is in scope. The accepted
[ADR-014](../../../../draft/adr/014-git-semantic-merge.md) and implementation
deferral continue to apply.
