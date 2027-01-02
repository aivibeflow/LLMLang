# RT-35 guarded publication under competing provider edits

Prospective GUARDED-PUBLICATION-01, [provider-selection-races c2](../../../research-management/registry/stage-6.json).
Source base `e8cee7577d5d363c3b9344a3100f2b22635667fd`. No registered
observations yet. The criterion stays open. No new language rule. Before first publication, integration preserved the previously published event-inventory and obligation-review options in the shared commit dispatcher. The file pins reflect the combined source; the frozen experiment and outcomes are unchanged. No registered measurement has run.

## Question and boundary

Can an ordinary commit consume a provider choice, re-resolve the target
at the expected revision, enforce a requested restriction, and publish
only the verified selection while another client edits the contract?
The [previous writes](../CONCURRENT-WRITES-01/REPORT.md) compared client
policies and explicit writes. No server publication operation checked
the choice. The [optional guard](../../../../draft/src/server/provider_selection.rs)
now checks the original snapshot, qualified operation, original implementation
and public contract, proposed interface and public contract, target and
signature while holding the same exclusive server borrow as commit.
[Tool documentation](../../../../draft/build/server/README.md#guarding-a-provider-at-publication)
describes the request and receipt.

[ADR-020](../../../../draft/adr/020-immutable-objects-and-implhash-calls.md)
requires immutable pins. [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md)
gives priority to exact bindings, then one-axis bindings, then fallback.
[ADR-031](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/031-llmlang-server-mcp-package-authoring.md)
requires explicit authored changes and verification of that revision.
The guard restricts publication. It cannot insert or rewrite a binding.
Candidate-only promotion of a lower row therefore needs explicit author
direction. This protocol separates the attempt without promotion from
the attempt after that authorized edit.

```mermaid
sequenceDiagram
    participant A as Publisher
    participant S as Server
    participant B as Editor
    A->>S: Discover original target and inspect active draft
    par Guarded publication
        A->>S: Commit expected revision with selection guard
    and Replace contract
        B->>S: Edit expected revision and all selected rows
    end
    A->>S: Inspect resulting workspace and catalog
    A->>S: Build published snapshot on success
```

The diagram shows the barrier schedule. Serial controls impose both
orders. A retained branch commits in a separate workspace. Overlap is
measured at the clients, without claiming simultaneous daemon execution.

## Frozen cases

Use [the original fixture](../PROVIDER-REVISION-BINDING-01/check.py).
Version 1 exports provider_revision.get, a nullary I32 operation with
minimum 40, fallback 41 and architecture 42. Cache its Linux x86-64 winner.
Open a new draft per cell and assign distinct versions starting at 10.
Rows below are in fallback, x86-64, Linux order.

| Table | Minimum | Rows | Fresh target | Unpromoted candidate |
|---|---:|---|---|---|
| shadow | 42 | 42, 46 | 46 | conflict |
| tie | 42 | 46, 42, 43 | ambiguous | ambiguous |
| weak | 43 | 46, 42 | incompatible 42 | incompatible 42 |

For each table test fresh, candidate and retained. Retained uses a new
version starting at 100 on a separate version 1 branch and must return
42 under the original contract. A fourth arm applies an explicit exact
42 with an absence precondition before candidate commit. It may publish
on shadow and tie. It must fail on weak. An exact override does not
resolve the original tie retroactively. For every arm run publish-first,
edit-first and barrier. The competing edit raises the minimum to 44 and
sets fallback and architecture to 46, Linux to 44 if present, and the
explicit exact row to 46 if present. This gives 36 cells per store and
108 across memory, JSON and SQLite. Version labels distinguish inspected
snapshots. No dependency activation or distributed transaction is tested.

## Decision and falsifiers

The [independent reader](assess.py) uses the previously published
[SPG scanner](../CONCURRENT-WRITES-01/verify.py), separate from the
[collector](run.py). It reconstructs requests and compares every literal
and predicate, version, row, interface, target rank and public refinement.
Require the exact declared matrix. A winning active edit must make the
old commit stale. A successful same-workspace publication prevents the
edit. A refused selection may leave the editor free to succeed. Retained
must allow both branches. Require actual interval overlap on every barrier,
the expected ambiguity, conflict, StaleRevision or VerificationFailed with
REJECTED as appropriate, and no catalog additions on refusal. UNKNOWN,
missing evidence and nonoverlap fail qualification. For each success
require matching catalog, published graph, discovery, selected axes,
receipt hashes, verified public obligations and actual C export result.
A different active winner, silent fallback, substituted identity or wrong
native value refutes the guarded route. Preserve failures separately.
Report diagnostics by policy, history, schedule and store. No frequency
or timing inference from this finite matrix. Image hashes are collector
observations. The checker does not recompile code or prove arbitrary
contract implications.

## Publication and reproduction

Only after independent publication confirmation record the clean protocol
SHA and tree. Pin the entire checkout plus [these hashes](inputs.sha256).
Use Linux x86-64, Rust and Cargo 1.85.1, Python 3.12.16, Boogie 3.5.5
on .NET 8.0.22, Z3 4.13.3. Set PATH, BOOGIE and Z3 to these tools, an
offline Cargo cache and an isolated CARGO_TARGET_DIR. Use a new OUT.
One build, three serial stores with independent HTTP sessions, at most
560 recorded tool calls and 36 C builds per store. Limit each request
to 160 seconds, barrier to 15 seconds and each store to 1800 seconds.
Stop on failure, retain all partial files and console output, no retry.

```bash
set -eu
D=research/semantic-representation/RT-35/GUARDED-PUBLICATION-01
sha256sum -c "$D/inputs.sha256"
mkdir "$OUT"
CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo build --offline --locked -j 3 --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
exe="$CARGO_TARGET_DIR/debug/llmlang-server"
sha256sum "$exe"
for store in memory json sqlite; do
  timeout 1800 python3 -B "$D/run.py" "$exe" "$store" "$OUT/$store.json.gz"
done
python3 -B "$D/assess.py" "$OUT/memory.json.gz" "$OUT/json.json.gz" "$OUT/sqlite.json.gz" > "$OUT/summary.json"
```

## Development only

[HTTP regression](../../../../draft/build/server/tests/provider_selection_target.py)
tested all modes and malformed or stale guards with values 8 and 9.
[Development checks](development.py) exercised seven histories with
different contracts and rows, including success, ambiguity, rejection,
an obsolete commit and an explicit override. Five corruptions of the
[development receipt](development.json.gz) were detected. The local
development binary had SHA-256
`6d03eacd8216b94f7b21a8f955fe49afd680ed433bfcc838d6519777cad2f6ae`.
Replay just the archived development receipt from this directory.

```bash
python3 -B -c 'import gzip,json,development; development.controls(json.load(gzip.open("development.json.gz")))'
```
