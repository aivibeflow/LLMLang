# RT-00 evidence boundaries of three completed Stage 7 criteria

- **Registry study** `corpus-claim-evidence`, criteria c3 and c4.
- **Experiment** RT00-STAGE7-AUTHORING-BOUNDARIES-01.
- **Baseline** `4f0908b796ada99484305135f31e53498825a714`.
- **Evidence** Archived ordinary native workflow, local model and Git receipts, independent reconstructions and read-only current catalog discovery.
- **Decision status** No implementation, gate, approval or rollout policy changed.

## Question and method

The Stage 7 criteria below were completed under explicit historical
scopes. A local review clone, independent fixture oracle and
ordinary server verify different subjects. This review tests whether the
material claims still follow from the exactly linked evidence and locates
the ordinary API boundary separately. The [preregistered protocol](STAGE7-AUTHORING-BOUNDARIES-01/scope.md)
fixes the cohort and falsifiers. No historical workflow is presented as
a live participant outcome.

| Criterion and affected design boundary | Independent result | Evidence class, limit and falsifier |
| --- | --- | --- |
| `clean-authoring-and-review/c1` · As in [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md), separate successful authoring, required verification and built artifact observations. | Confirmed 13 archived implementation and review actions with three expected failures. Edition `0.1.0.0.0` refuses the export, and edition `2.5.8.1.1` stores the wrong body and verification identifies value 41, and that revision cannot commit. The repaired workflow commits and the reviewer observes 42. The runner asserts the same committed snapshot is imported and built by a separate daemon. | Historical ordinary Toolchain and native review. Only the published snapshot ID and named statuses survive in the ledger. It has no distinct reviewed ELF digest, full reviewer RPC response or independently retained native output. The exact matching assertions are in the pinned producer. A mismatched import would falsify same-subject review. No new clean build, approval identity or participant estimate. |
| `staged-release-rollback/c1` · A proof or successful native result does not authorize an external route change. [RT-16 validation evidence](../../security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) | Recompute all 1,533 candidate/input evaluations across six exact executions in the byte model. Matching evidence contexts use the required checks and declared 0–255 domain even when the execution stops at input 254. Only the complete wrapping candidate passes both obligations. The archived validator refuses all five receipt controls. Independently reconstruct the SQLite route transitions from the source guards. An exact local artifact canary is selected only after the native 42 result, and a separate injected 41 triggers restoration. | Independent finite model and archival SQLite receipt. The rollback event is fixture input. The earlier source witness of 41 belongs to another revision and provides no post-activation health measurement. An admitted altered subject or a reopened non-baseline value falsifies the local claim. No external service, healthy rollout, authentication or policy promotion established. |
| `isolated-collaboration/c2` · Historical exact local merge proof may inform [ADR-014](../../../draft/adr/014-git-semantic-merge.md) without qualifying production histories. | Recomputed mode, blob, tree, author and publisher commit identities from their serialized envelopes for all three cases. The first recovered commits and final commits match the archived fresh-clone heads. All three prior approvals bind a former parent and match neither the current head nor the newly intended target. Final values are (2,2), (3,1) and (2,0). | Independently reconstructed object content and archival multi-process Git observations. The capacity-rejected clean tree and the original textual conflict both require an amended proposal. The fixture actor names supply no authentication. A different head or reconstructed tree falsifies the named scope. No new Git publication or remote recovery check. |

~~~mermaid
flowchart LR
    A["Ordinary authoring at an exact revision"] --> V["Verifier and accepted package"]
    V --> N["Independent daemon and native result 42"]
    N --> L["Local canary and injected unhealthy event"]
    L --> B["Reopened baseline route"]
    G["Separate local Git fixture"] --> T["Reviewed tree and expected parent"]
    T --> H["Exact observed recovery head"]
~~~

The diagram shows the archive relationships. The live check in this
review is a separate read-only catalog request.

## Ordinary API and claim boundaries

The disposable daemon reports ten tool names. All six historical
Toolchain actions exercised directly in the authoring workflow remain
discoverable. The build input schema exposes `snapshot_id`. The
catalog does not advertise the explicitly queried rollout, rollback,
health or fixture publisher names. Those actions in the reviewed
studies were implemented in local SQLite or Git runners. Lookup of
a function reference is a separate resource read in the archived
workflow and is not counted as a seventh Toolchain tool. The
[catalog evidence](STAGE7-AUTHORING-BOUNDARIES-01/evidence.json)
preserves each input schema digest. This check establishes the
maintained daemon catalog and no broader deployment availability.

The original rollout procedure reads the current selected route
inside an immediate local transaction. A mismatched candidate,
failed initial health condition or stale expected route leaves that
selection intact. The driver supplies the actual native result before
activation and provides the later health event independently. A new
connection reads baseline only after the explicitly selected restore.
The archive's receipt controls independently exercise evidence
context in a small byte model. Neither model supplies a defended
claim for a real deployment environment. [Original workflow](../../language-design/RT-01/RT-01-CLEAN-WORKFLOW-AND-ROLLBACK.md)

The three checked criteria remain supported within their exact
wording. Recovering the historical binary or the original reviewer
response would allow a separate byte-level review claim. Recovering
objective live outcomes, authority and eligibility would require
a distinct approved study. Keep the wider corpus criteria open.
[Stage 7 registry](../registry/stage-7.json)

## Reproduction

Use CPython 3.12.14 with the maintained server executable and the
pinned verifier environment. The [runner](STAGE7-AUTHORING-BOUNDARIES-01/check.py)
reads immutable Git inputs and recreates ordinary Git object identities
without creating commits or modifying any ref. It constructs independent
byte outcomes without invoking the historical validation gate. Its
single observed current operation is ordinary catalog discovery on a
local temporary server. No current build or publication occurs.

~~~sh
study=research/research-management/RT-00/STAGE7-AUTHORING-BOUNDARIES-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" > "/tmp/stage7-boundaries-$seed.json" || exit 1
  cmp "$study/evidence.json" "/tmp/stage7-boundaries-$seed.json" || exit 1
done
~~~

Both seeds preserve the exact result ledger. The table and diagram
represent category and evidence scope. No latency metrics were measured.
Hosted Mermaid rendering and an independent human re-read remain pending.
