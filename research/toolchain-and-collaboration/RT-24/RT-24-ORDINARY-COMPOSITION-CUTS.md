# RT-24 interrupted Git and ordinary Toolchain sequencing

**Study** `snapshot-mapping-recovery/c2`. **Experiment** `ORDINARY-COMPOSITION-CUTS-01`. **Baseline** `bca03c57a5e3ea9eee960cc7916637c314990f41`. **Disposition** Partial. The [scope](ORDINARY-COMPOSITION-CUTS-01/scope.md) documents the composition comparisons published at `341e984f`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported advance registration at `04f17f99`.

## Question and mechanism

Does either ordering of a normal Git branch update and a normal persistent Toolchain import ensure that both namespaces already agree when the driver exits between the operations? This test uses the exact ordinary tracked exports from two history projections. **Body edit** changes the selected provider from 42 to 43 and preserves the original caller's implementation, callee and required contract. **Same-value recreation** removes the tracked payload in an intervening commit, then recreates the identical package and tree at a distinct Git commit. The second history tests whether the identities disagree at the history level even when the physical tree and semantic snapshot agree. [Tracked package histories](RT-24-GIT-TRACKED-PACKAGE-RECOVERY.md)

Git publishes the already prepared package by compare-and-swap, requiring the exact old commit. The ordinary Toolchain reads a prepared package by path with `import_package` and persists the immutable snapshot to SQLite. The test preloads the predecessor and uses a fresh disposable clone and catalog per ordering. The worker performs just the first effect and exits 74 with zero reply bytes after that interface returns. A separate parent captures Git's public ref and the SQLite state, sends `SIGKILL` to the ordinary daemon, restarts it on the same files, and repeats both checks. The worker exit and daemon kill are test-controlled process boundaries. The alternative historical coordinator uses a shared candidate outcome record and distinct internal interruption points. [Historical interruption matrix](RT-24-SNAPSHOT-MAPPING-RECOVERY.md) · [Ordinary catalog persistence](../RT-19/RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md)

```mermaid
flowchart LR
    A["Exact predecessor package and Git commit"] --> G["Git publishes target commit"]
    A --> T["Toolchain persists target snapshot"]
    G --> CG["Cut before ordinary target import"]
    T --> CT["Cut before branch update"]
    CG --> J["Restart and read ref plus catalog"]
    CT --> J
    J --> I["Select exact public Git commit and cold import its package"]
```

For a body edit the two paths expose different asymmetric states. For equal-value recreation the Toolchain snapshot was already present and only the exact Git history distinguishes the paths.

## Observations

| History and first operation | Git branch after restart | Ordinary catalog after restart | Target lookup |
| --- | --- | --- | --- |
| Body edit, Git first | Target commit | Predecessor only | `MissingReference` |
| Body edit, Toolchain first | Predecessor commit | Predecessor and target | Present |
| Same-value recreation, Git first | Target commit | Common snapshot | Present |
| Same-value recreation, Toolchain first | Predecessor commit | Common snapshot | Present |

Per seed, four worker exits and four separate daemon losses reached the prescribed states. All four branch and catalog observations were unchanged by restart. The body edit produces two actual asymmetric restart observations. In recreation the target and predecessor commit IDs differ despite an equal tree and snapshot, so a semantic snapshot lookup alone cannot identify the Git outcome.

The parent selected the actual public Git ref and reconstructed its exact tracked package. In the Toolchain-first case the first recovery selected the predecessor. A separately issued exact compare-and-swap then published the prepared target. Reopening the final branch twice gave the same import record and retained caller edge. Across the four cases each seed checked four imports per case for 16 imports and 752 exact Git payload blob comparisons, with 47 members per import. They all report `unchecked`. The retained producer fixture also refused a separate incompatible explicit retarget from 42 to 43. The [comparator](ORDINARY-COMPOSITION-CUTS-01/compare.py) rederives the asymmetries, counters and exact recovered identity from both raw ledgers. There are no latency measurements. [Summary](ORDINARY-COMPOSITION-CUTS-01/evidence.json)

## Interface boundary and reproduction

The ordinary public schema exposes only `path` for `import_package` and `workspace_id`, `expected_revision` and `run_process_cases` for `commit_workspace`. The source for import validates the package and writes the snapshot to the catalog. The tested Git ref transaction receives no Toolchain workspace, caller or lineage identity. The two ordinary components make persisted states observable under separate operations. Combining them still requires a shared operation contract that binds authority, exact input and mapping revision, worktree generation, Git parent and ref outcome. [Public Toolchain schema](../../../draft/src/server/main.rs) · [Import and catalog source](../../../draft/src/server/lib.rs)

The [runner](ORDINARY-COMPOSITION-CUTS-01/check.py) checks the exact package-producer and native-daemon helper files, historical inputs and prepared server executable. The server comes from revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. Its implementation files agree with the experiment baseline under the server and library source trees and Cargo lock. Run on Linux x86-64 with CPython 3.12.14, Git 2.56.1 and the prepared Boogie 3.5.5.0, .NET 8.0.419 and Z3 4.13.3 environment for scalar package generation. [Raw seed 37](ORDINARY-COMPOSITION-CUTS-01/replay-37.json) · [Raw seed 91](ORDINARY-COMPOSITION-CUTS-01/replay-91.json)

```sh
study=research/toolchain-and-collaboration/RT-24/ORDINARY-COMPOSITION-CUTS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

Criterion `c2` remains open. This exercise stops a local driver between two completed ordinary effects and abruptly restarts the daemon. It supplies exact negative evidence for treating those effects as one publication. The original criterion still needs the complete cohort and interruption matrix through a coordinated route with authorized lineage and caller decisions. Internal interruption of that route, cross-package authority, remote behavior and physical durability remain open. [Registry](../../research-management/registry/stage-4.json) · [ADR-014 decision and implementation boundary](../../../draft/adr/014-git-semantic-merge.md)
