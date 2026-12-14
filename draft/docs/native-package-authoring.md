# Authoring a native package over MCP

The [scalar workflow](server.md#verify-a-scalar-workspace) edits a workspace
whose every function fits the scalar proof profile. A native package combines
that profile with functions outside it: an executable `main` that writes
standard output and reads files through `stdlib::io`,
plus scalar helper functions that carry formal contracts. This guide walks
through one such package with the standard MCP tools, and documents the
authoring rules that the walkthroughs above do not state. The recorded
end-to-end exercise is the contract experiment package
[pinned to `issue-contract-experiment` at commit `327cc798`](https://github.com/aivibeflow/LLMLang/blob/327cc79836723420e8c7099154cf1c32eeee075d/draft/examples/0011-contract-experiment/README.md);
facts marked *observed* come from that experiment. The in-repository
[Calculator](../examples/0003-calculator/README.md) is a checked-in package
with the same shape. [Toolchain setup](toolchain-environment.md) covers the
verifier executables and daemon startup.

## Create the workspace and pin the dependencies

The `set_version` and `pin_dependency` operations below are the historical
profile's dependency workflow: they manage the manifest's binding-version
labels and dependency map. A unified-profile package is created with
`unified: true` on `create_package`, declares its imports with `put_import`
and `remove_import` instead of dependency pins, and publishes without a
binding-version label. The [server guide](server.md#author-a-unified-profile-package)
documents that surface; this walkthrough uses the checked-in historical
packages.

1. Call `create_package` with the package name and
   `language_version: "2.5.8.1.1"`. The server rejects unsupported values
   with `UnsupportedProfile`; this walkthrough uses the edition of the
   checked-in native examples and the current stdlib. The answer returns
   `workspace_id` and `revision: 0`. A workspace opened by `create_package`
   behaves exactly like one opened from an imported snapshot: every edit and
   verification tool takes the same `workspace_id` and `expected_revision`.
2. Call `import_package` with the absolute path of each dependency on the
   server filesystem, dependencies first. `draft/packages/builtin` needs no
   imports of its own. Stdlib in `draft/packages/stdlib` resolves its
   Linux backend through `syscalls`, so import `draft/packages/builtin`,
   then `draft/packages/syscalls`, then `draft/packages/stdlib`.
   The result carries the selected binding version in `version`. Use that
   exact string in the pin.
3. Submit the first `apply_change_set` batch:
   `set_version` for the binding version, `pin_dependency` for each
   dependency at its exact imported version, `put_contract` for each helper
   contract, and `put_function` for each scalar helper. Source bodies use the
   braced scalar dialect of [structured scalar syntax](lang.md#scalar-mcp-authoring).

```json
{"op":"pin_dependency","name":"builtin","version":"0.4.32","expected_version":null}
```

A helper contract can be empty (`"rules": []`) when the function needs no
obligations of its own. Contracts with `requires`, `ensures`,
`error_declaration`, and `error_guard` rules follow
[contract rules](lang.md#contract-rules).

## Batches, identities, and exact call pins

`apply_change_set` resolves every object in the batch to a canonical
identity — a 64-lowercase-hex-digit content hash — and the result's
`identities` map returns the request-local IDs to those hashes. The map is
part of the apply result; nothing else reports it. Two consequences shape
the batch order:

- A source body pins a call with two string literals,
  `call("implementation_hash", "required_contract_hash", arguments...)`.
  Both must be complete 64-digit hashes. A `call(...)` in a braced source
  body cannot name a `{"local":"id"}` object: the parser accepts only
  string literals that are exactly 64 lowercase hex digits. A body that
  calls a function declared in the same batch therefore cannot be written
  in that batch.
- The structured statement shorthand
  (`["return", ...]` arrays instead of source text) does accept
  `{"local":"id"}` pins in the same batch, but it expresses only the scalar
  statement forms. A native body — an executable `main`, any function with
  syscalls, loops, or builtin calls — is braced source and needs the exact
  hashes.

The working pattern is to split the authoring into batches and compose each
caller body from the previous batch's `identities`:

```text
identities = first["identities"]          # {"mean_checked": "<64 hex>", "mean_contract": "<64 hex>", ...}
body = f'{{ let hx = x / 2; let hy = y / 2; return call("{identities["mean_checked"]}", "{identities["mean_contract"]}", hx, hy); }}'
```

```mermaid
sequenceDiagram
    participant C as MCP client
    participant S as Server workspace
    C->>S: create_package language_version "2.5.8.1.1"
    S-->>C: workspace_id, revision 0
    C->>S: import_package builtin, syscalls, stdlib (absolute paths)
    S-->>C: snapshot_id, version
    C->>S: apply_change_set rev 0: set_version, pin_dependency, contracts, scalar helpers
    S-->>C: revision 1, identities (helper and contract hashes)
    Note over C: compose caller source from identities
    C->>S: apply_change_set rev 1: scalar caller with call("hash", "hash") pins
    S-->>C: revision 2, identities (caller hash)
    C->>S: apply_change_set rev 2: entry contract with process cases, native main, interface package.main, bind
    S-->>C: revision 3, identities (main, entry)
    C->>S: verify_workspace run_process_cases true
    S-->>C: report: formal status, process evidence
    C->>S: commit_workspace run_process_cases true
    S-->>C: snapshot_id, version, package_path
    C->>S: build_package snapshot_id, target linux-x86_64
    S-->>C: artifact, exports
```

Every batch validates the complete candidate graph before the revision
advances. A rejected batch leaves the revision and graph unchanged.
[Recovery](server.md#recover-from-a-conflict-or-interrupted-request) covers
lost responses and conflicts.

## Typical file I/O: stdlib::io

Use `stdlib::io::stdin()`, `stdout()`, or `stderr()` to obtain an owned
`File` for a standard stream. The handle works with pipes, terminals, and
file redirections. Calls to `read` and `write` borrow the handle, while
`close` consumes it. Scope exit also closes the handle. On Linux, each
handle owns a duplicate of the process descriptor, so its cleanup preserves
the standard stream for later callers.

[Hello World](../examples/0001-hello-world/README.md) writes its greeting
with `write_all`, which handles partial writes and retries interruption.

```text
{
    let mut output = match stdlib::io::stdout() {
        Ok(file) => file,
        Err(_) => return 1,
    };
    match stdlib::io::write_all(&mut output, &b"Hello, world!\n"[..]) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
```

[Calculator](../examples/0003-calculator/README.md) reads standard input
in chunks using `read` and matches `ReadOutcome::Bytes(count)`, `Eof`, and
`EmptyRequest`. It writes results to `stdout()` and diagnostics to `stderr()`.
Match the variants with paths such as `constant::stdlib::ReadOutcome::Bytes(count)`.

Use `stdlib::io::open` for regular files. It takes a byte path and a
`record::stdlib::OpenOptions` record with `access`, `creation`, `truncate`,
and `append`. `read_exact` and `write_all` report an error as a `TransferError`
with the portable `IoError` in `cause` and the completed byte count in
`transferred`. [ADR-060](../adr/060-stdlib-io-sync-files.md)

Import `builtin`, `syscalls`, and `stdlib` in that order. Pin the returned
`stdlib` binding version in the consumer and pin `builtin` when its
interfaces are used directly. The Linux backend is implemented in LLMLang over the `syscalls`
package. The [syscall examples](../examples/README.md#linux-syscall-program-packages)
show direct access to the Linux ABI.

## Replacing an implementation (replace-by-id)

`put_function` with an existing request-local ID does not edit the old
object. The implementation identity is a content hash of the signature,
body, provided contract, and target, so a changed body resolves to a new
identity and the batch inserts a second `functions` row. The superseded
row stays in the graph with its provided contract, and verification checks
every function row in the workspace — a stale implementation with a defect
keeps failing verification until it is removed. This is fail-closed by
design: replacement is explicit, never silent (*observed*: a recorded run's
second verification round was rejected by the stale pre-fix object).

The working replacement cycle:

1. `put_function` the replacement implementation; the apply result's
   `identities` map returns its new implementation and contract hashes.
2. Re-render every referring body with the new hashes — the same
   client-side composition as the
   [batch pattern](#batches-identities-and-exact-call-pins) — and
   `put_function` them in a following batch.
3. Re-bind each affected interface: `bind` with the new implementation and
   the superseded implementation as `expected_implementation`.
4. Remove each superseded object with `remove_object`, which takes exactly
   `table`, `identity`, and `expected_hash`. There is no `id` field: a
   request that carries one is rejected with
   ``unknown field `id`, expected one of `table`, `identity`, `expected_hash``.
   `expected_hash` is the row's `content_hash`, not the implementation
   identity; read it from the workspace object resource
   `llmlang://workspace/{workspace_id}/object/{table}/{id}` first. A stale
   value is refused with a Conflict that discloses the expected and found
   hashes.
5. Verify again; the report must no longer name the removed identities.

A grammar trap in rewritten bodies: `and` and `or` belong to the contract
predicate grammar, not to scalar source. A body condition such as
`a < b and c < d` is rejected with
`scalar body line N, column M: expected curly braces`; express the
conjunction as nested `if` blocks — `&&` and `||` exist only in native
source. [Scalar syntax](lang.md#scalar-mcp-authoring) lists the body
operators; [contract rules](lang.md#contract-rules) own the predicate
grammar.

Replacing by identity today costs a full re-pin cycle per call site. A
candidate improvement is a replace-by-id operation that reports its impact
instead of acting silently or automatically: the complete list of re-pin
sites — every calling implementation and binding that references the
replaced identity, each with the contract demanded at that site — so the
agent performs explicit, observable re-pinning and removal. This is a
research proposal recorded by a run, not an accepted decision; the run's
account is in the
[2026-12-03T14-32-42Z report](../reports/2026-12-03T14-32-42Z/report.md).

## The caller carries the precondition obligation

Each `call(...)` pin becomes a call compatibility obligation that records
the caller, the callee, and the caller-required contract. When the required
contract has at least one `requires` rule, verification adds a
`callee_precondition` check keyed by the caller: the caller must prove that
its argument values satisfy the callee precondition at that call site. The
required contract also adds a `call_refinement` check keyed by the callee.

The check follows the caller's proof profile. A scalar caller is checked by
the Boogie backend like any scalar obligation. A caller outside the scalar
profile — an executable `main` with builtin or syscall calls — has no
proof model, so the check lands in `report.report.unsupported` with the
caller's `implementation_hash`, the `callee_impl_hash`, the
`contract_hash`, and a reason such as
`"the verifier has no applicable model for the reachable native primitives"`
(when the caller reaches native primitives) or
`"the verifier has no model for this callable signature and body"`. Any
unsupported obligation sets `report.ok` to `false` with status
`UNSUPPORTED`, and `commit_workspace` refuses publication with
`VerificationFailed: required obligations are unsupported`. There is no
override: the gate is fail-closed.

Route such calls through a total scalar caller component instead. The
component takes the callee precondition into its own proof, typically by
construction on its inputs:

```text
(x: I64, y: I64) -> I64
{
    let hx = x / 2;
    let hy = y / 2;
    return call("<mean_impl>", "<mean_contract>", hx, hy);
}
```

Halving keeps each operand inside half the `I64` range, so the verifier
proves `x / 2 + y / 2` fits — the callee's `requires` holds without any
runtime check. `main` then calls the component, whose own empty required
contract imposes no precondition. An `if` guard is the equivalent shape for
floating-point callees: prove the precondition from the branch condition.
The repository's [floating-point call test](../build/server/tests/mcp_e2e.py)
uses `if x == 4.0 { call(...) }` against a callee whose `requires` is
`input == 4`, and reports the discharged check as a `callee_precondition`
row with status `VERIFIED`.

```mermaid
flowchart TD
    A["apply_change_set resolves a call pin"] --> B["Call obligation: caller, callee, required contract"]
    B --> C{"Required contract has a requires rule?"}
    C -->|No| D["No precondition check for this call"]
    C -->|Yes| E["callee_precondition check keyed by the caller"]
    E --> F{"Caller fits the scalar proof profile?"}
    F -->|Yes| G["Scalar backend proves the arguments satisfy the precondition"]
    F -->|No| H["Unsupported row names the reachable native primitives or the unmodeled signature"]
    H --> I["report ok false, status UNSUPPORTED"]
    I --> J["commit_workspace refuses: VerificationFailed, required obligations are unsupported"]
```

When a proven obligation is violated at a call site, the resolved failure
appears in `failures` with kind `callee-precondition`, the caller, the
callee, the required contract, and the call's location and argument
witness. [Verification diagnostics](server.md#verify-a-scalar-workspace)
describe the failure fields.

## Scalar and native result models differ

The [executable scalar semantics](lang.md#executable-scalar-semantics) treat
a function outcome as `Return(value)` or `Error(label)`: the error is a
separate dimension, a call propagates its outcome through the caller's
expression, and comparing a call result with an integer is ordinary typing.
A scalar caller such as `small == 8` after `let small = call(...)` is
therefore legal in the scalar profile, and the native lowering of a scalar
body keeps it legal by unwrapping each call with `?`.

The native lowering of a caller outside the scalar profile does not unwrap.
A native `call(...)` pin emits the callee's Rust call directly, and every
scalar-profile callee is compiled with the wrapped signature
`core::result::Result<T, LlmlangError>` (with
`LlmlangError::ArithmeticOverflow`, `DivisionByZero`, and `InvalidInput`).
Comparing such a value with an integer is a Rust type error — rustc E0308
(*observed* in the experiment: four comparison sites in `main`). Unpack the
result before comparing, matching only the error labels the callee declares:

```text
let small = match call("<average_impl>", "<average_contract>", 7, 10) {
    Ok(value) => value,
    Err(_) => -1,
};
let zero_ok = match call("<div_impl>", "<div_contract>", 1, 0) {
    Err(LlmlangError::DivisionByZero) => true,
    _ => false,
};
```

The checked-in [Calculator](../examples/0003-calculator/functions.json)
shows the same idiom in a published package: its `main` matches
`Err(LlmlangError::DivisionByZero)` and `Err(LlmlangError::InvalidInput)`
from the arithmetic calls to select diagnostics. A call pin to a native
(non-scalar) callee keeps the plain result type and needs no match.

## Run the entry point's process cases

An entry point contract can carry
[process cases](lang.md#process-cases). Pass
`run_process_cases: true` to `verify_workspace` to compile the workspace
revision and execute the recorded cases on Linux x86-64; `commit_workspace`
takes the same flag and rechecks the exact revision first.
[Executable contract verification](server.md#verify-executable-contracts)
documents the execution environment and the combined statuses
(`TESTED`, `VERIFIED_AND_TESTED`, `TESTED_WITH_ASSUMPTIONS`,
`PARTIALLY_VERIFIED_AND_TESTED`).

Two details matter for authoring:

- A workspace with process cases refuses commit until the cases ran:
  without the flag the report reports status `PROCESS_CASES_PENDING` with
  `ok: false`, and `commit_workspace` fails with `VerificationFailed`.
  This applies to every workspace, including one opened by
  `create_package` — the flag works on a freshly created workspace, not
  only on the imported-snapshot flow shown in the server guide
  (*observed*: the experiment verified and committed its package in the
  `create_package` workspace).
- A failed case sets `ok: false` with status `REJECTED` and message
  `a process contract case failed`; the case appears in `failures` with its
  observed exit status, stdout, and stderr.

## Commit and build

`commit_workspace` republishes only when the report status is one of
`VERIFIED`, `NO_OBLIGATIONS`, `TESTED`, `VERIFIED_AND_TESTED`,
`ASSUMPTIONS_RECORDED`, `PARTIALLY_VERIFIED`, `TESTED_WITH_ASSUMPTIONS`, or
`PARTIALLY_VERIFIED_AND_TESTED`. A native package with proven scalar
helpers and registered primitive assumptions commits as
`PARTIALLY_VERIFIED_AND_TESTED`; unsupported or rejected obligations fail
the gate as described above. The result returns `snapshot_id`,
`version`, and `package_path`, and the package embeds the revision's
[verification run history](example-publishing.md#evidence-lifecycle).

Call `build_package` with the returned `snapshot_id` and
`target: "linux-x86_64"`. The build resolves the entry through the public
interface named `<package>.main` bound in the last batch, emits only the
functions reachable from the selected bindings, and returns `artifact`,
`exports`, and `verification_status: "unchecked"`. Import and build report
that status separately from any proof evidence. Run the artifact, or follow
[build an existing native program](server.md#build-an-existing-native-program).
[Example publishing](example-publishing.md) documents how to check the
finished package into `draft/examples/`.
