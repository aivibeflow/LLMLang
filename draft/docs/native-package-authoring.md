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

1. Call `create_package` with the package name and
   `language_version: "2.5.8.1.1"`. The server rejects unsupported values
   with `UnsupportedProfile`; this walkthrough uses the edition of the
   checked-in native examples and the current stdlib. The answer returns
   `workspace_id` and `revision: 0`. A workspace opened by `create_package`
   behaves exactly like one opened from an imported snapshot: every edit and
   verification tool takes the same `workspace_id` and `expected_revision`.
2. Call `import_package` with the absolute path of each dependency on the
   server filesystem, dependencies first. `draft/packages/builtin` needs no
   imports of its own. Stdlib `0.9.1` in `draft/packages/stdlib` resolves its
   Linux backend through `linux.syscalls` and that package's constants
   package, so import `draft/packages/linux.syscalls`, then
   `draft/packages/linux.syscalls.constants`, then `draft/packages/stdlib`.
   The result carries the selected `version`; use that exact string in the pin.
3. Submit the first `apply_change_set` batch:
   `set_version` for the package version, `pin_dependency` for each
   dependency at its exact imported version, `put_contract` for each helper
   contract, and `put_function` for each scalar helper. Source bodies use the
   braced scalar dialect of [structured scalar syntax](lang.md#scalar-mcp-authoring).

```json
{"op":"pin_dependency","name":"builtin","version":"0.3.5","expected_version":null}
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
    C->>S: import_package builtin, linux.syscalls, linux.syscalls.constants, stdlib (absolute paths)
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

Standard streams and regular files share one dedicated interface — do not
reach for `linux.syscalls` for either.

- **Standard input, standard output, and standard error.** Open the stream
  as a file: call `stdlib::io::open` with the byte path `b"/dev/stdout"`,
  `b"/dev/stderr"`, or `b"/dev/stdin"` and an options record —
  `record::stdlib::OpenOptions { access: constant::stdlib::FileAccess::WriteOnly, creation: constant::stdlib::FileCreation::OpenExisting, truncate: false, append: false }`
  for the output streams,
  `record::stdlib::OpenOptions { access: constant::stdlib::FileAccess::ReadOnly, ... }`
  for the input stream. Write with `write_all` or read with `read_exact`,
  then dispose the stream with `stdlib::io::close`. The dispose closes the
  descriptor and consumes the `File` owner on either outcome, so every
  write and read must happen before it.
- **Regular files.** Pin `stdlib` and call `stdlib::io::open`, `read`,
  `write`, `seek`, `close`, `read_exact`, and `write_all` through the
  `stdlib::io` namespace. `open` takes a borrowed byte path and a
  `record::stdlib::OpenOptions` record with `access`, `creation`,
  `truncate`, and `append`;
  `read` returns `ReadOutcome` (`Bytes`, `Eof`, or `EmptyRequest`); a
  failed compound operation returns `TransferError` with the portable
  `IoError` in `cause` and the completed byte count in `transferred`;
  `close` consumes the `File` owner on either outcome. Match enum variants
  with paths such as `constant::stdlib::ReadOutcome::Bytes(count)`.
  [The standard library](../packages/stdlib/README.md#synchronous-file-io)
  and [ADR-060](../adr/060-stdlib-io-sync-files.md) define the interface.

The following `main` writes a line to each output stream and echoes four
bytes from the input stream. The body is recorded verbatim from a verified
live exercise against stdlib `0.9.1` — it passed `verify_workspace` (status
`ASSUMPTIONS_RECORDED`), committed as package `stdiostream` version `3`,
built for `linux-x86_64`, and ran with standard output and standard error
redirected to separate files. With standard input attached to a regular
file the process exited `0`, the output files contained the two lines, and
the echoed bytes landed in the standard-output file. With standard input
piped from another process the run stopped at arm 7 — the piped-stream
open is rejected, as the boundary below records.

```text
{
    let out_options = record::stdlib::OpenOptions { access: constant::stdlib::FileAccess::WriteOnly, creation: constant::stdlib::FileCreation::OpenExisting, truncate: false, append: false };
    let mut out = match stdlib::io::open(b"/dev/stdout", out_options) {
        Ok(file) => file,
        Err(_) => return 1,
    };
    match stdlib::io::write_all(&mut out, &b"iostream ok\n"[..]) {
        Ok(_) => (),
        Err(_) => return 2,
    }
    match stdlib::io::close(out) {
        Ok(()) => (),
        Err(_) => return 3,
    }
    let err_options = record::stdlib::OpenOptions { access: constant::stdlib::FileAccess::WriteOnly, creation: constant::stdlib::FileCreation::OpenExisting, truncate: false, append: false };
    let mut err = match stdlib::io::open(b"/dev/stderr", err_options) {
        Ok(file) => file,
        Err(_) => return 4,
    };
    match stdlib::io::write_all(&mut err, &b"stderr ok\n"[..]) {
        Ok(_) => (),
        Err(_) => return 5,
    }
    match stdlib::io::close(err) {
        Ok(()) => (),
        Err(_) => return 6,
    }
    let in_options = record::stdlib::OpenOptions { access: constant::stdlib::FileAccess::ReadOnly, creation: constant::stdlib::FileCreation::OpenExisting, truncate: false, append: false };
    let mut input = match stdlib::io::open(b"/dev/stdin", in_options) {
        Ok(file) => file,
        Err(_) => return 7,
    };
    let mut buf = [0u8; 4];
    match stdlib::io::read_exact(&mut input, &mut buf) {
        Ok(()) => (),
        Err(_) => return 8,
    }
    match stdlib::io::close(input) {
        Ok(()) => (),
        Err(_) => return 9,
    }
    let echo_options = record::stdlib::OpenOptions { access: constant::stdlib::FileAccess::WriteOnly, creation: constant::stdlib::FileCreation::OpenExisting, truncate: false, append: false };
    let mut echo = match stdlib::io::open(b"/dev/stdout", echo_options) {
        Ok(file) => file,
        Err(_) => return 10,
    };
    match stdlib::io::write_all(&mut echo, &buf[..]) {
        Ok(_) => (),
        Err(_) => return 11,
    }
    match stdlib::io::close(echo) {
        Ok(()) => (),
        Err(_) => return 12,
    }
    0
}
```

The same live exercise fixed the boundary of the standard-stream open.
The exercise ran the walkthrough package above and a probe package whose
failing-open arms map each `IoError` variant to a distinct exit code, so
each scenario reports the exact rejection (*observed* on stdlib `0.9.1`):

- The stream entry must resolve to a regular file. With standard output,
  standard error, and standard input attached to regular files the process
  exited `0`. The rejected attachments all report
  `IoError::NotRegularFile` from `stdlib::io::open`: standard input piped
  from another process (the walkthrough run stopped at arm 7; the probe's
  stdin-open arm named `NotRegularFile`), standard output redirected to a
  FIFO (probe stdout-open arm `NotRegularFile`, walkthrough arm 1),
  standard output attached to a pty, and standard input attached to a pty.
- A reopened `b"/dev/stdout"` starts at offset zero like any fresh open:
  in the live run the echoed bytes overwrote the beginning of the output
  file rather than appending after the first write.
- The `NotRegularFile` boundary is enforced by the `stdlib` `0.9.1` wrapper
  itself. Its `stdlib::io::open` resolves through raw `linux.syscalls`
  (`openat`, `read`, `write`, `lseek`, `close`, `fstat`, `stat` — verified
  from the package dumps), whose `openat` performs no regular-file check;
  the wrapper adds its own check and rejects every non-regular entry with
  `IoError::NotRegularFile`, the same observable boundary the retired
  `stdlib` `0.6.4` archive exposed through the `builtin.file_*` interfaces.

The older checked-in examples (0001) write standard output through the
legacy `builtin.write` interface; new packages use the `stdlib::io` path
above.

Pin `stdlib` `0.9.1` for file I/O. Its Linux backend is implemented over
`linux.syscalls` and that package's constants package. Those two are
stdlib's own dependencies — import `builtin`, then `linux.syscalls`, then
`linux.syscalls.constants`, then `stdlib`, and pin all four in the
manifest; caller code still uses `stdlib::io` and never the raw syscalls.
The checked-in [Balance Transfer](../examples/0010-balance-transfer/README.md)
pins exactly this stdlib; the
[Calculator](../examples/0003-calculator/README.md) additionally pins
`linux.syscalls` directly because its own `main` reads standard input
through raw syscalls. Older editions pinned the retired legacy archive
`stdlib` `0.6.4`, whose only dependency was `builtin`; that archive and
its builtin-`file_*` backend are gone from the repository and remain
recoverable from Git history.

`linux.syscalls` is the advanced escape hatch, not the teaching path.
Reach for it when a program needs a syscall the standard interfaces do not
wrap, manual interruption (`EINTR`) handling, or signal-adjacent ABI work:
it exposes raw descriptors, negative-errno returns, and per-call retry
responsibility. The native runtime prelude (unqualified type aliases and
`EINTR`/flag constants) and the checked-in
[syscall programs](../examples/README.md#linux-syscall-program-packages)
belong to that advanced path. [Native examples](../examples/README.md#native-package-example)
catalog both styles.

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
[verification evidence](example-publishing.md#evidence-lifecycle).

Call `build_package` with the returned `snapshot_id` and
`target: "linux-x86_64"`. The build resolves the entry through the public
interface named `<package>.main` bound in the last batch, emits only the
functions reachable from the selected bindings, and returns `artifact`,
`exports`, and `verification_status: "unchecked"`. Import and build report
that status separately from any proof evidence. Run the artifact, or follow
[build an existing native program](server.md#build-an-existing-native-program).
[Example publishing](example-publishing.md) documents how to check the
finished package into `draft/examples/`.
