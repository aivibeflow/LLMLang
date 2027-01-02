# HISTORY-ROWS-01 · Development handoff

[smt-32-37-integration c3](../../../research-management/registry/stage-2.json)
remains open. This is development evidence recorded before protocol design.
Base f694e6169a311265a79992b59103e05efb8b8d98, tested server and client
2e7c224c90312c1d97c66507f1cf26d24f494c4c, tree
540b4209772a6941555bca1bdf28305083e78b96. No registered observations.

## API boundary

[SEQUENCE-REPLAY-01](../SEQUENCE-REPLAY-01/REPORT.md) bounded only the
selected replay. An IDE using [verify_replay](../../../../draft/build/server/boolean_replay.py)
can now ask for an additional ceiling on all eligible Boolean sequence
history candidates in that synchronous verify_revision call.
[Negotiation and exclusions](../../../../draft/build/server/README.md#negotiated-sequence-replay)
apply. A caller may refuse more work. It cannot widen a checker limit,
select a trust policy or waive evidence. Omission leaves the request
unmetered at this layer and omits the extra response counter. Explicit
JSON null, Boolean, negative and out-of-u32 values are invalid. Python
None omits the field. The existing selected rows cap remains in force.

[ADR-015](../../../../draft/adr/015-toolchain-server-semantic-api.md) keeps
policy with the server. [ADR-031](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/031-llmlang-server-mcp-package-authoring.md)
distinguishes preview from mandatory commit verification. The change is
consistent with both because the optional schema field is preview-only,
the ordinary commit invokes verify_revision again and its policy is
unchanged. BooleanHistoryLimit is a request refusal before report storage,
with no SAT/UNSAT conclusion. It is distinct from inconclusive solver
results under [ADR-018](../../../../draft/adr/018-formal-verification-backends.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
These ADRs do not prescribe this extension or establish full API compliance.

The [candidate loop](../../../../draft/src/server/sequence_proof.rs)
charges each decoded matching-format candidate with a supported query
before checking witnesses. Reservation is 2 raised to the number of
declared variables even on early failure. Duplicate query reuse without
a replay costs zero. The [request guard](../../../../draft/src/server/boolean_requirement.rs)
restores the previous thread-local value on exit. Moving replay onto worker
threads would require explicit propagation. Cache writes can survive.
No total-work, wall-time, runtime quota, commit limit or solver interruption
claim follows. No change to proof semantics or unsupported theories.

## What ran

Linux x86-64, CPython 3.12.16, Rust 1.85.1, Z3 4.13.3, Boogie 3.5.5,
.NET 8.0.22. The clean locked offline attempt reached the 400 s cap
during dependency compilation. [Partial log](dev/partial-cargo.log).
The shell tailed the log and lost the inner exit status. No clean build
success is claimed. Its disposable target was cleared. An overlapping
direct rustc build used the existing rt35-guard-target Cargo cache.
[Build script](dev/build.py), [seven warnings](dev/build.log) and
[development output](dev/check.log) are original captures.
The cache depfile refers to calibration-69-results, inspected at
49c7ab6545337cec0d0141fce70cf334d441377f. Its server lock blob
4b5836e79f3a0e681f27bfa20e226c2081014570 and draft/src/library tree
fb14e0d746727e0e17610d629ff08eba5930e1c7 match the tested checkout.
The older Cargo manifest lacked the unused checked-state-composition
feature. Both server crates were recompiled without optional features.
The two retained Cargo fingerprint JSON files describe dependency
selection. [Hashes](dev/dependencies.sha256) were collected afterwards
from retained artifacts, including direct rlibs, tools and runtime files.
They do not attest the original cache build or every host library.

Use a fresh sibling layout with these exact dependencies and cache.
Run from the tested source root, with the handoff directory supplied
as D from this documentation commit. Preserve the original executable.
For reproduction in a new layout use the commands below. The two build
commands are independent. Use a new target for the first.

```sh
export PATH="$PWD/../vcg-deps/bin:$PATH"
export BOOGIE="$PWD/../vcg-deps/bin/boogie" Z3="$PWD/../vcg-deps/z3/bin/z3"
export CARGO_HOME="$PWD/../rt35-guard-crates" CARGO_TARGET_DIR="$PWD/../smt3-build"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
timeout 400 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server -j2
mkdir ../smt3-dev
timeout 480 python3 -B "$D/dev/build.py"
sha256sum -c "$D/dev/dependencies.sha256"
timeout 360 python3 -B draft/build/server/tests/boolean_replay_target.py "$PWD/../smt3-dev/llmlang_server"
```

The direct build and [live test](../../../../draft/build/server/tests/boolean_replay_target.py)
exited successfully with server SHA-256
56bd62270d42e150bcd7d2189f90bc1f732621f46f55f069b5025c6acf0b849b.
The two log lines identify first and zip. The test assertions checked
typed and wire requests, refusal at five reserved rows, success at six,
exact certificate payloads and subsequent unbounded preview. Only the
terminal lines survive, without raw RPCs, per-call timings or independent
audit. The test did not read a stored report after refusal or commit.
