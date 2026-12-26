# Named function reuse through MCP

Focused U132 and U150 follow-up from
`0263ba9d0cea2e0a4dd8fbb81444ec3ef7cf98e4`. The tests exercise the normal
HTTP MCP operations of the unified conformance build. The AG-3 production
profile gate remains in place.

## What the writer retains

For `(available: I64, reserved: I64) -> I64` the scalar printer can emit

```rust
{ let balance = (available - reserved); return balance; }
```

An independent author may call the local `surplus`. In the semantic
projection the subtraction uses bindings 0 and 1 in that order and the
return refers to binding 2. The parameter names remain in the signature.
Both displays yield these identities in the test package.

| Identity | Value |
| --- | --- |
| BodyHash | `1b02879acc1c97974eba8eaf4105c2d3ab5df36b3130107b79c0b93deadbcc76` |
| ImplHash | `148b96de6f618f1321aa099a136846f12b67a3fe3eb01460f278039cbc4a8ce8` |
| VersionHash | `64875561dfb2b0d6503068c4e420bd977a341582fb8a16b027563c24395b63a8` |

```mermaid
flowchart TD
    A[Typed proposal with original names] --> T[Render versioned text and retain references]
    A --> S[Project bindings and ordered typed expressions]
    S --> H[Compute BodyHash and ImplHash]
    T --> R[Replay and validate projection]
    H --> R
    R --> W{Existing workspace row}
    W -->|No| N[Stage named row]
    W -->|Yes| V[Replay retained row and compare all fields except display text]
    V -->|Match| P[Use retained row unchanged]
    V -->|Mismatch| X[Reject edit]
    N --> D[Check against visible catalog and staged rows]
    P --> D
    D -->|Conflicting immutable payload| X
    D -->|Compatible records| E[Report duplicates and continue normal verification]
```

[Workspace insertion](../src/server/changes.rs) accepts a second spelling
only after [independent validation](../src/library/semantic_identity.rs)
of the retained row and proposal. Both must carry supported named text.
The normalized comparison on a private copy still includes every typed
reference, text version, signature context, scope, contract and the full
semantic AST. The original row stays untouched. Existing historical
handling is unchanged. The dependency resolver stages ready local IDs in
sorted order. Diagnostics follow the request order. Neither order selects
a display across independent catalogs.

## Focused replay

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- semantic_identity unified_function_wire_tests
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- body_index_ named_recovery_checks_the_retained_row all_shipped_syscall_consumers_agree_with_the_registered_boundaries
server=draft/build/server/target/debug/llmlang-server
tests=draft/build/server/tests
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B "$tests/unified_local_identity_e2e.py" "$server"
python3 -B "$tests/unified_duplicates_e2e.py" "$server" --state-store file
python3 -B "$tests/unified_duplicates_e2e.py" "$server" --state-store sqlite
python3 -B "$tests/unified_named_writers_e2e.py" "$server"
python3 -B "$tests/unified_ordinary_scalar_e2e.py" "$server"
python3 -B "$tests/unified_balance_rebind_e2e.py" "$server"
python3 -B "$tests/unified_stdlib_byte_sequence_e2e.py" "$server" --named-text-only
python3 -B tools/bootstrap/check_parametric_sums.py "$server"
work=$(mktemp -d)
python3 -B tools/bootstrap/regenerate_linux_io.py "$server" "$work/stdio"
python3 -B "$tests/renderer_append_publication_e2e.py" "$server" "$work/stdio" "$(rustup which rustc)"
```

The [HTTP identity oracle](../build/server/tests/unified_local_identity_e2e.py)
constructs typed ASTs independently and hashes canonical JSON with each
identity domain. Three publications vary the local name, trivia, operation
order and storage backend. Equal names yield identical function dumps.
Different names yield different dumps. Both Git copies restore on the
opposite backend. Exact reimport, inspection, verification and recommit
preserve the first display and bytes. Reversing the import order reverses
which display is already present.

The oracle checks type width, operator, operand order, binding use, exact
direct callee, call argument order, parameter names, contract and scope.
Each store rejects six malformed proposals without changing the workspace.
A stronger contract promising an unconditional subtraction result fails
verification and commit on arithmetic overflow. The prior publication
survives. The [wire tests](../src/library/record.rs) also exercise missing
or forged references, unknown text versions, changed signature context
and an unsupported field. [Independent writers](../build/server/tests/unified_named_writers_e2e.py)
check closure names, conflicting publications, concurrent imports and
out-of-band disk replacement.

## Results

On Linux x86-64 with Rust 1.85.1, 28 library tests, 16 server index
and recovery tests and the shipped syscall consumer test passed. All
ten Python invocations above passed, counting each duplicate backend
separately and including regeneration of the Linux I/O fixture. The
[renderer](../build/server/tests/renderer_append_publication_e2e.py)
replayed both storage backends at O0 and O3 with unchanged append
identity. The cleanup control reverified the original release callback
after proposing a renamed parameter. Native observations confer no new
foreign or hardware authority.

## Decision still needed

[ADR-074](../adr/074-bodyhash-and-duplicate-discovery.md) and
[the storage profile](../adr/implementation-073-075-unified-profile.md)
leave independent presentations open. The owner must decide whether two
authorized publications containing the same ImplHash with different
canonical names may coexist in one catalog. If so, the decision must
specify how to address the retained presentations and which text to
display or export for a lookup by identity alone. Until then these
conflicts fail closed, including when version and dependency pins match.
This check leaves broader target-specific proof reuse, other body forms
and product catalog migration open.
