# Verified caller revisions at the ordinary Toolchain commit boundary

- **Registry study** `verified-caller-migration/c4`
- **Experiment** RT-20 / PLAN §7.7 / `ORDINARY-CALLER-REVISION-COMMIT-01`
- **Status** Scenario completed, criterion remains open
- **Outcome** Supported within scope
- **Evidence type** Executable Toolchain and Git observations
- **Baseline** `d2f666da4f4bb7cb84c3a8be6277c52367cf7df6`
- **Updated** 2026-12-20
- **Decision and normative status** Exploratory, no decision requested

## Research question

Does the normal Toolchain commit path distinguish a once-verified caller revision from a later candidate whose typed call names an incompatible provider? Can a separately verified candidate at the same numeric revision in a sibling workspace still publish? A previously checked report is useful for author feedback. Publication must bind its evidence to the correct subject when later workspace edits change the caller or the required contract.

The experiment's [protocol](ORDINARY-CALLER-REVISION-COMMIT-01/protocol.json) and [canonical fixture bodies](ORDINARY-CALLER-REVISION-COMMIT-01/bodies.json) were preregistered at `15efe0fc`. It would be falsified by a malformed plan field changing state, a stale revision committing, an incompatible current revision publishing, mismatched source or graph identities, or refusal of the independently valid sibling.

| Criterion | What ran | Evidence | Remaining scope |
| --- | --- | --- | --- |
| c4 · Exercise the complete Toolchain Server workflow in a disposable repository. Reject incomplete plans before mutation and block omitted actions, unexpected edits, stale evidence and candidate substitution before committing. | Exercised strict request decoding, stale revision checking and current-revision reverification in the actual supported tools, with three ordinary refusals and a separately verified sibling per fixture. | [Fixture 37](ORDINARY-CALLER-REVISION-COMMIT-01/evidence-37.json), [fixture 91](ORDINARY-CALLER-REVISION-COMMIT-01/evidence-91.json) and [independent audit](ORDINARY-CALLER-REVISION-COMMIT-01/audit.json). | A public Change Impact Plan (CIP) input, omitted-action enforcement and approval-bound Git publication still need an integrated maintained route. |

## Method

The two fixtures use an `I64` provider and a direct caller. For each fixture number \(n\), the base provider returns and promises \(n\). Candidate A returns and promises \(n+1\) and its caller names that exact provider and required contract. The substituted case keeps the \(n+1\) requirement and directs the caller to the original provider whose actual result and contract are \(n\). The positive sibling chooses another consistent pair returning and promising \(n+2\). These are ordinary typed `put_function`, `put_contract`, `bind`, `set_entry_point` and version operations.

The runner publishes the base normally and commits the complete export into a disposable local Git repository. It opens two workspaces on that snapshot and verifies A at revision 1 in the first workspace. An authorized later edit retargets the caller, producing revision 2 in the same workspace. On this changed workspace it first asks to commit the old revision, then asks to commit the current revision without running a preliminary verification on it. The second workspace independently verifies and publishes C at its own revision 1. The test then opens C's exact published snapshot, checks its selected caller, and explicitly records the returned package in a separate local Git commit.

```mermaid
flowchart LR
    A["Base snapshot in local Git and SQLite"] --> B["Workspace 1, revision 1: verify A"]
    B --> C["Workspace 1, revision 2: substitute older provider"]
    C --> D["Commit revision 1: StaleRevision"]
    C --> E["Commit revision 2: fresh provider-guarantee refusal"]
    A --> F["Workspace 2, revision 1: verify C"]
    F --> G["Reverify and publish exact SPG snapshot"]
    G --> H["Open snapshot and check external Git blobs"]
```

The diagram separates workspace revision from the caller substitute and shows the separate Git operation. The same number 1 names revisions in different workspaces. The ordinary API binds the workspace identifier and revision and performs verification on the current subject at commit. The entered typed bodies, the SPG edge and the verification report independently expose the caller, callee and required contract identities. The external Git commit is made by the fixture only after package publication, then compared independently against exported bytes and semantic rows.

## Results

| Observation | Both fixtures |
| --- | --- |
| Send `change_impact_plan: {"actions":[]}` along with a syntactically valid version edit | `InvalidArguments`, with the unknown property named, and the SQLite catalog unchanged |
| Commit the formerly verified revision 1 after a caller substitution | `StaleRevision` with current revision 2, and the SQLite catalog unchanged |
| Ask to commit the incompatible current revision 2 | `VerificationFailed` from a fresh `provider-guarantee`; the embedded report contains the substituted caller/callee/contract edge and confirms the original provider's actual outcome |
| Compare persisted reports after refusal | Revision 1 remains `VERIFIED`; revision 2 records `REJECTED`; workspace remains open at revision 2 |
| Publish the verified sibling | Admitted different source in a different workspace whose revision is also 1; opened the returned snapshot at revision 0 and recovered the exact selected caller and call edge |

All six refusal observations preserve the base package member digests and the Git HEAD, refs, index tree, tracked bytes and clean status. The negative run may legitimately add rejected verification evidence to the catalog. The two external sibling publications preserve all 47 returned package members per publication, including the Git-object bytes of the exact caller and provider bodies. The base and sibling together contribute 188 tracked member observations across both fixtures. The counts represent repeated deterministic checks, so a chart would add no information to the table.

## Comparison and limitations

The [action review publication boundary](RT-20-CIP-ACTION-REVIEW-AND-PUBLICATION-BOUNDARY.md) used a research adapter to reject incomplete action rosters and substituted exact Git candidates with fixture action receipts. The present experiment sends actual typed operations, verification and commit requests to the maintained server. The documented [workspace API](../../../draft/adr/015-toolchain-server-semantic-api.md) exposes an expected revision for apply, verify and commit. The recorded schema has neither a complete plan field nor a Git tree/branch input. A strict unknown-field check shows that this request is refused before its typed operation mutates state. It does not establish that the server received or validated a CIP.

The [guarded caller split](RT-20-VERIFIED-GUARDED-CALLER-SPLIT.md) covers separate guarded branches and native output. The [ordinary worktree mapping](../RT-24/RT-24-GIT-TRACKED-PACKAGE-RECOVERY.md) examines a retained caller binding under presentation and provider selection changes. Here the observation is the joint boundary between the already verified revision, a substantively changed candidate, re-verification under commit and exact sibling publication. Only a simple direct typed call was exercised. A valid but unexpected candidate can still be authorized and published through the workspace API when requested. There is no separately approved candidate tree or action roster in this profile. Completing c4 requires exercising a maintained Toolchain entry that checks a complete CIP before mutation, reconciles real action evidence for the exact candidate, and coordinates its Git publication against the approved tree.

## Reproduction

The server was built at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Its SHA-256 was `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. The tracked Rust server, library, and server build inputs matched the baseline, with a change limited to `draft/build/server/README.md`. Python 3.12.14 and Git 2.56.1 used the maintained verifier environment and helper scripts. The first runner attempt stopped at a Python template expansion error while checking the base. The correction preserves the exact declared canonical text and substitutes only the two caller identity placeholders. Git commit IDs and export history bytes can vary across fresh executions, so the independent audit checks within each archived fixture. Mermaid source was reviewed against the runner; rendered output was unverified.

```sh
study=research/toolchain-and-collaboration/RT-20/ORDINARY-CALLER-REVISION-COMMIT-01
python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" --fixture 37 --output "$study/evidence-37.json"
python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" --fixture 91 --output "$study/evidence-91.json"
python3 -B "$study/audit.py"
```
