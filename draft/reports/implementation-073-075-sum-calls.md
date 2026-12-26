# Explicit calls to generic Option and Result functions

Parent `92b052d5cdba7fbbe350cd54a429d079dce674a3`. This extends the
[eleven declarations](implementation-073-075-parametric-sums.md) with
LLMLang callers. AG-2, AG-3, production adoption and U147 remain open.

## What the server accepts

The [named reader](../src/library/named_function_text/sum_call.rs) accepts
one by-value tail call in a concrete synchronous Linux x86-64 function.
For example, the body of a caller with signature
`(error: I64, value: Option<U8>) -> Result<U8,I64>` is

```text
{
    options::ok_or::<U8, I64>(value, error)
}
```

The [resolver](../src/server/sum_call.rs) checks an exact direct pin or
a standalone qualified interface under [ADR-046](../adr/046-generic-user-functions.md).
Local interfaces freeze the selected implementation and required contract.
Direct calls require a platform-independent implementation. Imports
preserve the exact required interface, signature, contract and package
slot in the caller. The selected version, provider inputs, binding scope
and implementation enter the dependent check. Substitution never selects
a different provider.

The semantic tree records the abstract prototype by binder position,
ordered explicit arguments and caller slot indices. The example projects
to slots 1 and 0. The named record keeps the original identifiers and
uses the existing typed reference wire representation. Every argument
must be a distinct live parameter and every parameter must be transferred
once. The checker substitutes through the parameter and return types
before accepting the move. It rechecks the exact abstract body with the
existing sum checker. Only empty contracts qualify. Build repeats
selection and emits a call to the exact implementation symbol with the
explicit Rust type list. The verifier binds the ordered list in the
caller-scoped compatibility obligation. No parametric behavioral theorem,
solver verdict or proof certificate follows from these structural checks.

The supported concrete type arguments are Bool, signed and unsigned
8, 16, 32 and 64 bit integers and ByteVec. The declarations use bare
variables, Option of a variable or Result of the two variables in order.
Nested substitutions, abstract-to-abstract forwarding, arbitrary
expressions, borrowed arguments, nonempty contracts and general structure
templates remain outside this route.

## Focused conformance results

The [HTTP MCP driver](../../tools/bootstrap/check_sum_calls.py) applies,
verifies and commits two publications, clones the durable packages via
Git, reimports both in independent File and SQLite daemons and compares
the tables, inline named bodies, graphs and decoded Protobuf identities.

| Publication | VersionHash | Bodies |
| --- | --- | --- |
| options | `bda8979cc60ed625a2326ed8ac3954694d8899b0ee01a636e9a14b379021be82` | 11 declarations, 14 local interface callers and one direct caller |
| client | `c029f4dee39793f1d0c8e5d142bf41f4b2d5d56396ccd039ec6da1c4dc4d0baf` | 14 imported callers |

All 29 call obligations were present. The driver reconstructs both
fallback trees and twelve context and obligation preimages independently.
Renaming the caller parameters preserves BodyHash and changes both named
text and signature identity. The local and imported fallback BodyHashes
are `ff6aef8bcaab2a5d0e814b0cb28815f4c8219c90cf69f6f8f29dfd36e1b4c198`
and `306de78a5942845f185ff2aa4202a44f487f22b3e0fbe8757173f4ad8bd5ddd9`.
The imported verification report contains fourteen exact implementation
checks, zero direct solver starts and zero certificates.

All 29 concrete caller exports ran at File/O0 and SQLite/O3 through the
ordinary native build route. Rust invokes only the concrete callers.
Observations cover both branches, signed extrema, constructors, fallback,
error transfer, swapped slots and a direct pin. A test allocator tracks
the addresses of three ByteVec allocations per library. On Some, the
unused fallback is freed before return and the original payload moves
to the client. On None, the fallback moves to the client. Each is freed
exactly once. Native verification status remains unchecked.

In a separate replacement test the fallback provider changes from
`d7f7b85def79b07a042fcba7dff78b49ddccb779d91b7a207130cae7846fe766`
to `1f3000cfef5e61818b32a530d576d8dd342988460352041f98fc6f87b128882f`.
Both satisfy the same empty contract. Repinning preserves caller ImplHash
and consumer VersionHash, changes the dependent verification context
and obligation, and changes the observed result for Some(7) and 42 from
7 to 42. Warm builds reject old imports and old build inputs. SQLite
import rejects the old obligation dump and index in the new selection.

The driver also rejects 24 malformed calls, two scope or contract changes,
three missing or mismatched import requirements and an i686 build.
Separate read-only discovery probes use empty and single-I64 parameter
lists before and after adding callers. They find the corresponding
concrete functions after authoring, skip generic declarations and leave
the inspected graph unchanged. No discovery operation instantiates code.
The raw corpus union stays at 80/92. Under
[ADR-054](../adr/054-structure-operations-and-object-behavior.md),
`method_call` is historical and refusal evidence. Dot calls, bound methods
and a scalar self receiver all fail in this route.

## Reproduction and scope

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B tools/bootstrap/check_sum_calls.py "$server"
python3 -B tools/bootstrap/check_parametric_sums.py "$server"
python3 -B draft/build/server/tests/unified_parent_specialization.py "$server"
python3 -B draft/build/server/tests/unified_record_package.py "$server"
```

Use the unified-conformance daemon. The default release switch is
unchanged. Four focused library tests and seven server tests passed.
The [runtime evidence](implementation-073-075-sum-calls.json) separates
the existing composed profile from these caller packages. The alternate
instruction replay keeps all 21 changed runtime-bound premises pending
with no linked receipt. The first development replay caught an overbroad
selector for typed builtins. The final selector requires a sum signature
and a parsed ordinary application. The original MemoryReader cache checks
and native probes passed. Linux File read_exact still lacks all-return
confinement, release and isolation evidence. The historical five refusals,
five scalar proposals and hardware decisions remain pending. No final
cold matrix or native Darwin run is included.

The optimized conformance daemon reissued the launcher and rebuilt the
13-publication SQLite/O0 selection. The 274 implementations, 262 selected
bindings, versions, imports, exports and build inputs match the earlier
selection. This includes both F80 aliases and 41 framing cases. The launcher
and frame receipts changed. The helper receipt and generated Rust digest
match. For libc, 0001-hello-world and bootstrap_scalar_stdio, only the
verification obligations and verification runs dumps and indices changed.
The two caller publications are outside these counts. The historical
classifier still reports 679 matches, five refusals and ten declarations.
All 94 tooling tests passed.
