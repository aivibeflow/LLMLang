# RT-35 published provider races and native consumers

**provider-selection-races/c2 · RT35-PUBLISHED-RACES-01 · 2026-12-25.** Partial executable evidence. No design decision. The [registry](../../../research-management/registry/stage-6.json) keeps c1's earlier finite and SQLite evidence unchanged. For c2 we interleaved selection, contract edits and binding under each [research policy](../RT-35-PROVIDER-POLICY-ADAPTER.md) and compared against exhaustive resolution on each active revision. [ADR-020](../../../../draft/adr/020-immutable-objects-and-implhash-calls.md) distinguishes qualified interfaces from exact implementation and contract pins.

**A cached choice can survive verification after losing priority.** On v4 the current x86-64 row returned 43. An explicit exact binding of the still-compatible fallback returned 41 through a separately published application. Both passed checked publication. The server checked the newly authored table. It did not certify that its author had followed the earlier ranking.

## Published comparisons

Two ordinary clients shared a disposable local store. The reader cached v1 score from a pinned application. The writer edited four separate v1 drafts and published versions 2–5. The same application moved through those pins in order. Each decision opened the chosen published provider, wrote a new exact row and faced a second edit to the version label before commit. Retained branches always started at v1. The other branches started at the named successor. The [previous dependency test](../LOCAL-DISCOVERY-DEPENDENCY-01/findings.md) kept the implementation fixed across contract changes. Here a different winner, an absent eligible candidate and a tie all reach actual authoring or explicit abstention.

Each number in a policy column is a **native consumer return** after a distinct provider publication. The active reference precedes the new exact row. The final reference includes it. Both amended runs gave the same [matrix and diagnostics](audit.txt).

| Provider and score lower bound | Exhaustive active winner and observed suggestion | Fresh | Retained | Candidate only |
| --- | --- | --- | --- | --- |
| v2 ≥41 | 41 | 41 | 41 | 41 |
| v3 ≥41 | equal architecture and OS priorities, score omitted | hold | 41 | 41 |
| v4 ≥41 | 43 | 43 | 41 | 41 |
| v5 ≥43 | 43 | 43 | 41 | hold |

The retained 41 used the original ≥40 interface throughout. The candidate client considered membership and the bound, ignoring priority. The v3 explicit choice resolved a tie by adding a more specific row. On v5 the cached implementation was both absent from score rows and too weak. A separate forced bind staged 41 but commit returned VerificationFailed with REJECTED and the row remained in the draft. Holds are client decisions. All five successful discovery calls matched the entire ordered reference including the same-signature alternate. On v3 only alternate remained, and the exported score build returned AmbiguousBinding naming both axes. Tied provider publication itself succeeded.

Per amended run, 209 tool calls included 28 errors. StaleRevision covered four old binds, four obsolete application queries and ten superseded commits. Four incorrect row expectations gave Conflict and four missing hashes gave ValidationFailed. Each provider draft remained identical across those three write refusals. The remaining two errors were the tied build and incompatible commit above. All ten submitted policy cells out of twelve published and ran. All ten consumer edges preserved the selected implementation and required public contract. No statistical extrapolation follows from repeated deterministic schedules.

## Independent check and limits

[verify.py](verify.py) reconstructs the ordered calls and expected requests from fixtures, reuses the [independent SPG scanner and schema checker](../LOCAL-DISCOVERY-DEPENDENCY-01/audit.py), and never invokes the producer. It checks active and published rows by version, qualified name, signature, both axes, literal and predicates. It joins each selected hash and public contract to a verified public refinement, checks the pinned consumer graph and compares the native return. The scanner validates every fixture row's compatibility before ranking. This oracle shares the stored SPGs and fixture with the producer. It does not independently recompile artifacts or prove general contract implication. Seven mutations per first-seed receipt test omission, duplication, wrong snapshot, revision, verdict, interface name and native result.

The ten live tools and nineteen change operations match maintained [dispatch](../../../../draft/src/server/lib.rs) and [schemas](../../../../draft/src/server/main.rs). Discovery is read-only. Its matches and cursor carry no write authority. [Bind](../../../../draft/src/server/changes.rs) checks the caller's expected row at an expected workspace revision. Commit checks that revision separately. **c2 remains open** because no maintained operation takes the discovery scope, qualified operation, target, candidate and contract identities plus a policy, resolves or refuses against the active revision and conditionally publishes that exact choice in one guarded operation. There were zero such calls. Reuse this matrix when that operation exists, especially v3 and v4, and require a documented refusal or refreshed choice before publication. Until then, clients requiring fresh priority should re-resolve and guard writes. This covers deterministic interleavings on one local Linux target, without network timing, other backends or automatic policy enforcement.

## Registration and reproduction

Source 45563ba0408379ec63b2430055c9bbe4d0b5189b on work-1098-provider-races-dec25. Remote branch reads confirmed [protocol](protocol.md) 8d67fd7efbb57a11dbe3d10be9415317000f207d and [runner](run.py) 5f69a15306a750b8c77c1f3dc28a6286e16cc295 before observation. [Initial 37](initial-37.json.gz) and [91](initial-91.json.gz) completed but lacked a provider C export. InvalidArguments prevented the tie check. Remote amendment 8a12c49bceb215efac2f0f88f9ed488146272837 preceded clean-worktree reruns [37](raw-37.json.gz) and [91](raw-91.json.gz). All four runs used 209 calls and ten native invocations each. The server was built once from unchanged draft sources with Rust/Cargo 1.85.1, Boogie 3.5.5 and Z3 4.13.3. Its SHA-256 was 5c21a78d87d34d4406019516a880c8c10c952f02ac57b234a0beb81aa93c3c51.

Run the first block from the amended freeze with a writable parent directory, or use the initial runner commit for the earlier pair. Snapshot IDs and temporary paths vary. Keep Git ancestry for the audit.

```sh
d=research/semantic-representation/RT-35/PUBLISHED-RACES-01
cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$d/run.py" --server draft/build/server/target/debug/llmlang-server --output "/tmp/race-$seed.json.gz" || exit 1
done
```

At the findings revision, audit the archived receipts.

```sh
d=research/semantic-representation/RT-35/PUBLISHED-RACES-01
python3 -B "$d/verify.py" | cmp - "$d/audit.txt"
```
