# ISSUER-PUBLICATION-01 — Review inside package publication

**Registry** [conditional-proof-authority, c2](../../../research-management/registry/stage-2.json).
**Status** Prospective. Development base
`d26922b2a11b13039fdb24aea7680a46f2620b4d`. Use the exact confirmed
shared protocol commit as the measurement revision.

## Question and boundary

Does a successful scalar verdict stay distinguishable from transitive
authorization and actual package publication when one exact leaf issuer
withdraws? The [previous ledger](../LOCAL-CLAIM-LEDGER-01/REPORT.md)
made claims only after publication. This trial uses the optional [server
consumer](../../../../draft/src/server/issuer_admission.rs) during
`commit_workspace` and again in `build_package`. The signed review is
additional to the ordinary verifier. It remains a candidate owner policy
under [ADR-031](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/031-llmlang-server-mcp-package-authoring.md),
[ADR-069](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/069-package-verification-run-history.md),
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
No normative change or independently checked scalar theorem is inferred.

~~~mermaid
sequenceDiagram
    participant M as MCP caller
    participant S as Server
    participant D as Owner database
    M->>S: Verify revision
    S-->>M: Local verdict and exact subject
    M->>D: Submit independently signed votes
    M->>S: Commit same revision
    S->>S: Verify and derive subject again
    S->>D: Begin immediate transaction and verify votes
    alt Closed and no objection
        S->>S: Publish package and save report
    else Inactive or incomplete
        S->>S: Refuse before publication
    end
    S->>D: Release reservation
    M->>D: Withdraw issuer
    M->>S: Build committed snapshot
    S->>D: Recheck original quorum under reservation
~~~

The owner serializes ballot and withdrawal writes with the server's
admission decision. A historical receipt cannot substitute for a current
quorum. On build, signatures added after publication cannot repair an
insufficient original quorum. This trial measures ordered operations,
not simultaneous writers or journal recovery. The development test also
checks refusal while another writer holds the reservation.

## Frozen subjects and comparisons

Use [cases.json](cases.json) and [run.py](run.py) once. Four new private
JSON stores cross quorum one or two with same-process or restarted commits.
Use fresh ephemeral keys A, B and C ordered by raw public bytes per store.
They simulate local issuers. Never serialize the private keys. For each
subject verify once without votes, submit two signatures per role, verify
again and then attempt commit. A and C endorse only the leaf body returning
61 in single, dependent and pending. All other roles use B and C. Signatures
cover a policy instance, exact workspace revision, source and obligations
without historical runs, query digest, toolchain digest and individual role.

| Order | Subject | Intervention | Expected commit |
| --- | --- | --- | --- |
| 1 | single | Direct caller of 61 | Both thresholds |
| 2 | dependent | Its middle implementation is the direct root | Both |
| 3 | control | Unrelated leaf returning 83 | Both |
| 4 | objected | B also objects to the first sorted role | Neither despite closure |
| 5 | stale | Change only the version after signed preview | Neither on revision 2 |
| 6 | pending | Withdraw A after signed preview | Threshold one only |

Build each admitted snapshot immediately. After withdrawal rebuild single,
dependent and control before and after another daemon restart. At quorum
one C keeps both affected packages eligible. At quorum two the two affected
builds must fail. The control must remain eligible and the catalog must
retain every published snapshot. Check the actual published directory
roster as well as the catalog. Successful builds retain the ordinary
unchecked classification. No deletion of historical packages is intended.

Require matching outcomes for each fresh and reused pair. Observe daemon
PIDs and actual generation hit and miss counts on commit. For unchanged
subjects require a miss after restart and hits without misses on reuse.
This compares generation caches only. Do not infer solver-result reuse.
Stale changes the source and is excluded from the generation contrast.

## Decision rule and independent check

Account for 4 stores, 24 subjects across stores, 48 previews, 132 signed
votes, 4 withdrawals, 24 commits and the contingent build roster (38 if
all predictions hold). Each store contributes six linked cases. No population
uncertainty or independent task rate is estimated. Preserve all refusals,
raw requests and replies, query bytes, server and solver fingerprints,
durations, tool versions, stderr and exit codes. Zero retries. Missing
tools, interruption or a failed audit leave affected outcomes inconclusive.
Unexpected grants, refusal of an eligible subject, stale approval, loss of a
local verdict or historical publication, a missed dependent, collateral
invalidation or a warm/cold discrepancy falsify the corresponding prediction.
Investigate disagreements separately from checker failures. Do not change
the criteria after collection.

[The checker](audit.py) imports no producer or owner modules. It derives
expected chains, obligations and signer assignments from the frozen operations,
checks signed bytes, current query hashes, published run IDs and toolchain
bindings, compares ordered observations with a separate decision table and
pairs both modes. Require detection of omission, duplication, changed
eligibility, stale revision, wrong role, wrong claim and wrong withdrawal.
The auditor shares Python and cryptography and trusts local capture, the
server's verifier and the OS. An artifact digest records that a file was
read. It does not prove behavior. Dependencies here are exact in-package
calls, not arbitrary imports. Retain broader production and artifact-policy
gaps explicitly.

## Commands after publication only

Use clean Linux x86-64 with Rust 1.85.1 on PATH, Boogie 3.5.5 on .NET 8,
Z3 4.13.3, Python 3.11+ with cryptography 50.0.0, a C compiler and local
SQLite. Set absolute BOOGIE and Z3 paths. Use an empty external target
and the confirmed full PROTOCOL_SHA. The existing wrapper captures actual
Boogie input and delegates to the chosen executable. Record outer timings
and statuses separately. Reserve 2400 seconds for compilation, 3600 for
collection and 180 for checking. No paid runner or third-party authority.

~~~sh
set -eu
study=research/formal-verification/RT-36/ISSUER-PUBLICATION-01
out=$(mktemp -d)
test "$(git rev-parse HEAD)" = "$PROTOCOL_SHA"
test -z "$(git status --porcelain)"
unset LLMLANG_FIXED_TOOLCHAIN_CACHE
export PYTHONHASHSEED=91 CARGO_TARGET_DIR="$out/build" CARGO_PROFILE_DEV_DEBUG=0
sha256sum -c "$study/inputs.sha256"
timeout 2400 cargo build --locked --manifest-path draft/build/server/Cargo.toml --features issuer-admission --bin llmlang-server -j2 2>"$out/build.stderr"
export SERVER="$CARGO_TARGET_DIR/debug/llmlang-server"
timeout 3600 python3 -B "$study/run.py" "$PROTOCOL_SHA" "$out/raw.json" 2>"$out/run.stderr"
timeout 180 python3 -B "$study/audit.py" "$PROTOCOL_SHA" "$out/raw.json" >"$out/counts.json" 2>"$out/audit.stderr"
~~~

Count rows give quorum, operation, success and frequency. The source
commit and [manifest](inputs.sha256) freeze all inputs separately from
mutable research indexes. Development tests used distinct scalar values,
including a version change, a two-edge cold commit, signature corruption,
a busy owner database and post-restart build refusal. None are observations
in this trial.
