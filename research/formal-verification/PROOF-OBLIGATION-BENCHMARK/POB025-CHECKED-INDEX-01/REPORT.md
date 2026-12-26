# POB025-CHECKED-INDEX-01 · Checked signed lookup at publication

The ordinary MCP route verified both correct implementations of
[POB-025](../cases/POB-025.json) and committed version 1 in each isolated
catalog. It refused the shifted implementation. All three outcomes match
the [published protocol](protocol.md). The [previous diagnostic
study](../POB025-NATIVE-INDEX-01/REPORT.md) had left all three unsupported.

This addresses two obligations for the exact closed ByteSlice profile.
[contract-corpus-routing](../../../research-management/registry/stage-1.json)
c3 stays open. The [40-case comparison](../C3-FULL-ROSTER-01/REPORT.md)
was not repeated. In particular [POB-006](../cases/POB-006.json) still
needs source-bound ownership evidence at the inner cleanup boundary.

## Observations

Each denominator counts distinct (length, request) pairs. The contract
admits one request at length one, two at length two and three at length
three. Length zero admits none. O1 checks the computed signed index
before redirection. O2 requires O1, the requested load address and the
packed result. Each row uses the [original body](../POB-025-TYPED-INDEX-WITNESSES-01/bodies.json).

| Body | O1 | O2 | verify_workspace | commit_workspace |
| --- | ---: | ---: | --- | --- |
| direct_reference | 6/6 | 6/6 | VERIFIED, two roles | version 1, snapshot 4be879de4b68… |
| direct_alternative | 6/6 | 6/6 | VERIFIED, two roles | version 1, snapshot 1f0d3e5e6587… |
| direct_shifted | 3/6 | 0/6 | UNSUPPORTED | VerificationFailed |

The [captured responses](raw/observations.jsonl) include SPG readback,
request and revision, implementation, full statement and snapshot
identities. For each success, body conformance and public refinement
share one six-row statement. The subjects begin with `10f859d9055c`
and `2c21b70f30e4` respectively for reference and alternative.
Both roles name `native-signed-byte-index/1` with `solver_check=false`.
Public refinement uses identical provided and public contracts.
A successful commit returns a snapshot without a second proof transcript.

~~~mermaid
flowchart TD
  R[Read back SPG and exact binding] --> Q[Reconstruct subject and expected rows]
  R --> V[Verify workspace at revision one]
  V --> P[Two checked roles per valid body]
  V --> F[Shifted body has only diagnostic evidence]
  P --> S[Two isolated snapshots]
  F --> B[Publication blocked]
  Q --> A[Independent receipt comparison]
  S --> A
  B --> A
~~~

For the alternative, subtracting the remaining distance from length
gives the request at every admitted pair. The shifted body reaches the
second guard with index equal to length on (1,0), (2,1) and (3,2).
It returns −2 without loading. On (2,0), (3,0) and (3,1) it loads the
next slot. Even equal bytes cannot repair the address or the result
because the high part increases by 256 and the low part varies by at
most 255. The server returned the same refusal report at commit.

The [independent checker](check.py) reconstructed each subject from
public data and compared the positive role records including their
`computed_in_range` dependency. It used the frozen request or successor
oracle. Each valid body covered 6 × 256 matching byte assignments. For
the shifted body all 3 × 256 redirected and 3 × 65,536 different-address
assignments failed the result comparison. These are arithmetic checks
on relevant byte values. The trial made three MCP verification requests
and three commit requests. It did not execute one native process per
array. The [control log](raw/controls.txt) records nine rejected receipt
mutations covering binary, revision, role, binding version, subject,
dependency, slot, verdict and commit. Controls were applied to the first
positive receipt. No preregistered falsifier fired.

## Provenance and cost

One attempt on a clean checkout of PR 1102 at
`2fcdcd2a06df4ab8da3253bfa56e143565fc5dff`, tree
`f52e2a7105608e68d0871a9d627807b1666ea649`.
Linux x86-64, Rust and Cargo 1.85.1, Python 3.12.16, GCC 14.2.0.
The [run record](raw/run.json) preserves exact arguments, environment
overrides, source IDs, wall times, Cargo fingerprints and stream hashes.
A fresh offline target used the [locked graph](raw/graph.txt). Both
server fingerprints have empty active features and rustflags. No
issuer-admission feature or development executable was used.

| Step | Wall seconds | Limit seconds | Exit | stdout | stderr |
| --- | ---: | ---: | ---: | --- | --- |
| Cargo build | 363.094 | 1799 | 0 | [empty](raw/build.stdout) | [seven warnings, gzip](raw/build.stderr.gz) |
| Registered capture | 6.123 | 180 | 0 | [JSONL](raw/observations.jsonl) | [empty](raw/probe.stderr) |
| Independent check | 0.197 | 60 | 0 | [controls](raw/controls.txt) | [empty](raw/check.stderr) |

Build preparation including identity checks took 363.792 seconds of
1,800. The lockfile SHA-256 was
`0836396db7325a4f0056ccebbc6c4a065b4af5f9d6f0b3fb9519ffa5b6734b6f`.
The server SHA-256 was
`aed3a7a98298c2d246ec2de730146155f1ea69b0b96b0ffee13a755f59bd4dc3`.

From the results checkout with the published commit in Git history,
audit the archived streams and pins without starting the server.

~~~sh
D=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-CHECKED-INDEX-01
python3 -B "$D/raw/audit.py"
~~~

For independent live reproduction use a clean checkout of the above
protocol commit, a populated offline Cargo registry and a fresh directory.

~~~sh
set -eu
D=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-CHECKED-INDEX-01
out=$(mktemp -d)
export CARGO_TARGET_DIR="$out/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
cargo tree --locked --offline --manifest-path draft/build/server/Cargo.toml > "$out/graph.txt"
timeout 1799 cargo build --locked --offline -j 3 --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
SERVER="$CARGO_TARGET_DIR/debug/llmlang-server"
timeout 180 python3 -B "$D/probe.py" registered "$SERVER" > "$out/observations.jsonl"
timeout 60 python3 -B "$D/check.py" "$out/observations.jsonl" "$SERVER" > "$out/controls.txt"
~~~

Paths, rebuilt binary hashes and workspace IDs may differ. Compare
each capture with its own executable. The [native checker](../../../../draft/src/server/sequence_proof/index_certificate.rs)
relies on resolved package data, typed semantics and the server's
execution gate. This result covers a bounded straight-line template
and identity refinement only. It supplies no general compiler theorem,
persistent proof replay or qualification for unrelated solvers.
Development tests are separate and were not rerun in this trial.
