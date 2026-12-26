# Freestanding 0006 entry and selected syscall closure

Base `50287e7c7f510463bf389ef54a38ee76935686b3`. The
[private comparison](../src/server/pipe_lowering/root.rs) is produced
only while returning an ordinary MCP change refusal. It records neither
a successful change nor a proof receipt. Both
[dispatch decisions](implementation-074-pipe-dispatch-proposal.md)
remain pending. The application has no selected or publishable issuer.

## Boundary of the check

The earlier [lowering](implementation-074-pipe-lowering.md) established a
candidate body and three selected provider edges. The frontend stops at
an unbound call before resolving the entry selection. Consequently the
same body alone could accompany a missing root, a different binding or
extra code. The new check requires exactly one proposed Linux x86-64
`() -> ExitStatus` function, its interface under the workspace owner,
the corresponding binding and that same entry selection. The original
workspace has only the selected import, the three requirements and
their empty function contract. The comparison binds both the live
workspace content and the exact operation sequence. It deliberately
accepts a single request spelling.

Re-resolve the reachable ordinary read, write and close relations with
their stored compatibility rows, reviewed primitive and current pins.
Require the exact buffer and count positions, writable reader and
preserved read suffix, and the conditional consuming close effect.
The caller still needs D's exclusive table and slot rights. The typed
comparison initializes the entire pair, takes both cells together,
issues the ordered private owners only on the conditional success arm
and takes the poll loan over one complete record. The first failed
condition ends the transfer chain. Cleanup attempts the writer and
reader once each, including after a returned close error. No release is
inferred from a partially written failure or malformed successful pair.
The latter lies outside the conditional success premise and cannot
justify any numeric close. No File acquisition rule is extended.

For this one private translation unit, pin the reviewed caller,
wrappers, provider bodies and primitive, then include the actual
freestanding startup through the empty static plan. The bridge has
empty runtime initialization and directly calls the private ownership
entry. Pin the entire source including that bridge. This conservative
comparison requires fresh review even for a harmless spelling change.
Startup adds rt_sigaction (13) before entry and exit_group (231) on
exit or panic. The closed unit has only the selected transfers and close
(0, 1, 3) and proposed pipe2 and poll (293, 7) besides these. It has no
explicit restart_syscall (219) anywhere, including after final return.
Internal restarts still retain the whole loan.

The scope ends at the private source. Static linkage and optimized IR
are unchecked observations. This establishes no process environment,
foreign handler behavior, interposition exclusion, general binary
correspondence, syscall dispatch or result theorem. Deployment still
requires an actual admitted program root, corresponding closed lowering,
the two independent kernel decisions, selected typed providers with
their obligations and protected issuer integration. The current
frontend still refuses the proposed pointer forms. No application
receipt, public wrapper, extra memory authority or process premise is
created.

## Focused replay

Use the repository Rust toolchain on Linux x86-64 with readelf, Python
and the usual unified verification tools. Use fresh directories.

```sh
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0
manifest=draft/build/server/Cargo.toml
cargo test -j2 --locked --manifest-path "$manifest" --features unified-conformance --lib -- \
    native_resource::direct_acquisition_tests:: native_resource::affine:: application_frames:: application_abi::
cargo build -j2 --locked --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
work=$(mktemp -d)
python -B tools/bootstrap/check_pipe_root.py "$server" "$work/paired"
python -B tools/bootstrap/check_pipe_lowering.py "$server" "$work/lower"
python -B tools/bootstrap/check_application_abi.py "$server" "$work/abi"
cmp "$work/paired/root.json" draft/reports/implementation-074-pipe-root.json
cmp "$work/lower/lowering.json" draft/reports/implementation-074-pipe-lowering.json
cmp "$work/abi/abi.json" draft/reports/implementation-074-application-abi.json
```

The 57 focused Rust tests include removal and corruption of all three
selected compatibility rows, swapped transfer roles, startup and owner
mutations, a static link and inspection without execution, and the
existing mock-only path exercises. The link test found no interpreter,
dynamic segment or unresolved symbol. The optimized IR contained the
seven expected syscall numbers.

The [paired diagnostic](implementation-074-pipe-root.json) binds the
earlier lowering query and the three independent provider obligation
IDs. Per store, the root harness checks 40 ordinary refusals and one
stale revision. These include eight prefix and fifteen frame mutations,
missing and redirected bindings, an extra body, a raw restart helper
rejected before root comparison, and the unsupported wrapper proposals.
The separate ABI replay exercises the supported protected stdio
publication and rejects substitutions including a raw descriptor or
pipe2. Its damaged history control fails before candidate review.
