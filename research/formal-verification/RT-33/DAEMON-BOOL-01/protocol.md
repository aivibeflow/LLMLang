# DAEMON-BOOL-01 · Scoped Boolean commands through the running server

**Study** [smt-32-37-integration](../../../research-management/registry/stage-2.json),
c3 open. Prospective partial test on baseline
`636886c6c72e06d27c17335d4b4afd3ed4b1ee7e`. No observations. No change
to [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
or [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and boundary

Does a real HTTP daemon preserve scoped commands, required evidence,
row budgets and caller cancellation across MCP requests? The
[offline client](../CLIENT-BOOL-01/REPORT.md) failed its exact serialization
test. This study uses a separate server implementation and explicitly
compares JSON values by type and content. Exact string equality still
applies to SMT-LIB, digests, status labels and cursors. It cannot revise
the earlier outcome.

The [Rust session](../../../../draft/src/server/boolean_session.rs)
evaluates signed clauses directly. At a terminal verdict the
[existing decoder](../../../../draft/src/server/boolean_certificates.rs)
checks the active assertion stream. The typed path does not parse
incoming SMT-LIB. Export and terminal validation do use serialization.
The [profile](../../../../draft/build/server/README.md#bounded-boolean-sessions-in-the-daemon)
supports exactly one terminal check per job, nested frames, unit
assumptions and cancellation between slices. Evidence identifies the
diagnostic request. It cannot certify a workspace, a lowering or a package.

```mermaid
sequenceDiagram
    participant C as MCP client
    participant D as Server
    participant B as Boolean decoder
    participant A as Independent audit
    C->>D: Negotiate and submit typed or text commands
    D-->>C: At most four rows and a pending cursor
    alt Continue
        C->>D: Resume using latest cursor
        D->>B: Check terminal model or witnesses
        D-->>C: Evidence or unresolved status
    else Interrupt
        C->>D: Cancel after first slice
        D-->>C: Cancelled, spent rows only
        C->>D: Try consumed cursor
        D-->>C: Stale
    end
    C->>A: Raw MCP calls and replies
```

The audit evaluates all valuations independently of the daemon and
checks the exported scripts against fresh Z3 processes. Search,
rendering and decoding in the daemon share code and are insufficient
as their own oracle.

## Frozen cases and decision

[Inputs](inputs.py) pin the [signed source](../TYPED-INTEGRATION-01/roster.py)
by digest. Take the four clauses forcing b1, or the edit dropping the last
one, plus four guarded clauses forcing b4 when b7 is true. Each job
declares seven variables. The exact query assumes negative b1. The edit
permits a countermodel. The inner case keeps b7 after popping a nested
negative b4 assertion. The outer case pops b7 too. Both assume negative
b4. Plain asks for a model without assumptions. Test each through typed
JSON commands and the corresponding command string.

Run the exact query with 127 rows and with zero rows, cancel it after
four rows and try the consumed cursor. Refuse a solver-only downgrade,
an unsupported theory, pop underflow and an undeclared assumption.
All 12 cases run in input order on both transports, 24 jobs total.
One capability request, workspace creation and before/after inspection
are separate controls. The workspace is an empty sentinel. Compare its
entire public view and do not infer anything about unrelated state.

[Collector](collect.py) records one line per call with request, MCP result,
elapsed nanoseconds, binary and revision. [Audit](audit.py) independently
projects the active clauses of this fixed roster. It checks each slice,
consumption and freshness of cursors, full order and length, both MCP
representations, first model or first false assertion for every valuation,
and the exact request digest. Compare all five completed wire cases with
separate Z3 processes. Reject omission, duplication, reordering, revision,
binary, subject, cursor, verdict and witness changes. Any disagreement,
false admission, missing refusal, mutation accepted, workspace difference
or success after cancellation falsifies conformance. Preserve all failed
attempts. Missing observations or unavailable infrastructure preclude a
positive finding. No inference beyond this fixed census.

## Reproduction and budget

First publish the complete protocol and source. Independently confirm
the exact SHA on the shared branch before execution. Use a clean detached
checkout there. Record the confirmed tree, build log, tool versions,
binary hash and exits separately. Linux x86-64, CPython 3.12.16, Rust
and Cargo 1.85.1, locked dependencies, Boogie 3.5.5 on .NET 8 and
Z3 4.13.3 with executable SHA-256
`1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c`.
Set BOOGIE and Z3 to those executables and CARGO_TARGET_DIR to an empty
directory outside the checkout, using a populated offline Cargo registry.
Use a fresh output directory outside the checkout. Build and test setup
are outside the trial. The ordinary development test is
`python3 -B draft/build/server/tests/boolean_session_target.py "$server"`.

```sh
test "$(git rev-parse HEAD)" = "$SHA" || exit 1
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server || exit 1
server="$CARGO_TARGET_DIR/debug/llmlang-server"
study=research/formal-verification/RT-33/DAEMON-BOOL-01
binary=$(sha256sum "$server" | cut -d' ' -f1)
timeout 300 python3 -B "$study/collect.py" "$SHA" "$server" > "$out/raw.jsonl" 2> "$out/collector.err"
echo "$?" > "$out/collector.exit"
timeout 90 python3 -B "$study/audit.py" "$SHA" "$binary" "$out/raw.jsonl" "$Z3" > "$out/audit.txt" 2> "$out/audit.err"
echo "$?" > "$out/audit.exit"
```

One pass, no retries. Cap each exchange and fresh Z3 process at ten
seconds. The daemon admits four rows per slice, at most 128 valuations
for these inputs, with a 60-second job lifetime. Keep setup, RPC, failure
and Z3 costs separate. Report unavailable attempts, refusal classes,
disagreements and false admissions by transport. The collector and
auditor budgets are 300 and 90 seconds respectively.

The trusted boundary includes the build, operating system, Python,
transport, server process and historical input pin. Z3 supplies a
differential check, never a required production dependency of this route.
No LLMLang-authored direct solver API, arbitrary command language,
asynchronous interruption within a slice, workspace verification routing
or checked artifact correspondence is established. Keep c3 open and
test a source-bound workspace request with in-flight interruption next.
