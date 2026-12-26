# LLMLang Server MVP

> Architecture target: [ADR-082](../../adr/082-native-verification-ir-and-vcg.md) makes Boogie/.NET optional after migration to native VCG and direct SMT. The installation and required checks below still describe the current legacy implementation. Do not skip them until the native parity and dependency-free CI gates pass.

This Linux server edits, verifies, publishes, imports, and compiles packages
over MCP Streamable HTTP. A long-running daemon serves multiple MCP sessions
from one state store and serializes Toolchain operations. It holds an
exclusive lock on its owner-private working directory. The operations are
also available through the Rust `Server` API.

The Rust sources are in [draft/src/server](../../src/server).

## Build and run the daemon

Use Rust 1.85.1 or newer and a C compiler to build the server with its
bundled SQLite library. Scalar verification uses Boogie with its .NET runtime
and Z3; the server CI workflow pins Boogie 3.5.5 on .NET 8 and Z3 4.13.3,
and the version probe rejects older Boogie releases (for example 2.4.1).
Native Linux x86-64 executable builds also use GNU `objcopy`. Install the
pinned solver tools the way [the server CI
workflow](../../../.github/workflows/llmlang-server.yml) does:

```sh
dotnet tool install Boogie --version 3.5.5 --tool-path "$HOME/.local/share/llmlang/boogie"
python -m pip install z3-solver==4.13.3.0
```

Run the following from the repository root. Point `BOOGIE` at
`$HOME/.local/share/llmlang/boogie/boogie` and `Z3` at the installed Z3
executable (or put both on `PATH`) before building or running the Rust test
suite.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml

export BOOGIE=/path/to/boogie
export Z3=/path/to/z3
export LLMLANG_MCP_TOKEN="$(openssl rand -hex 32)"

draft/build/server/target/debug/llmlang-server --daemon
```

Connect to `http://127.0.0.1:8765/mcp` and send `Authorization: Bearer <token>`
with every request. Use the same token in the client environment. The daemon
runs in the foreground for a service manager and handles SIGTERM and SIGINT.
Use `--listen IP:PORT` to change the bind address. For remote access, terminate
HTTPS at a reverse proxy and keep the daemon on loopback. All clients with
the token share the server OS user's authority and workspace access. Package
and artifact paths refer to the server filesystem. Requests with an HTTP
`Origin` header are rejected.

The default `--state-store memory` keeps server state for the lifetime of the
process. Use `--state-store file --state-dir PATH` (alias `json`) for
persistent files or `--state-store sqlite --state-dir PATH` for SQLite.
Unified state and journals use Protobuf in `state.pb` and `pending.pb`
or database blobs. Historical-only file catalogs keep `state.json` and
`pending.json`.
[State store options](../../docs/server.md#choose-the-state-store)

The server creates its state directory if it is missing. It verifies scalar
contracts with Boogie and Z3 and checks floating-point and state obligations
through a supervised Z3 SMT-LIB session. The server selects Boogie and Z3
from `BOOGIE` and `Z3` or from `PATH`. Process cases directly supervise the
compiled executable. Python is used by the bundled MCP client and
the upgrade supervisor.

### Checked certificates for integer record construction

Install cvc5 1.4.2 and Carcara 1.1.0 on the daemon host to enable
the optional Alethe route for ordinary integer/Boolean record
construction invariants. The daemon discovers both tools on `PATH`
or uses `LLMLANG_CERTIFICATE_CVC5` and `LLMLANG_CERTIFICATE_CARCARA`.
Use trusted executables from the host configuration; packages cannot
choose the certificate producer or checker.

The server checks each complete Alethe proof against the exact
regenerated SMT-LIB query, without enabling proof holes or skipped
rules. A failed, unavailable, or timed-out certificate route falls
back to the ordinary verdict path. Only independently checked
certificates enter the local `proof-cache/certificates` directory,
including complete artifacts too large to store in a package. A local
cache hit runs the current checker again before reuse. Publishing a
verification run attaches checked payloads of 1–9,999 bytes;
the threshold does not limit package import. Other proof routes
continue to report verdicts without certificates.

Run the real producer, checker and MCP publication regression from the
repository root with these tools plus Z3 installed:

```sh
python3 -B draft/build/server/tests/verification_certificate_target.py \
  draft/build/server/target/debug/llmlang-server
```

### Conditional signed lookup diagnostics

For an unsupported ordinary callable with a shared byte slice, a signed
I32 or I64 request and a result equality, the server can report
`typed_index` under the unsupported body check. The
[generator](../../src/server/sequence_proof/typed_index.rs) follows immutable
locals, branches, short-circuit conditions and returns in the typed body.
Each query asks whether any attributed obligation can fail. It checks
intermediate arithmetic, proof conversions and the range before every
load. On each returning path it requires a load, selection of the requested
slot on every read and equality with the projected result expression.

The domain assumes a nonnegative request strictly below the slice length.
The generator also uses direct upper bounds on the same slice length.
It does not prove that the entire contract implies this domain.
`conditional_evidence`, when present, binds a native sequence certificate
to the generated query, typed body, implementation, manifest, role and
contract rules. Unsupported expressions, exhausted budgets and missing
certificates confer no permission to publish. The existing signed lookup
replay still checks the computed index before redirection and both roles.
The generator traces each locally computed index through immutable copies
and proof conversions to the path at its definition. A later exit cannot
supply a premise for that earlier bound. General admission still needs
proof that the actual contract implies the lookup domain, with every
precondition conversion defined, and a separate public refinement check.

The maintained frame reader has an empty contract. Its existing local
proof also requires a native sequence certificate for a total lookup over
the signed request type and all slice lengths. The generator starts with
type ranges alone. Valid requests require exactly one read of the requested
byte and its unchanged value. Invalid requests require zero reads and the
specified negative sentinel. Computed-slot bounds apply to valid requests,
while evaluation, conversion and load safety apply to all executed paths.
The server regenerates this evidence before the existing frame checks.
It grants no modular assumption to layout or validator callers.

Run the independent query and publication controls with Z3 available.

```sh
python3 -B draft/build/server/tests/typed_index_vc_e2e.py \
  draft/build/server/target/debug/llmlang-server
```

### Shipped propositional certificates

The sequence verifier also publishes a bounded native certificate for a
freshly lowered query containing only supported Boolean declarations and
assertions. The payload binds the exact query digest and contains one
witness byte per valuation, indexing an assertion that is false for
that valuation. The checker validates the digest, complete coverage and
each assertion witness before caching or publishing the proof. Other
queries continue on their ordinary routes; the propositional checker
does not trust an imported run row.

The shipped `stdlib` dump contains two checked iterator certificates.
On a fresh daemon, the sequence verifier finds them in the imported
`verification_runs`, rechecks them against the current queries and
skips the corresponding Z3 checks. Eligible Alethe construction
certificates follow the same workspace lookup. Locally solved
verdict-only sequence checks can also reuse their run rows while
the owner-private provenance matches the whole row and current proof key.

Both workspace operations report `cache_stats.verification_runs` with
`package_rows`, `local_rows`, `certificates_rechecked`, and
`solver_checks_avoided`. The per-check `verification_run_reuse` entry
identifies the admitted run and the basis for reuse. A failed commit
reports the counters in its verification details.

Run the MCP regression with Boogie and Z3 installed. It captures Z3's
input to check which obligations reach the solver. Use the default server
for shipped proofs, append mutations and compound scan provenance. The quantified search certificate
and verdict-only SIMD load provenance controls require the separate
unified-conformance binary.

```sh
python3 -B draft/build/server/tests/package_certificates_target.py \
  draft/build/server/target/debug/llmlang-server \
  --conformance draft/build/server/target/debug/llmlang-server-conformance
```

### Requiring first-event evidence at preview and commit

For a dependency-free first-event package, add `"event_inventory":"inspect"`
to a normal verify_workspace request. Pass the returned
`event_inventory.digest` as the `event_inventory` field of commit_workspace
at that same workspace and revision. Both calls rebuild the inventory
before storing results. A preview can also supply a previous digest to
check applicability. A commit cannot use `inspect`. Omission preserves
ordinary behavior. This is a request-level requirement, so a client
requiring it must send the digest on every publication request.

The versioned profile `first-event-inventory/v1` requires a nonempty
roster of up to 64 local functions and 64 bindings, no entry point, no
process execution, no other solver route or platform premise and no
uncovered check. Each function must use the supported first iterator
event signature with parameter `value`, a single
`ensures first_iterator_event(value)` and a direct loop returning
`Some(item)`, returning `None` or continuing, then `None` on exhaustion.
A public binding must use the same contract. Every local function
contributes a body obligation, including unexported functions. Each
binding contributes a public refinement. Unknown or mixed profiles fail
with UnsupportedProfile. Ordinary verifier and issuer checks still apply.

The response binds the source, revision, exact manifest and ordered
obligations. Each item includes the original counterexample wire, its
query key, source identities, polarity, empty assumption list and either
a false assertion index for both possible input events or a checked
countermodel. EventCounterexample carries the rejected inventory under
`verification`. StaleEvidence means that the recomputed inventory differed
from the supplied digest. Neither error authorizes publication. Digests
identify content and do not authenticate the requester.

Build with the optional issuer-admission feature for the combined
development check, then run
`python3 -B draft/build/server/tests/event_inventory_target.py "$SERVER"`.
The issuer policy remains independently configured by the state owner.

### Guarding a provider at publication

For a workspace opened from a published snapshot, optionally pass
`provider_selection` to `commit_workspace`. Read the qualified free interface
from the base snapshot and the current draft through `inspect_spg`. Use
`find_functions_by_parameter_types` on the base with the same target to
obtain its selected implementation and public contract. Supply all fields
in the advertised schema. The outer revision must still be current.

| Field | Required meaning |
|---|---|
| base_snapshot | Exact workspace parent snapshot |
| interface_name, target | Qualified free interface, registered build target such as linux-x86_64 |
| base_impl_hash, base_contract_hash | Original target winner and public contract |
| interface_hash, contract_hash | Expected current interface and its public contract |
| policy | fresh, candidate or retained |

All modes resolve normal binding priority on the base and draft, require
an unchanged function signature hash and run ordinary commit verification.
Fresh accepts the resolved draft implementation. Candidate additionally
requires the original implementation to win. Retained also requires the
original interface revision. To prioritize an eligible lower row the
author must explicitly bind it in a separate change set first. No mode
adds rows, resolves a tie by order or substitutes for failed verification.
A stale revision, conflicting identity or ambiguous binding prevents
publication. An omitted guard preserves ordinary behavior. A null guard
is invalid. The optional response field of the same name identifies the
request, scoped revision, version hash, selected axes, implementation,
signature and provided contract. It is a response to this commit only.

### Requiring a Boolean replay during preview

An optional `required_boolean_replay` object on `verify_workspace` requires
a specific rechecked Boolean history entry before the server records a
preview. Supply the format `llmlang-bool-enumeration/v1` in `format` and
four lowercase 64-digit hexadecimal fields. Pin `implementation_hash`
and `obligation_hash` from the intended obligation, `run_id` from its
verification run and `query_digest` from the first 64 ASCII bytes of the
decoded certificate payload. Use an independently reviewed source for
these pins. The server still checks the requested workspace and revision.

A successful gated preview needs an otherwise successful verification
and exactly one matching verified sequence body check with a replayed
certificate. An ordinary solver result or regenerated certificate cannot
satisfy this requirement. Failure returns `RequiredEvidenceMissing`
before recording the preview. Normal verification and cache operations
can run before that check. Unknown formats and malformed pins are errors.
The gate applies only to that request, without changing commit policy or
the proof requirements for other obligations. Omit the field for the
ordinary preview behavior.

Run the [development target](tests/required_boolean_replay_target.py)
with the server executable as its argument, using the tools listed above.

### Exact obligation review

Pass `review_obligations` to `verify_workspace` for a stricter optional
commit. Use `state` for projected state mutation checks, or `remaining`
or `double_remaining` for finite `first_byte` traversals. The latter
profiles separately check the natural-number domain and strict decrease
of length minus cursor or twice that difference, in mathematical integers.
The original combined query still applies. At most 64 split goals share
a ten-second solver deadline. Unsupported shapes can fail the review.

Inspect `obligation_review.goals` for exact solver inputs and outcomes.
When `obligation_review.verified` is true, pass the returned
`required_obligations` object unchanged to `commit_workspace` with the
same workspace, revision and process-case setting. The pin covers the
stored program, report, runs and ordered review. A new preview can replace
it. Commit requires an intact preview, a VERIFIED ordinary report and a
matching regenerated roster. A mismatch raises `ObligationReviewFailed`.
Successful guarded commits return the regenerated review. Existing issuer
checks remain applicable. This local guard grants no proof authority and
does not change unguarded calls. Run
[the development test](tests/obligation_review_target.py) with the server
executable as its argument.

### Whole-CI cache statistics

Set `LLMLANG_CI_CACHE_JOURNAL` to an output file to record one
cache-statistics event per completed workspace verification (including
commit verification before later publication gates) and instrumented
native build verification. Required CI combines its three live server suites; the
independent optional process-case workflow reports separately. The
workflow summary and `llmlang-ci-cache-summary` artifact keep package
and local hits separate. A missing journal or failed suite makes the
total incomplete. The hit rate counts admitted run-history lookups
against actual attempts; unrelated checks and fixtures in other CI
suites are not a denominator. Direct Z3 starts exclude Boogie batches.
The optional journal field `history_misses` splits attempted misses into
`no_candidate` and `unadmitted_candidate`. The latter means at least one
matching history row reached the checker or local provenance test and
none was admitted. `secondary_hits` counts the subset of either group
then discharged by ordinary local receipt or certificate replay. The
remaining misses proceed to the solver path, where a deadline may still
prevent a start. These counters stay outside the public MCP response.
Recording and summarizing diagnostic counters do not gate merging.

For an exact obligation trace across a fresh proof, same-workspace reuse,
an independent workspace with a local receipt, and a cold import, run

```sh
python3 -B draft/build/server/tests/verification_history_misses.py \
  draft/build/server/target/debug/llmlang-server
```

See the [wave9 focused replay](../../reports/implementation-069-ci-history-misses.md)
for the coverage and interpretation of the counters.

#### Bounded proof identity diagnostics

With `LLMLANG_CI_CACHE_JOURNAL` set, the existing artifact also carries
the first 32 diagnostic events per verification. Set
`LLMLANG_CI_CACHE_TRACE=0` to retain only the original counters. For a
dedicated test daemon, `cold` or `negative` explicitly marks the fixture
intent. All other values mean unspecified. A miss or rejection alone
does not establish intent. Mixed-purpose daemons should stay unspecified.
Changes to environment variables can change conservative local proof
fingerprints. Keep the environment stable within each measured replay.

`tools/ci_cache_statistics.py` reports repeated keys, cross-job keys,
and later occurrences in the same daemon workspace. JSON includes route,
fixture intent, operation, decisions and outcomes. It retains up to
8,192 events per job and up to 12 example keys. It counts dropped,
unavailable, malformed and legacy detail separately. Counter totals and
admission still use the original verifier paths. See the
[focused example](../../reports/implementation-069-ci-proof-identities.md)
for identity definitions, limitations and reproduction.

### Apple Silicon file and stream I/O

Install the macOS Command Line Tools and make the native Rust toolchain,
Boogie, and Z3 available as described above. You can import the
[checked-in packages](../../packages/stdlib/README.md#available-backends)
or use a fresh server state directory to regenerate the unified release.

```sh
python3 draft/build/server/stdlib_io_packages.py \
  --state-dir /path/to/llmlang-state --server draft/build/server/target/debug/llmlang-server
```

The publisher imports `builtin` and `syscalls`, publishes `darwin_io`,
and authors the Linux and macOS bindings in one `stdlib` workspace.
Open `imports.json` at the printed `boundary_path` to inspect the
`system_library` provider for `libSystem`. Its functions refer directly
to the C symbols through `canonicalBody.foreign`.
Pin the printed `stdlib` version when authoring a package using `stdlib::io`.
Pass `"target": "macos-aarch64"` to `build_package` to build a hosted Mach-O
executable or Rust library.

If a preview daemon published an endpoint with only a PID, stop it before
running the updated client against that state directory. The replacement
publishes its process start time so the client can detect stale endpoints.

Run the file and stream integration checks from the repository root.

```sh
python3 draft/build/server/tests/macos_stdlib_io.py \
  draft/build/server/target/debug/llmlang-server
```

On Apple Silicon, run the separate unified receipt and variadic call
check with the conformance binary built from the same checkout. This
checks the exact SDK System provider, replay and changed-pin refusal,
then observes the created file mode and the minimum descriptor returned
by `fcntl`. The default command above exercises the shipped historical
stdlib path.

```sh
cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server --target-dir /tmp/llmlang-darwin-conformance
RUSTUP_TOOLCHAIN=1.85.1 python3 -B draft/build/server/tests/macos_stdlib_io.py --unified-variadic \
  /tmp/llmlang-darwin-conformance/debug/llmlang-server
```

### Contract verification tests

For properties stated in a checked contract, verify the correct implementation
and commit it. Mutate the implementation and check that `commit_workspace`
returns `VerificationFailed` with evidence for the violated obligation. A
runtime oracle is unnecessary for properties already covered by the proof.
Keep runtime tests for behavior outside the contract, such as ownership across
a native ABI boundary or thread cleanup.

### Integration run timings

Ordinary integration fixtures use the memory store. Restart and migration
fixtures explicitly choose the persistent store they exercise.

The MCP and native build integration suites write a new JSONL journal under
`draft/build/server/target/timings/` on each invocation. Set
`LLMLANG_TIMING_DIR` to choose another directory. CI uploads the journals
from both verification workflows even when a test step fails.

Each completed step includes its monotonic start, elapsed nanoseconds and
outcome. Records identify scenarios, MCP operations, verifier process
invocations by action, solver calls, and compiler and linker calls made by
the server. Under `mcp-stage`, edit timings separate request hashing,
candidate cloning, change application, validation and state persistence.
Commit separates verification, verification-history recording, archive
writing and publication; import separates package loading, snapshot
identity checks, validation and persistence. State staging and persistence
are separate, so copying an in-memory state is distinguishable from
saving it. The scenario and harness time includes any external commands
run by test fixtures. Boogie and its Z3 child are measured together.
The final summary includes call counts and inclusive step time, plus a
separate wall-time breakdown that assigns a nested interval to its most
specific measured category. An interrupted run still has the records
flushed before interruption. For other local commands, use the same
journal format through the command runner:

```sh
python3 -B draft/build/server/run_timing.py server-tests -- \
  cargo test --locked --manifest-path draft/build/server/Cargo.toml
```

### Run the daemon with systemd

Use the [system service template](llmlang-server.service.template) to run the
daemon at boot. Create or select a dedicated unprivileged user and group.
The template uses `llmlang` for both. Adjust `User` and `Group` if the host
uses other names.

Copy the template to a working file named `llmlang-server.service`. Set the
absolute path in `ExecStart` to the built server binary. The service user
must be able to read the packages and run the toolchain.
Adjust `--listen` if needed. The template uses loopback port 8765 and
selects the memory store. Workspaces and snapshot registrations expire when
the server stops. systemd keeps published packages and build artifacts in
the private `%S/llmlang-memory` directory, normally `/var/lib/llmlang-memory`.
An earlier JSON service catalog remains in `%S/llmlang`. To reopen it, set
`--state-store json` and `--state-dir "%S/llmlang"` in `ExecStart` and change
`StateDirectory` to `llmlang`. For SQLite, select `--state-store sqlite`
and use a separate directory, with `--state-dir` matching `StateDirectory`.

Create `/etc/llmlang-server.env` owned by root with mode `0600`. Set
`LLMLANG_MCP_TOKEN` to a generated token and give the same token to your MCP
clients. Set the tool paths explicitly if the tools are outside the service's
`PATH`. Use the host's actual values in this example.

```ini
LLMLANG_MCP_TOKEN=<generated-token>
BOOGIE=/absolute/path/to/boogie
Z3=/absolute/path/to/z3
RUSTC=/absolute/path/to/rustc
```

Install the adapted unit and start it.

```sh
sudo install -m 0644 llmlang-server.service /etc/systemd/system/llmlang-server.service
sudo systemd-analyze verify /etc/systemd/system/llmlang-server.service
sudo systemctl daemon-reload
sudo systemctl enable --now llmlang-server.service
sudo journalctl -u llmlang-server.service -n 50
```

Confirm the MCP connection with `tools/list` as shown below.

## Python MCP client

The bundled [client](mcp_client.py) uses the Python 3.10+ standard library.
Start the daemon separately, set `LLMLANG_MCP_TOKEN` in the client
environment to the daemon's token, and pass the MCP endpoint as `--url`.
Discover the current schemas and call tools by their advertised names.

```sh
url=http://127.0.0.1:8765/mcp
python3 draft/build/server/mcp_client.py tools/list --url "$url"
python3 draft/build/server/mcp_client.py tools/call \
  '{"name":"create_package","arguments":{"name":"demo","language_version":"0.1.0.0.0"}}' \
  --url "$url"
python3 draft/build/server/mcp_client.py resources/templates/list --url "$url"
```

The first argument is an MCP method. Pass `-` in place of the JSON object to
read parameters from stdin. Use `resources/read` with `{"uri":"…"}` to read
a resource. The client initializes the session automatically. The `initialize`
command displays the negotiated protocol version and server capabilities.
The CLI prints complete MCP results, including tool error results, to stdout.
It prints JSON-RPC errors to stderr and exits with status 1 for either kind
of error. Use `--timeout` to change the 180-second request timeout.

Pass `--state-dir PATH --server BIN` instead of `--url` to let the client
manage the daemon: it reuses the live endpoint discovered through the
state directory's endpoint file or starts a detached daemon from BIN whose
output goes to `<state-dir>/server.log`. The endpoint file records the
URL, process ID, state store (`memory`, `json`, or `sqlite`), and token
with owner-only mode `0600`.
[Endpoint discovery](../../docs/server.md#discover-the-daemon-endpoint)

Each invocation opens its own MCP session on the same daemon. For related
requests in the same session, import `connect_http` with `draft/build/server`
on Python's module search path.

```python
from mcp_client import connect_http

with connect_http("http://127.0.0.1:8765/mcp") as client:
    tools = client.request("tools/list")["tools"]
    result = client.call_tool("create_package", {
        "name": "demo", "language_version": "0.1.0.0.0",
    })
```

### Bounded Boolean sessions in the daemon

The `boolean_session` tool checks explicit Boolean clauses in memory.
This diagnostic has no authority to verify or publish a workspace. Use the
same running daemon for every call. Discover the profile first.

```sh
python3 -B draft/build/server/mcp_client.py --state-dir "$STATE" --server "$SERVER" tools/call \
  '{"name":"boolean_session","arguments":{"action":"capabilities"}}'
python3 -B draft/build/server/mcp_client.py --state-dir "$STATE" --server "$SERVER" tools/call \
  '{"name":"boolean_session","arguments":{"action":"start","profile":"bool-clause/v1","evidence":"model-or-false-indices/v1","rows":8,"commands":[{"declare":1},{"declare":2},{"declare":3},{"assert":[3]},{"check":[-3]}]}}'
```

In the same tool, submit `{"action":"resume","cursor":"…"}` or
`{"action":"cancel","cursor":"…"}` using the latest pending cursor.
A successful resume consumes it, even when the next slice is pending.
All connections share a single-principal daemon. Keep cursors local.
At most eight jobs can be pending. They expire 60 seconds from creation
and are discarded on restart. Each call searches at most four valuations.
Cancellation is cooperative between calls. Zero through 256 rows are
available for the whole job. Exhaustion returns `limit` without a verdict.

The [Rust API](../../src/server/boolean_session.rs) exposes
`llmlang_server::boolean_session::{Jobs, Request, Command}`.
A caller can keep a default Jobs instance and pass typed requests to
execute. MCP decodes the same request types. Provide exactly one of
`commands` or `wire`. A valid start echoes both forms and a digest of the
profile, evidence, ordered commands and total row budget. Wire is canonical
ASCII, one command per line separated by LF, without a final newline.

| Command | SMT-LIB fragment |
| --- | --- |
| `{"declare":1}` | `(declare-const b1 Bool)` |
| `{"assert":[1]}` | `(assert b1)` |
| `{"assert":[-1,2]}` | `(assert (or (not b1) b2))` |
| `"push"` or `"pop"` | `(push 1)` or `(pop 1)` |
| `{"check":[]}` | `(check-sat)` |
| `{"check":[1,-2]}` | `(check-sat-assuming (b1 (not b2)))` |

Declare b1 through bN in order first. Use at most eight variables, eight
signed literals per nonempty clause or assumption list, 64 commands and
8192 wire bytes. End with exactly one check. At least one assertion or
assumption must be active. Unsupported profiles, grammar or evidence
produce no verdict. Malformed requests can return an MCP tool error.
SAT returns a Boolean array in declaration order. UNSAT returns a
zero-based false clause index per valuation, b1 as the low bit. Number
active assertions first, then assumptions as unit clauses. The daemon
rechecks these witnesses with the existing Boolean certificate decoder.
The returned indices are specific to this diagnostic.

### Offline Boolean evidence inspection

Use Python 3.10+ from the repository root. The client reads one JSON object
from standard input and never contacts a daemon in this mode.

```sh
python3 -B draft/build/server/mcp_client.py --boolean-evidence capabilities
python3 -B draft/build/server/mcp_client.py --boolean-evidence check - < request.json
```

Supply exactly these fields.

* `profile` is `sequence-bool/v1`. The `wire` is the original ASCII sequence
  assertion stream with Boolean declarations before assertions, using
  true, false, names, not, binary equality and implication, and n-ary and/or
  with at least two arguments. Use the server's generated symbol names.
  Extra commands, options, comments and assumptions are unsupported.
  Both original and canonical streams must fit 8192 bytes.
* `expected` and `subject` each contain language_version,
  language_component_registry_digest, run_id, obligation_hash,
  verification_context_hash and implementation. Pin expected independently.
  Their equality cannot authenticate the supplied wire or prove source lowering.
* For `evidence` equal to `llmlang-bool-enumeration/v1`, supply `payload`
  as the decoded byte array of the shipped certificate. For
  `bool-assignment/v1`, supply a complete object of Boolean variable values.
  Set `rows` to a valuation budget from 0 through 256.

Exit zero means the proof refutes the assertions or the model satisfies them.
The key always identifies the original wire under the server's enumeration
format. Canonical text in the reply can have a different key. No result
grants verification, changes a workspace or authenticates package metadata.

The [typed Python API](boolean_evidence.py) also accepts a Query constructed
from a tuple of names and a tuple of assertion trees. For example, with
`draft/build/server` on the Python import path and an independently pinned
Subject named `pin`, use the following call.

```python
from boolean_evidence import Query, inspect, MODEL
from threading import Event

stop = Event()
q = Query(("x",), (("not", "x"),))
result = inspect(q, pin, pin, MODEL, {"x": False}, cancelled=stop.is_set)
```

Omitting wire uses the canonical export for identity. Supply the original
wire for an existing certificate. The API checks its typed correspondence.
Cancellation is cooperative at row boundaries and before returning success.

## Stdio bridge

The server is daemon-only over Streamable HTTP. For a client that uses
stdio, start the HTTP daemon separately and configure the client to launch
the bridge with the daemon's URL and token.

```sh
python3 draft/build/server/mcp_client.py --stdio --url http://127.0.0.1:8765/mcp
```

The bridge forwards MCP messages to the daemon over HTTP and closes the
session when stdin reaches EOF. A launcher that knows only a state
directory passes `--state-dir PATH --server BIN` in place of `--url`; the
bridge then ensures the daemon for that directory before forwarding stdio
traffic and discovers the replacement URL and token after a restart.
Several bridges and
[supervisors](../../docs/server.md#upgrade-through-mcp) can share one
daemon; each stdio peer gets its own MCP session.

## Package lifecycle

The `atomic_builtins.py` and `stdlib_io_packages.py` publishers connect
through the bundled client's daemon manager: pass `--state-dir PATH
--server BIN` and each script ensures the daemon for that directory, then
writes packages under the daemon's working directory. A manager-started
daemon uses the default memory store, so each publication is one-shot per
catalog; choose `json` or `sqlite` when starting your own daemon to retain
snapshot registrations after restart.

Use `tools/list` to discover the input and output schemas. Start with
`create_package` using `language_version: "0.1.0.0.0"`.
With `apply_change_set`, select a binding version and submit structured
contracts, implementations, interfaces, and bindings. A batch can refer to a
new object with `{"local":"its_request_id"}`. Use
`resources/templates/list` and `resources/read` to inspect a function, its
Content Hash, and its dependency links. For a complete example request, see
[the MCP integration test](tests/mcp_e2e.py).

`bind` and `unbind` take optional `arch` and `os` fields. Each defaults to `""`.
Their preconditions apply to that exact pair. All rows for a public
name in the version must refer to the same interface revision.

`apply_change_set` derives call compatibility obligations for the candidate
and validates it before advancing the revision. Each obligation records the
caller, callee, and caller-required contract. An obligation has no verification
outcome until it has been checked.
`verify_workspace` produces a preview and identifies unsupported obligations.
Pass `run_process_cases: true` to execute an entry point's finite behavioral
cases. [Executable contract verification](../../docs/server.md#verify-executable-contracts)
Workspaces persist across restart. `commit_workspace` verifies the exact
revision again. The historical server profile writes the source-backed package and per-table
debug ProtoJSON to `<state-dir>/packages/<package-name>/<binding-version>`.
A unified commit writes binary files to `<state-dir>/packages/<package-name>/@unified`.
Use `inspect_spg` to view decoded rows.

Both workspace operations return a `cache_stats` object for this
verification, with the same keys even when all counts are zero:

```json
{
  "generation": {"hits": 3, "misses": 0},
  "generation_disk": {"hits": 1, "misses": 0},
  "boogie_batches_started": 0,
  "direct_z3_checks_started": 0,
  "verdicts": {"hits": 1, "misses": 0},
  "certificates": {"generated": 0, "replayed": 0},
  "verification_runs": {
    "package_rows": 0, "local_rows": 1, "certificates_rechecked": 0,
    "solver_checks_avoided": 1, "package_solver_checks_avoided": 0,
    "lookups": {"hits": 1, "misses": 0}
  }
}
```

Generation counts lookups of prepared plans, projections and queries.
Each lookup contributes once. `generation_disk` reports the subset which
missed in memory and tried local storage. The server retains generated
call rows, scalar projections, Boogie function chunks and state composition
jobs in the private state directory under `generation-cache`. Each slot
holds up to 512 KiB of Protobuf data. Up to four successive groups of
three hex digits select candidate slots in a directory of 4,096 slots.
Admission checks the complete digest of the generator input key and
server image, plus the receipt integrity digest. Exhausted slots,
corruption or unavailable storage lead to regeneration. Full plans remain
in memory. Imported tables cannot populate this cache directly.

`boogie_batches_started` counts successful proof process starts, excluding
version probes. One batch can check many procedures. `direct_z3_checks_started`
counts direct checks separately. Both counters cover the verification
scope of the request, including provider checks. Neither counts work in
earlier edits or catalog recovery.

Verdicts count configured proof-cache lookups: a hit means the current
checker path accepted a cached result, possibly a reusable part of a
Boogie receipt; a miss means no applicable result at that lookup.
Cache-disabled paths do not count as misses. These are entry lookups, not
numbers of functions, obligations or solver invocations. Certificate
counts describe checked evidence reported as newly generated or replayed,
not raw imports, lookup attempts, or failures. On a rejected commit that
returns verification evidence, the same object is at
`verification.cache_stats`. These counters are response diagnostics and
are not added to package history or carried to the next request.

Each function row points to its canonical signature text in the
`function_signatures` table. The server stages shared signature rows in the
same Change Set as their functions and restores typed signatures for
verification and compilation.

A historical package contains the SPG manifest, table dumps and indexes, plus
`package.json` with the package name, selected binding version, optional entry point,
and snapshot ID used by this server. Import verifies the package, reconstructs
its identity, and registers the snapshot. Import dependencies before
importing a package that uses them. The manifest maps each dependency name
to one exact binding version. Both import and commit return the selected
version alongside the snapshot ID.

A unified package uses `package.pb`, `manifest.pb`, framed Protobuf dumps
and `<table>.index.pb`. Commit and import return `package_name`,
`version_hash` and `imports`. Open, inspect and build the current
publication by name. Save the `build_inputs` object returned by
`build_package`. To replay the build, repeat the request with the same
target and options and pass the complete object as `expected_build_inputs`.
The server compares the resolved packages, bindings, native artifacts,
language and compiler settings and generated source digest before
compiling. For replacement and individual replay checks, follow the
[unified authoring guide](../../docs/server.md#author-a-unified-profile-package).

Native imports validate storage, graph references and selected interfaces.
They report verification status `unchecked`.

`build_package` accepts `target: "linux-x86_64"` and resolves it to
`(arch = "x86_64", os = "linux")`. The server first tries an exact row,
then a row matching one dimension, then a row with both fields empty.
Two matching partial rows without an exact row produce `AmbiguousBinding`.
Native interface calls
retain their interface revision, version, and required contract. The server
resolves the implementation for the build target and records the selected
callee and binding context in the build's transient graph. A missing variant
for a required interface produces `MissingImplementation`. The compiler emits
only the functions reachable from the selected public bindings. For native
programs, the bound interface `<package>.main` selects an executable with
`main() -> ExitStatus` or `main(args: LaunchArgs) -> ExitStatus`. Launch
arguments retain their original Unix bytes. Supported interface-only
packages produce a Rust `rlib`.

Pass `runtime_profile: "independent"`
to require a freestanding executable. The build returns `UnsupportedProfile`
when the resolved program needs hosted facilities such as LLMLang OS
threads or POSIX thread adapters, or the requested artifact is a shared
library. With the default `runtime_profile: "auto"`, the backend selects
the runtime from the reachable functions. The independent profile
currently initializes only the launching OS thread's TLS.

### Callable and record declarations

Edition `2.5.8.1.1` accepts `async (input: I64) -> I64` and
`(input: I64) -> I64 effects(suspends)`. In an async body, use
`tools::compute(input).await` or the equivalent exact `call(...).await`
with an async provider. Compilation emits cold computations for these
direct calls. The executable entry must have an ordinary synchronous
signature. A call to a provider with `effects(suspends)` requires a
caller carrying the same declaration. Scheduler and stackful runtime
support are pending. Required proofs for effectful functions fail when
the verifier has no matching model.

Use `put_structure` with a qualified `name`, ordered `fields` and
`parents`, and `copy_policy` set to `copyable` or `forbidden`.
This edition uses the target C ABI layout
for every structure. A field is `{"name":"amount","type":"I64"}`. For an
embedded record, supply `{"struct_impl_hash":{"local":"inner"}}` as its
type in the ChangeSet, or supply an exact local declaration hash in place
of the local ID. Exact hashes can also name declarations in selected
dependencies. Canonical pins use `{"struct_impl_hash":"<digest>"}`.
On import, the graph checks declaration and type identities in by-value
dependency order and computes C sizes, alignments, padding, and offsets.
Use `bind_structure` with `expected_structure: null` for a new selection.
Replacing or unbinding a selection requires the current exact hash.
The workspace reports current selections in `structure_bindings`.
Use `Structure<records.Pair>` as an authored function type to select a
declaration from the candidate version or a pinned dependency. The
canonical signature stores `{"struct_impl_hash":"<digest>"}`. Rebinding
the name affects new authoring and preserves earlier signatures.

For a contract-free record, a factory can use
`{ record::records::Pair { first: 1, second: 2 } }` with result
`Structure<records.Pair>`. The saved body uses `Record_<digest>` and the
graph retains that exact dependency. Supply each member exactly once.
The compiler evaluates initializers in declaration order. Use
`value.first` for field access and
`{"borrow":"exclusive","type":"Structure<records.Pair>"}` for a mutable
record parameter. The shared parameter form uses `"borrow":"shared"`.
A write through a shared parameter is rejected during native compilation.

The native compiler checks moves and borrows with the Rust backend. It
derives Copy for a `copyable` record. Authoring and package admission
require all fields and parent subobjects of that record to be copyable.
Records with policy `forbidden` transfer ownership by value. Dependent
packages can use field projections and record literals for exact
revisions they can name. The same ownership and contract checks apply.
The build checks the backend's size,
alignment and offsets against the target layout from the package graph.
The supported record fields are scalars and other contract-free records.

`put_state_contract` accepts a `structure` contract with a single
`self` view or a `domain` contract with named roles. A role's shape is
`{"fields":[{"path":["balance"],"type":"I64"}]}` or an exact structure
reference. Set `contract_hash` on `put_structure` to attach a structure
contract whose view matches the declaration. Dependencies and local IDs
resolve before the change set is published.

A state rule declares `kind`, `check_boundary` and a typed predicate.
For example, the following invariant reads `self.balance` at operation
exit.

```json
{
  "kind": "invariant",
  "check_boundary": "operation_exit",
  "predicate": {
    "op": "binary",
    "operator": "ge",
    "left": {"op": "field", "role": "self", "path": ["balance"], "state": "current"},
    "right": {"op": "int", "value": 0}
  }
}
```

Invariants read `current` state. Transitions read `before` and `after`
state. The compatibility policy defaults to `static`. The current
profile type-checks and publishes these declarations. It can prove
invariants on a synchronous v15 constructor that returns a flat record.
Each field is initialized from an integer or Boolean literal, a matching
scalar parameter, or an immutable local. A local can copy a parameter,
an earlier local, or a Boolean or explicitly suffixed integer literal.
The verifier resolves each initializer to its literal or original
parameter and checks the resulting initial field values. An invalid
constructor reports the violating state and the exact rule. Mutable
locals, shadowing, explicit local type annotations, calls, and computed
expressions are outside this constructor profile. The native build verifies
the emitted functions again before compiling contracted records.
A constructor establishes the initial invariants. A transition rule's
before state is defined for mutation of an initialized receiver.

For a synchronous function with an exclusive `self`, a `Unit` result,
and sequential direct field assignments, the verifier proves invariants
and transition rules at their declared write or operation-exit
boundaries. The right-hand side can be a literal, a matching scalar
argument, or a read of a field of the same type. The verifier assumes
the entry invariants of the initialized receiver and checks all
eligible initial states. Reports record the read and write paths and
include before and after values for a failing proof. Write rules are
checked after each assignment, and operation-exit rules use the final
state. Transition rules use the state at the start of their interval.

Other uses, including calls that pass or return contracted state,
callbacks and embedded contracted records, require additional proof
support. Verification reports these checks as unsupported and blocks
commit. The report identifies the exact function, record revision,
contract, rule and declared boundary.

The verifier uses Z3 to check whether the invariants of each declared
static state contract admit a common state. Signed and unsigned field
variables have the ranges of their declared types, and predicate
arithmetic uses mathematical integers. The report contains a witness
for compatible rules or a set of conflicting rule hashes. A timeout or
unknown result blocks commit. Runtime compatibility is recorded as
deferred, and disabled compatibility is recorded as disabled. Each
individual rule remains due wherever it applies.

### Exact structure layouts

Edition `2.5.9.1.1` uses the v16 repository profile for structural
packages. Use the existing `put_structure` operation to declare the
logical record. Then use `put_structure_layout` with its exact
`structure` reference and `target_abi_profile` set to
`{"abi":"linux-x86_64-sysv","version":1}`. For example, the
`fields` array can contain `{"name":"port","options":[{"byte_order":"net"}]}`.
For an inline component, its option is
`{"layout_hash":{"local":"component_layout"}}`. Omitting scalar
options uses host order. The server checks unique field and option names
and computes the geometry and canonical layout hash.

`put_structure_type` takes the exact `layout` reference.
`bind_structure_type` selects that type with `chosen_type`, the qualified
record `name`, and the same `target_abi_profile`. Supply `expected_type`
as null for an initial selection or the prior exact type hash when
changing the selection. A local reference can refer to an operation
later in the same change set. Verification and commit admit the graph
and publish its typed rows. Reopening an imported workspace shows the
selected type in `structure_bindings`.

`put_state_contract` also accepts logical declarations in this edition.
Attach a structure contract with a `self` view through `put_structure`.
Exact domain role shapes use `struct_impl_hash` to refer to a logical
declaration, including when a predicate traverses an inline component.
Verification checks static invariant compatibility for each contract and
across embedded structures. The declaration and its transition rules survive
fresh import. Native state transitions and managed regions still require
the adopting execution model.

In the Linux x86-64 System V native profile, use
`Structure<package.Record>` in a target-specific signature and
`record::package::Record` for source construction. The server pins
the selected type in both places. The checked native profile supports
copyable records, fixed-width integer and Boolean values, named
construction, nested reads and scalar stores through an exclusive
record parameter. Ordinary field references, type mismatches, and
functions requiring cleanup or callable proofs are rejected.
On export, a record borrow uses a C pointer and retains
the selected layout. Valid C calls must supply live, correctly owned
storage for the duration of a borrow.

A parameterless factory can return one complete record literal with
attached structure invariants. Complete inline record literals supply the
logical values for each component and the enclosing record. Verification
checks each invariant at construction, recording the containing and
component type and layout pins at the exact component path.
The build rechecks this evidence before emission and encodes the fields
according to the selected layout. Computational initializers, stateful
receivers, and mutation of contracted fields require additional proof.

Use `call("implementation_hash", "required_contract_hash", ...)` to
call a synchronous source provider selected by a public Linux x86-64
binding in the caller's catalog, including pinned dependencies.
The required and provided contracts must be identical and empty.
Arguments can be scalars or owned copyable records. The derived call
obligation commits to the selected interface, version and target binding.

Verification and native lowering check selected layouts and their
inline dependencies for conflicts, including layouts reached only in
a callee body. The native MCP fixture rebuilds imported packages at O0
and O3. An independent C client checks the network-order bytes and
calls an export whose provider constructs a record in a pinned dependency.

### Qualified structure operations

In edition `2.5.8.1.1`, publish a method as an interface named
`package.Structure.operation` in the package that selects
`package.Structure`. Its provider has an exact first parameter named
`self`. Use a structure descriptor for ownership or a `shared` or
`exclusive` record borrow for the receiver. All target bindings for the
operation preserve the callable shape. Factories keep ordinary
package-level names.

```text
(self: {"borrow":"exclusive","type":"Structure<ledger.Entry>"}, amount: I64) -> I64
{
    self.amount = self.amount + amount;
    self.amount
}
```

Call the selected operation with an explicit receiver, for example
`ledger::Entry::add(&mut entry, 10i64)`. The ordinary call graph records
the provider and required contract. Receiver expressions evaluate once
before the remaining arguments. Native lowering enforces ownership
and borrow mode for the exact structure type. Loading
an older snapshot preserves its method and structure selections.

A dot call supplies the receiver according to the same signature.
`entry.add(10i64)` lowers to `ledger::Entry::add(&mut entry, 10i64)`
when `entry` has the selected exact record type. The compiler can
determine that type from a parameter, a local annotation or supported
initializer, an explicit field projection, or a call with a consistent
record result. It rejects a dot call with an unknown receiver type or
incompatible receiver mode. Both forms use the same selected binding
and call obligation. The dot form evaluates the receiver once before
the remaining arguments.

Use `bind_method(entry, "add")` to capture a receiver for an operation.
Invoke the local value with `call_bound(method, 10i64)`. Binding
evaluates the receiver once and acquires the operation's receiver
borrow or ownership at that point. An exclusive capture requires a
mutable bound variable for repeated calls. A consuming operation on a
non-copyable receiver consumes the bound value on invocation. Borrowed
captures follow native lifetimes. The compiled call uses the same
provider pin and required contract as the explicit and dot forms.
This profile accepts safe synchronous methods and statically known
local bound values.

The [associated operation fixture](tests/associated_operations_target.py)
checks shared, exclusive, and owned receivers, independent bound
receivers and shared views of one record, side-effecting receiver
expressions, package reload, and exact call obligations. It rejects
stale revisions, incompatible receiver modes, expired captures, and
reuse after consumption.

### Hosted threads and thread-local storage

Publish the Linux x86-64 `builtin` snapshot with
`python3 draft/build/server/atomic_builtins.py --state-dir /path/to/private/llmlang-state --server draft/build/server/target/debug/llmlang-server --host-threads`.
Pin the resulting snapshot in a package using edition `2.5.8.1.1`.

- `builtin::thread_spawn_i64(move || body)` transfers an owned entry.
  Captures must be transferable and valid for the worker lifetime.
  A start error carries the host's numeric error code when available.
- `builtin::thread_join_i64(handle)` consumes the handle and returns the
  worker result after thread exit. It reports self-join and worker panic.
  Dropping the handle allows the worker to finish independently.
- `builtin::thread_run_scoped_i64(|| entry, || parent)` starts one worker
  whose entry may borrow from the enclosing scope. The caller runs the
  parent callback and joins the worker before the scope exits.
- `builtin::thread_local_with_i64(|| initialize, |value| body)` borrows a
  single lazy `I64` slot per OS thread in the linked artifact. The
  initializer runs on the first successful access. Recursive
  initialization and access after slot teardown return errors. The
  callback returns an `I64` and cannot return the borrowed reference.

Direct join and scoped execution require synchronous bodies. The compiler
records these exact wrappers as trusted primitive assumptions. The
[hosted target fixture](tests/host_threads_target.py) tests source
authoring, dependency reimport, debug and optimized artifacts, and the
runtime boundary with a fault-injected POSIX start error. The hosted
[pthread adapters](#hosted-pthread-adapters) use the same OS thread
substrate. Independent native thread creation and general typed TLS
keys remain pending.

### Package constants

A ChangeSet can declare immutable package literals and closed enums.
Authored enum type signatures are available in edition `2.5.8.1.1`.

```json
[
  {"op": "put_constant", "id": "empty", "name": "example.Empty", "type": "I32", "value": "-1"},
  {"op": "put_enum", "id": "read_result", "name": "example.ReadResult", "copy_policy": "copyable",
   "variants": [{"name": "Eof", "payload": []}, {"name": "Bytes", "payload": ["U64"]}]}
]
```

Names are qualified and unique in the declaring package snapshot.
Use `put_enum` for new enums and `put_structure` for records.
The loader continues to accept previously published structure-backed enums.
Integer literal values use in-range canonical decimal strings. Boolean values use JSON
booleans. Enum variants are ordered and may have fixed-width integer or
`Bool` payloads. Use `constant::example::Empty` to reference the literal,
`Enum<example.ReadResult>` in an authored signature, and
`constant::example::ReadResult::Bytes(count)` to construct a variant.
The stored source and signatures pin exact declaration hashes. A record
field can reference an exact enum using a type descriptor such as
`{"constant_hash":{"local":"read_result"}}` in the same Change Set.
The workspace reports declarations in `constants`.

Every package includes `constants.dump` and `constants.index.json` in
repository profile v15. Constants are stored as typed Protobuf rows. MCP
exposes their logical declarations and exact identities.

### Unified interface declarations

The [conformance build](../../docs/server.md#author-a-unified-profile-package)
exercises the [unified SPG candidate](../library/README.md#unified-profile-candidate).
The ordinary server refuses unified authoring pending AG-3.
On a unified workspace, `put_interface` requires a qualified name, a public
contract and exactly one prototype. Pass `signature` in the same syntax as
`put_function`, or pin a stored signature with `function_signature_hash`.
The interface identity commits to the resulting signature hash. Different
interfaces may share a contract and declare different prototypes. Every
target binding must implement its interface's exact prototype.

```json
{
  "op": "put_interface",
  "id": "twice_interface",
  "name": "example.twice",
  "signature": "(value: I32) -> I32",
  "public_contract": {"local": "plain"}
}
```

An importer can retain a provider's prototype this way without declaring
a local implementation. Historical workspaces omit both prototype fields.

### Hosted C export

In edition `2.5.8.1.1`, declare an interface with `put_interface`,
bind a synchronous provider with a supported C signature, and add an
export declaration in the same ChangeSet.

```json
{
  "op": "put_export",
  "interface": {"local": "twice_interface"},
  "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_twice"}
}
```

The `exports` table has one row per binding version and interface.
The string columns `version_hash` and `interface_hash` form the
primary key and refer to `versions` and `interfaces`, respectively.
The required `declaration` object contains the ABI and symbol strings
and optionally a C signature. Replacing the export declaration
preserves the interface identity and the provider binding.
`remove_export` takes the same interface reference and removes its C
export. Repository profile v15 includes the export dump and index even when
the table is empty.

The hosted profile reserves the `llmlang_c_` prefix for
exported names to keep them distinct from host runtime symbols.

Build with `target: "linux-x86_64"` and `artifact_kind: "c_shared"`.
The result includes the ELF shared object in `artifact` and its C
header in `header`. Set `optimize: true` to compile with optimization.
Exports accept and return fixed-width integers, `Bool`, and eligible
records by value. Those records require copy policy `copyable`
throughout the embedded record graph. They have no
state contracts. Generated C tags use `llmlang_record_<digest>`, and
each C member uses `llmlang_field_<name>`. The header checks size,
alignment and offsets with C11 static assertions. Rust emits System V
calls for the same exact record types.

An optional `declaration.signature` selects C spellings by
parameter order and result. For example,
`{"parameters":["int","size_t"],"result":"ssize_t"}` requires
`(fd: I32, count: U64) -> I64` on this target. Use `null` for positions
that keep their default types. The server checks signedness, width and
parameter count against the provider and emits the same C spellings
in the header. An explicit parameter name is rejected when it shadows
a typedef needed by a later parameter in the C prototype.
The `int_ptr`, `void_ptr`, and `const_void_ptr` aliases
map `int *`, `void *`, and `const void *` to `CMutPtr<I32>`,
`CMutPtr<U8>`, and `CConstPtr<U8>` respectively. The `off_t` alias
requires `I64` and checks the signed 64-bit C type in the header.
The `mode_t` alias checks the unsigned 32-bit type and requires `U32`.
The `const_char_ptr` alias spells a `CConstPtr<U8>` as `const char *`.

A checked language failure or panic aborts the process at this boundary.

### Hosted C imports

For the historical v17 profile of edition `2.5.8.1.1`, use `put_import`
to declare a library provider. The unified candidate uses
[flat import rows](../library/README.md#unified-profile-candidate).
Author a function with a LLMLang `signature`, target, provided contract,
and `canonical_body.foreign` containing an import reference and a symbol.
Bind the implementation to a regular interface and call it in a
synchronous body. The Linux x86-64 System V profile supports concrete
signatures with `Bool`, fixed-width integers, and the same by-value C
records as exports. The server also accepts the earlier
`put_function.c_import` authoring form and validates its C type aliases
before storing the provider and foreign body.
[Import table and identity](../library/README.md#imports-and-function-bodies)
```json
{
  "abi": "linux-x86_64-sysv",
  "linkage": "static_archive",
  "library": "transform"
}
```

For a library symbol named `transform`, declare that name in the foreign body.
A C `int transform(int value)` prototype uses `(value: I32) -> I32`. The library
author supplies the matching C prototype and ensures the foreign call
observes its contract and returns without unwinding across the ABI.
Verification records the foreign boundary as an assumption.

The server resolves `library: "transform"` to `libtransform.a`. It searches
`<state-dir>/native-libraries/<target>/` first, then the absolute directories
in the daemon's `LIBRARY_PATH` in order. On native Linux x86-64 it also asks
the system C compiler for its default archive location. A build request
selects a target and a snapshot. The server checks the selected archive's
object format and the definition of each reached symbol. It binds each
import to its selected archive even when several archives define the
same C name. It selects the required archive members before linking the
host runtime. Use position-independent C objects when building a shared
library. Successful builds report the declarations used under
`native_imports`, keyed by LLMLang implementation hash.

The [import fixture](tests/c_import_target.py) links independently built
C archives and exercises a C call back into a named LLMLang export.
It round-trips mixed 16-byte and nested 24-byte records through the
System V ABI and runs an executable that imports `abs` from the host
libc archive. The fixture is part of `mcp_e2e.py`. Shared-library
imports remain pending.

#### Apple Silicon C imports

The `macos-aarch64-c` ABI selects the Apple Silicon target. These Change
Set operations share a provider declaration with any other functions from
`libSystem` and bind its C symbol `abs`.

```json
[
  {
    "op": "put_import",
    "id": "system",
    "provider": {
      "abi": "macos-aarch64-c",
      "linkage": "system_library",
      "library": "System"
    }
  },
  {
    "op": "put_function",
    "id": "abs",
    "signature": "unsafe (value: I32) -> I32",
    "arch": "aarch64",
    "os": "macos",
    "canonical_body": {"foreign": {"import": {"local": "system"}, "symbol": "abs"}},
    "provided_contract": {"local": "plain"}
  }
]
```

Use `static_archive` and the base `library` name for an arm64 Mach-O archive.
For example, install `libexample.a` under
`<state-dir>/native-libraries/macos-aarch64/` and declare `library: "example"`.
The compiler rejects
missing, mismatched, and ambiguous providers, including symbols referenced
by one archive and defined by another. For a `system_library`, the compiler
checks the symbol against that library in the macOS SDK. The generated
wrapper resolves the symbol from the same library at runtime.

The admitted signature types
include fixed-width integers, `Bool`, `F32`, `F64`, C pointers and
callbacks, and borrowed byte slices. By default a borrowed byte slice
expands to a pointer of the corresponding mutability followed by `size_t`.
Return types also support `Unit` and `AbiResult` (`intptr_t`).

An unsafe foreign function can declare a `foreign_abi` rule on its
provided contract. `pointer_only` lists zero-based scalar buffer parameter
positions to pass as pointers with no length argument. The caller must
satisfy the native function's storage and lifetime requirements.
`variadic_after` specifies the count of fixed LLMLang parameters for a C
variadic prototype. Supply already promoted scalar or pointer arguments in
the variadic positions. For example, `open` uses
`{"variadic_after": 2, "pointer_only": [0]}` and passes its creation mode
as an `I32` on Darwin. The two settings affect the C call ABI and leave the
signature of the LLMLang wrapper fixed.

A function imported from a macOS archive or an admitted system symbol may
declare one `foreign_effect` rule in its provided contract. The predicates
`acquire_descriptor`, `close_descriptor`, and `read_prefix` state that the
foreign implementation returns a new descriptor on nonnegative success,
consumes its descriptor argument regardless of outcome, or writes exactly
the returned prefix on a successful read. The compiler checks the associated
signature and the verifier records the declared effect as an external
assumption. Imports with an effect or borrowed byte slice require an
explicitly unsafe signature.

### Raw C pointers

Edition `2.5.8.1.1` accepts `CConstPtr<T>` and `CMutPtr<T>` in
synchronous function signatures and native source. They are nullable
pointers to a C scalar such as `I32` or `U8`. A C export uses the
corresponding `const int32_t *` or `uint8_t *` spelling. The target
size and alignment are eight bytes each. `CConstPtr<Void>` and
`CMutPtr<Void>` carry opaque C addresses. Cast to the actual pointee type
before accessing data or applying an element offset. A
`CMutPtr<CMutPtr<Void>>` represents `void **` for pointer output.
Pointer fields and pointers to aggregates remain pending.

For a synchronous selector with two parameters and a result of the same
raw C pointer type, the `ensures` predicate
`first_pointer_origin(candidate, fallback)` requires the exact candidate
pointer when non-null and the exact fallback pointer otherwise. The
checker follows null-test branches and requires each return to forward
a parameter directly. It checks every input nullness combination and
reports the two parameter origins when a branch disagrees. Pointer
validity, access permissions and the lifetime of the selected slot
remain obligations of the supplying context.

For the synchronous zero-argument `errno_location` provider, the
`current_errno_origin()` contract verifies the same selection over
the exact registered task and thread slot acquisition operations.
The verifier records their two runtime assumptions. The task slot
can be null outside a task and is valid for the active task interval.
The fallback is initialized, non-null and valid for the current OS
thread. A C caller uses the returned pointer within its originating
live context.

`reads_current_errno()` and `writes_current_errno(value)` verify safe
scalar access through the exact bound `libc::errno_location()` provider.
The checked body performs a single load, or stores its `I32` argument
once, in its synchronous call frame. The proof uses the selected
location's two runtime assumptions. Builds check the exact body
evidence before compiling code that reaches these providers, including
freshly imported snapshots. A movable fiber can call these safe scalar
interfaces through an exact binding whose provided contract matches
the public contract.

Use `c_null()` and `c_null_mut()` where the pointee type is known,
`c_is_null(p)` to test null, and `c_offset(p, elements)` for a signed
`I64` offset in elements. Cast a borrow when taking the address of an
LLMLang value. A write through a mutable pointer can initialize storage.

Raw dereference, pointer offsets, and calls through signatures with C
pointer operands or results require an explicit `unsafe { ... }` block.
In an unqualified signature, an unsafe block in the body also makes the
function unsafe to call. Edition `2.5.8.1.1` accepts explicit prefixes
for synchronous canonical signatures. Use `unsafe (x: I32) -> I32`
when callers must uphold additional premises, or `safe (x: I32) -> I32`
when the implementation establishes every premise of its local unsafe
operations. Both signatures require local unsafe blocks at unsafe
operations. Raw C pointer and kernel ABI signatures retain their unsafe
boundary. The prefix participates in signature identity. Unqualified
signatures retain their existing canonical spelling and hash.
For each access, the author of the unsafe block supplies provenance,
bounds, alignment, a valid initialized value for reads, lifetime, and
access permissions. For C exports, document which premises the C caller
must supply. The verifier records unsafe source as an assumption.

```text
(p: CConstPtr<I32>, index: I64) -> I32
{
    if c_is_null(p) { return -1i32; }
    unsafe { *c_offset(p, index) }
}
```

This function requires that any non-null pointer and index designate a
live, aligned, initialized `I32` in the same allocation. The
[C pointer fixture](tests/c_pointer_target.py) uses a separate C
compiler to check the generated prototypes, nullable arguments and
results, positive and negative offsets, and initialization through a
pointer across the hosted boundary. It also checks diagnostics for
unguarded operations and writes through a constant pointer.

For a call-scoped C heap buffer, the C caller supplies the live storage
and keeps the original allocation for release by its allocator. Any
interior pointer returned by the call is valid within that same
allocation's lifetime. The [callback fixture](tests/c_callback_target.py)
exercises this call chain and rejects LLMLang `Allocation<U8>` at the
C ABI. An owning C allocation boundary needs an admitted allocator
pair and a checked ownership and release contract.

### C function pointers and synchronous callbacks

In edition `2.5.8.1.1`, `CFunction<P1,...,R>` is a nullable pointer to a
function with the Linux x86-64 System V C ABI. The final type is the
result. Parameters and results may use C scalars or the supported raw
data pointers. Use `Unit` for a C `void` result. For example,
`CFunction<I32,I32,I32>` takes two integers and returns an integer, and
`CFunction<Unit>` takes zero arguments and returns no value.

C imports and exports accept these types as arguments and results.
The generated C header provides a function pointer typedef and checks
its size and alignment. Headers with callback typedefs declare the
System V calling convention on both the typedefs and the exports,
including scalar exports that C can pass back as callbacks. These
headers require a Linux x86-64 System V LP64 target and a C compiler
that supports the `sysv_abi` attribute.
In LLMLang, `None` represents a null pointer.
With `unsafe { c_invoke(callback, a, b) }`, the compiler evaluates the
pointer and arguments once in source order. The result is `Some(value)`
after the call or `None` for a null pointer.

The unsafe call requires a live function with the declared ABI and
prototype, valid operands, and a return that stays within the foreign
unwind boundary. The
[C callback fixture](tests/c_callback_target.py) retrieves a pointer
from an independently compiled archive, invokes it through LLMLang,
and forwards an LLMLang export supplied by the C driver back to the
archive as a synchronous callback. The fixture also tests null
pointers, data pointer operands, a void callback, and argument order.
Retained callback registrations and captured callback state remain
pending.

### Linux libc I/O and errno

Import the checked-in [libc package](../../packages/libc/README.md) and
its dependencies through MCP. The package uses the registered Linux
x86-64 `syscalls` catalog for kernel I/O and the `builtin` package
for target slot lookups and pthread entry points. The `libc` package
selects the current slot and provides ordinary scalar access.

Pin the published `libc` snapshot to call `libc::openat`, `libc::read`,
`libc::write`, `libc::pread`, `libc::pwrite`, `libc::close`, `libc::dup`,
`libc::dup3`, `libc::pipe2`, `libc::lseek`, `libc::ftruncate`, `libc::truncate`,
`libc::fsync`, or
`libc::errno_location` from an unsafe block. `syscalls` returns the raw kernel value. The libc bodies
convert an encoded error to positive `errno` and return `-1`. Success,
including a short transfer or EOF, preserves `errno`.

The Linux `lseek` adapter takes a signed offset and the native `SEEK_*`
origin. It returns the resulting offset and preserves `errno` on
success. The C header exposes `llmlang_c_lseek(int, off_t, int)`
with an `off_t` return.

The Linux `pread` adapter reads at a signed 64-bit offset through the
`pread64` binding. The C header exposes
`llmlang_c_pread(int, void *, size_t, off_t)`. The caller supplies a
writable buffer for the requested count. The call preserves the shared
file offset and returns the byte count, including zero at EOF. Success
preserves `errno`. Failure returns `-1` and sets the selected slot.
The corresponding `pwrite` adapter uses `pwrite64`. The C header
exposes `llmlang_c_pwrite(int, const void *, size_t, off_t)`.
The call consumes a readable buffer and returns the number of bytes
written, including any short count, without advancing the shared file
offset. An `O_APPEND` descriptor writes at EOF under Linux.
[Linux pread and pwrite semantics](https://man7.org/linux/man-pages/man2/pread.2.html)

The Linux `ftruncate` adapter resizes a writable regular file with a
signed 64-bit length and preserves the open file offset. The C header
exposes `llmlang_c_ftruncate(int, off_t)`. Success returns `0` and
preserves `errno`. A failure returns `-1` and sets the selected slot.
`llmlang_c_truncate(const char *, off_t)` uses the same convention and
resolves a readable NUL-terminated path on each call.
[Linux truncate and ftruncate semantics](https://man7.org/linux/man-pages/man2/truncate.2.html)

The C export `llmlang_c_openat(int, const char *, int, mode_t)` and
`libc::openat` require an explicit mode argument. The path must point
to readable NUL-terminated bytes for the call. The direct Linux syscall
uses the native directory descriptor and flags and consumes the low
16 bits of the mode. File creation uses the caller's umask. Success
returns a descriptor and preserves `errno`. Failure returns `-1` and
sets the selected `errno` slot. This synchronous boundary has no POSIX
cancellation point.

The Linux `close` adapter issues one syscall. Linux releases a valid
descriptor even if the operation reports `EINTR` or a late I/O error.
The adapter exposes that error without retrying the descriptor number.
[Linux close semantics](https://man7.org/linux/man-pages/man2/close.2.html)

The Linux `dup` adapter returns a new descriptor for the same open
file description. The file offset is shared and the new descriptor's
`FD_CLOEXEC` flag is clear. The C header exposes `llmlang_c_dup(int)`.
The Linux `dup3` adapter replaces a specified descriptor in one syscall.
It accepts zero or `O_CLOEXEC`. The C header exposes
`llmlang_c_dup3(int, int, int)`.
[Linux dup semantics](https://man7.org/linux/man-pages/man2/dup.2.html)

The Linux `pipe2` adapter takes a writable two-element descriptor array
and the native flags. `llmlang_c_pipe2(int *, int)` returns zero and
preserves errno on success. Both descriptors are created with the
requested nonblocking and close-on-exec flags in the same syscall.
On error it returns `-1`, sets the active errno slot and leaves the
array unchanged. [Linux pipe2 semantics](https://man7.org/linux/man-pages/man2/pipe.2.html)

The Linux `fsync` adapter borrows a descriptor. The C header exposes
`llmlang_c_fsync(int)`. The adapter issues one synchronous syscall to
request file data and metadata synchronization. It returns zero and
preserves errno on success. An error returns `-1` and sets the selected
slot. File offsets and ownership remain with the caller. A caller using
buffered C I/O must flush its stream separately. Synchronizing the
file's directory entry requires a separate directory operation.
[Linux fsync semantics](https://man7.org/linux/man-pages/man2/fsync.2.html)

Use `libc::errno_get()` and `libc::errno_set(value)` to read and write
the current slot without exposing a pointer. In an artifact that runs
the hosted local executor, each task starts with a zeroed slot and
keeps its slot across yields, nested await, and frame cleanup.
The scheduler and ordinary code outside tasks use the OS thread's
slot. All three accessors select the same storage. A raw pointer from
`errno_location` is valid only in its originating live context.

Build the labeled libc 57 snapshot using `artifact_kind: "c_shared"` for C. The
generated header provides `llmlang_c_openat`, `llmlang_c_read`,
`llmlang_c_write`, `llmlang_c_pread`, `llmlang_c_pwrite`, `llmlang_c_close`, `llmlang_c_lseek`,
`llmlang_c_ftruncate`, `llmlang_c_truncate`, `llmlang_c_dup`,
`llmlang_c_dup3`, `llmlang_c_pipe2`, `llmlang_c_fsync`, `llmlang_c_fchmod`,
`llmlang_c_pthread_create` and `llmlang_c_pthread_join`.
It also provides `llmlang_c_errno_location` and the
`LLMLANG_ERRNO` lvalue.
Define `LLMLANG_USE_LIBC_ERRNO` before including the generated header
and after including system headers to use `errno` for the same slot.
Hosted symbols are prefixed to coexist with the process's system libc.

Hosted executables and C shared libraries that use the errno context
link a common runtime provider. The `runtime_provider` build result
gives its ELF SONAME and artifact path. Keep the provider beside the
generated artifact when moving it. Each ordinary OS thread starts with
a logically zeroed slot and sees a stable address while the thread and provider
are live. A late-loaded provider can allocate storage on first lookup.
Neither the C declaration nor a pointer-origin check establishes that
a worker can enter an allocation-free or nonblocking interval. See the
[Linux entry checks](../../reports/implementation-080-errno-entry.md).
The [relocation fixture](tests/fixtures/libc_relocated_errno.c)
uses an independently compiled C loader at `O0` and `O3`. It checks
that loading fails if the provider is missing and that two relocated
libc shared objects use the same thread slot with the provider beside
them. The slot remains available through the second object after the
first object closes.

When the dispatcher enters a stackless task or a pinned
fiber, the provider selects that computation's slot.
LLMLang code and the generated C export see the same slot across a
synchronous callback through an independently linked library.
Independent executables set up the initial thread's TLS at Linux
`_start` before calling LLMLang code. The current independent runtime
covers the initial thread. Both unoptimized and optimized builds supply
the compiler's copy, fill, and comparison routines through the
freestanding startup code and link without a host libc.

The [libc target fixture](tests/libc_io_target.py) checks the selected
ELF provider, raw error versus libc error conversion, short transfers,
EOF, successful calls preserving `errno`, and two concurrently live
host threads with distinct addresses. It also checks a shared artifact
that contains both calling paths. After fresh import, it also builds
the independent executable at O0 and O3 and runs both artifacts with
no interpreter, dynamic dependency, or hosted runtime provider. The
same executable compares 4 KiB byte arrays from runtime input, using
the freestanding comparison routines to distinguish equality and a
mismatch near the start or at the last byte.

The [late-load C fixture](tests/fixtures/libc_late_loaded_tls.c) starts
two OS threads before loading the generated shared object and its
declared runtime provider. At `O0` and `O3`, each thread sees a
distinct, stable slot initialized to zero. A failing adapter call
changes the calling thread's slot and preserves the other thread's
slot and both host `errno` values.

The [shared errno fixture](tests/shared_errno_target.py)
checks the selector before and after suspension in stackless tasks and
pinned fibers. The hosted executable calls independently compiled C,
which calls the generated libc and a separate LLMLang callback library
in both optimization modes.
The [C header fixture](tests/fixtures/shared_errno_header.c) also
passes a C function pointer to the callback library, then re-enters
the library from that callback with a second live slot. It checks
that each callback sees and updates its selected slot. The C fixture
explicitly restores the outer slot after the inner callback and the
thread fallback after the outer callback. Host `errno` retains its
separate value.

### Hosted pthread adapters

The published `libc` package exposes `pthread_create` and `pthread_join`
to LLMLang and provides `llmlang_c_pthread_create` and
`llmlang_c_pthread_join` in its C header. These adapters and
`builtin::thread_spawn_i64` use the same hosted OS thread mechanism.
The generated C prototypes use `void *(*)(void *)` for the worker entry,
a `uint64_t` join token scoped to the loaded artifact, and `void **`
for the optional result output.

Pass null attributes for the supported default configuration. The
caller keeps the artifact loaded and the callback code and context
valid through worker completion. Start success writes a token. Join consumes
the token, waits for thread cleanup, and publishes the result. The caller
joins each successful start to release its runtime record. A null result
output discards the pointer value. When a worker returns a null pointer
and the caller supplies an output, a successful join writes that null
pointer and publishes the worker's writes. The
[C fixture](tests/fixtures/libc_pthread_null_result.c) checks this with
the generated libc header at `O0` and `O3`.

Failures return positive POSIX error numbers directly. Both adapters
preserve the caller's host and LLMLang `errno` slots. The hosted owned-thread boundary provides the same typed
start and wait to both C adapters and language threads. Self-join
returns `EDEADLK` and preserves the token for a different joiner.
The libc package authoring script publishes create policy using a staged hosted
thread handle. A failed start returns the host status (or `EAGAIN` if no
status is available) before registering a handle or changing the C output.
Registration consumes the staged handle and returns the registry ID that libc
writes to the output. The target runtime owns ID allocation, the hosted
callback transfer, and registry synchronization.
Detach, cancellation, custom attributes, and interoperability with
system `pthread_t` values remain outside this hosted profile.

The current hosted provider exposes the C create and join adapters through
`libc::pthread_create` and `libc::pthread_join`. Older hosted builtin snapshots
that declare `builtin.thread_pthread_create` or `builtin.thread_pthread_join`
are incompatible with this compiler. Migrate LLMLang calls to the equivalent
libc interface and update package pins before building. The libc C symbols,
signatures and result conventions remain the same.

The libc source publisher separates registry claim from blocking wait.
`thread::claim_registered(id)` requires an unsafe block and authority to
join the registered thread. It checks for a missing ID or self-join
before moving a unique join right out of the mutex-protected registry.
`thread::wait_claimed(claim)` consumes that right after the mutex has
been released. The claim remains on its original OS thread. Both
operations require a synchronous body. The ordinary libc body selects
the POSIX result and writes the caller's result pointer after a
successful wait.

The [thread adapter fixture](tests/pthread_target.py) checks C and
LLMLang starts in one shared object, per-thread `errno`, argument and
result publication, cleanup before join returns, and an injected
`EAGAIN` start failure. Its C worker checks a wait predicate after a
notification without work and a publication before the worker waits.

The concurrency probes also model a candidate atomic claim and result
publication for a future package registry. The claim probe checks that a
second contender cannot overwrite a winning claim. The publication probe
checks that acquiring the completed state observes the published result.
Both probes run with deliberately incorrect transitions to check the
counterexamples. The hosted registry still claims handles under a mutex.

### Local executor for stackless tasks

In edition `2.5.8.1.1`, the hosted `builtin` snapshot published with
`--host-threads` also provides two local executor operations.
`builtin::task_run_pair_i64(first, second)` takes two cold computations
with `I64` results. A synchronous LLMLang caller runs both on its OS
thread and receives `Some(TaskPairI64)` with `first` and `second` fields
after both frames have been dropped. The operation returns `None`
during reentry or inside a C export. An asynchronous body can call
`builtin::task_yield().await` to relinquish its interval once and resume
as the same task.

A FIFO readiness queue owns runnable rights. Each dispatch arms a new
wake generation before polling the continuation. A wake during the
poll records pending readiness for the dispatcher to commit. A
matching wake after parking enqueues the task. Duplicate, stale and
terminal wakes leave queue ownership intact. Polling and frame drops
run outside the queue lock.

The [local task fixture](tests/local_tasks_target.py) executes two
authored LLMLang computations after snapshot reimport, including cold
construction, ready nested await, two yields with live values, and
refused entry from C. The same fixture runs native protocol tests for
early and late wakes, an external waker, generation checks and frame
cleanup.

For cooperative cancellation, create a local `TaskCancel` with
`builtin::task_cancel_new()`. Supply one fresh control per computation to
`builtin::task_run_cancellable_pair_i64(&first_control, first, &second_control, second)`.
The call returns `Some(TaskPairOutcomeI64)`. Each field is `Some(I64)`
for a normal return or `None` for cancellation. The outer `None` indicates
a refused run, including a reused control, two uses of the same control,
reentry, or entry through the C ABI.

`builtin::task_cancel(&control)` sets a monotonic request and returns
whether it was newly accepted. An existing request remains visible
through `builtin::task_cancel_requested(&control)`. The dispatcher
checks before the first poll and after a suspended poll. A parked
computation becomes runnable for cleanup when cancellation is requested.
A poll that returns normally still supplies its value, including when a
request arrived while the poll or cleanup ran. The executor drops the
frame outside the queue lock before publishing its terminal outcome.

`builtin::task_completion(&control)` returns `Some(TaskCompletion)` after
the control is admitted, including after the executor has settled the task.
A fresh control has no completion view. Query the view by borrowing it with
`builtin::task_completion_is_ready(&completion)`. An accepted cancellation
request leaves the view pending until the frame has been destroyed. Multiple
views observe the same terminal state, while the result remains with the
pair executor. The view retains queue metadata without retaining the
computation or its result.

`builtin::task_completion_wait(&completion).await` returns immediately
when the task has settled, or suspends the waiter until terminal
publication. The target's queue checks readiness and registers the
waiter's waker under one lock. A new poll replaces the waker with the
current dispatch generation. Dropping the wait during cancellation
withdraws its registration. An await borrows the view, so callers may
await it again. The executor retains ownership of the result. The
caller must choose a target that can settle while the waiter is parked.
The wait observes a pending cancellation before registering or reporting
readiness, including a request recorded during the current execution interval.

`builtin::task_completion_wait_for(&completion, timeout_ms).await` uses
a monotonic deadline starting at the first poll. The timeout is a `U32`
number of milliseconds. The local queue parks only until the earliest
registered timer and uses the existing dispatch generation when waking
an expired waiter. A settled target returns `true` even if the deadline
is also due. Expiration returns `false` and leaves the target and its
result with the executor. The waiter checks cancellation before reporting
readiness or expiration. Cancellation settles the waiter and removes both
registrations.

`builtin::task_completion_wait_yield_for(&completion, timeout_ms).await`
uses the same deadline. It yields once when it first observes readiness,
then rechecks readiness before returning. A request to cancel the waiter
takes effect before the wait reports its outcome. Expiration before
readiness returns `false` without the extra yield. The wait leaves the
target's exclusive result claim with its owner.

`builtin::task_completion_block_for(&completion, timeout_ms)` borrows the
same view from an ordinary OS thread. The result is `Some(true)` for a
settled task, `Some(false)` when the monotonic timeout expires first, or
`None` from an active executor or foreign frame. A zero timeout checks
current readiness. Observing readiness leaves the result with its owner.

The fixture also checks cancellation before body entry, cancellation by
a sibling after a yield, a parked frame, repeated requests and a normal
return during cancellation. Scoped join handles and suspending cleanup
remain pending.

The [serialized execution fixture](tests/serialized_executor_target.py)
drives the pair from an ordinary LLMLang entry point. It records
disjoint authored execution intervals, a peer run while a sleeper is
pending, and either the sleeper's resumption or cleanup after
cancellation. Each task checks the driver's Linux thread ID through
`syscalls::gettid`.

### Local semaphores

Publish the hosted builtin with `--host-threads --local-condition`, then
pass the reported version to `local_semaphore_package.py --builtin-version`.
Pin the resulting `local_semaphore` package in the consumer.

`local_semaphore::new(initial)` takes a `U32` permit count and returns a
condition handle for tasks on one local executor. Use the semaphore
operations for all accesses to that handle. `acquire` waits for a permit
and takes it under the condition's lock. `try_acquire` checks the same
count without waiting for a permit. Both return `false` on a closed handle.
After a successful acquisition, the caller owns the permit and releases it
when its work settles.
`release` adds one permit and wakes one waiter. It returns `false` on a
closed handle or at the `U32` limit. `close` discards available permits and
wakes pending acquirers. Only the first close returns `true`.

The [MCP fixture](tests/local_semaphore_target.py) cancels a registered
waiter before and after notification. A competing task takes the only
published permit after cancellation cleanup. In the control without
cancellation, the original waiter takes the permit. A native build
refuses moving a computation that borrows a local semaphore to another
worker.

### Pinned stackful tasks

Publish the Linux x86-64 hosted builtin with `atomic_builtins.py
--state-dir /path/to/private/llmlang-state --server draft/build/server/target/debug/llmlang-server --pinned-fiber`. A synchronous LLMLang function can drive a pinned
fiber and a cold stackless peer with
`builtin::task_run_fiber_pair_i64(|| package::entry(), peer)`. The first
argument is a zero-argument closure calling one exact provider with
signature `() -> I64 effects(suspends)`. Only the declared suspendable
call chain can invoke `builtin::task_fiber_yield()`. The regular queue
drives both continuations and installs each task's own errno context.
The pair returns its results after both tasks settle.

The initial System V backend allocates a fixed stack with lower and upper
guard pages. It saves callee-preserved registers and floating-point
control across each yield. A stack is released after switching back to
the dispatcher. Admission returns `None` if allocation or the target
capability check fails, including when a hardware shadow stack is
active.

A synchronous function can also call
`builtin::task_run_cancellable_fiber_pair_i64(&fiber_control, || package::entry(), &peer_control, peer)`
with a fresh cancellation control for each task. A pre-cancelled fiber
releases its captures before running the provider. A started fiber can
park with `builtin::task_fiber_wait_cancel()`. The wait returns `true`
when its request is pending and `false` outside a controlled fiber.
`builtin::task_fiber_cancel_current()` exits through the declared
suspending call chain when a request is pending and returns `false`
otherwise. The provider can also return normally after a request.
Frame destructors see the fiber's own errno on the owning thread. The
dispatcher releases the task context and guarded stack before publishing
its outcome in `Option<TaskPairOutcomeI64>`.

A pinned driver can borrow one local completion view with an entry of the
form `|| package::entry(&view)`. The exact provider takes one
`TaskCompletionRef` and returns `I64` with `effects(suspends)`. The driver
keeps the borrow scoped until the fiber settles. Movable entries keep the
zero-argument form.

`builtin::task_fiber_wait_completion_for(completion, timeout_ms, force_ready_yield)`
uses the same readiness registration and monotonic deadline as a stackless
wait. `Ready` wins over `TimedOut` when both are observed together. A
pending cancellation returns `Cancelled` to the calling fiber, which can
take its explicit cancellation exit. `Unavailable` covers an inactive or
foreign fiber context, a movable fiber, or an active task-local borrow.
The forced-ready option yields once and rechecks before returning. The
completion view never takes the target's result.

Add `--stackful-timer` to the pinned builtin publisher to enable
`builtin::task_fiber_sleep_for(duration_ms)`. This suspending operation
is available in pinned and movable fibers. It starts a monotonic
millisecond deadline and returns `true` after it expires. Zero can
complete in the current interval. A pending cancellation returns `false`,
including after an early wake. An inactive fiber, foreign frame, or live
task-local borrow also returns `false`. The existing pinned profile
version remains available without the timer option.

Add `--mixed-movable-fiber` to publish
`builtin::task_run_movable_fiber_with_peer_i64(|| package::entry(), computation)`.
The driver takes a checked zero-argument movable entry and a transferable
stackless computation. It joins both on the two OS workers of one executor and
returns the fiber's value in `first` and the peer's value in `second`. Each task
can request its own handoff and keeps its own task-local state after resumption.
The driver has no cancellation handle. Use `--stackless-handoff` when the peer
needs to call `builtin::task_switch_worker()`.

A synchronous function can run a movable entry with
`builtin::task_run_movable_fiber_i64(|| package::entry())`.
After switching to the destination with `builtin::task_fiber_switch_worker()`,
the fiber may call `builtin::task_fiber_return_worker()` once to resume on its
original worker. The entry has signature `() -> I64 effects(suspends, movable)`. Its suspended
frames admit scalar parameters and results, scalar locals and calls to
explicitly movable direct providers. A frame can also call a directly
bound `safe (value: I64) -> I64` provider whose whole body
returns its parameter as `{ return value; }`.
Within the scalar profile, a shared reference to a local can be read with
`*borrowed`. An exclusive reference can also assign through `*borrowed`.
The checker follows these uses across statements and nested blocks. Both
arms of an `if` start with the state after its condition. A use after the
join requires that neither arm has crossed a potential suspension. This
lets a reference have its last use before a park even when the binding
remains in scope. Calls and compound assignments conservatively end the
availability of existing borrows. References cannot escape through a
result, alias, or argument. Resource owners, borrowed descriptors, and
offload receipts keep their separate restrictions.
`builtin::task_fiber_switch_worker()`
hands the same stack to the shared movable-task dispatcher. The stack
resumes on one validated destination OS thread, and the checkpoint
returns `true` there. It returns `false` on a pinned fiber or after the
one permitted handoff. Checked movable frames can also call
`builtin::task_fiber_yield()` before and after transfer. Each yield
resumes on the current owner. The driver returns `None` if target
admission fails before entry.

For cooperative cancellation after transfer, a synchronous function calls
`builtin::task_run_cancellable_movable_fiber_pair_i64(|| package::entry(), |request| package::request_cancel(request))`.
The runtime lends a `MovableFiberCancelRequestRef` to the requester on a
separate scoped OS thread after admission. The requester calls
`builtin::task_request_movable_fiber_cancel(request)` to wait for handoff
and record one request. The requester can instead call
`builtin::task_request_movable_fiber_cancel_after_return(request)` to
wait for ownership to return to the original worker. If the fiber
settles before the selected transition, the requester returns `false`.
Once the first handoff has happened, the original request operation
can still record cancellation after the fiber returns. Both operations
return `false` if cancellation has already been requested. The movable
entry can observe the request and return through its suspending frames. The scope
joins the requester and publishes both results after fiber cleanup.

`builtin::task_fiber_wait_cancel()` returns immediately for a ready
cancellation request. `builtin::task_fiber_wait_cancel_forced()` yields
once on the current owner if the first observation is ready, then
rechecks the request. A pending request parks through the same wait as
the fast form. Both refuse a call without an active cancellation
context, through a foreign frame, or during a live task-local borrow.

The [pinned-fiber fixture](tests/pinned_fiber_target.py) checks recursive
resumption, distinct task errno values, stack alignment, saved
floating-point controls, guarded overflow and frame cleanup on both
normal return and explicit cancellation.

Publish with `--host-threads --fiber-local` to enable two fixed task-local
`I64` values, each initialized to zero on first access. The callback reads or
assigns through its one scoped parameter and returns an `I64`.

```text
builtin::task_local_with_i64(|slot| {
    *slot = 42i64;
    *slot
})
```

Use `builtin::task_local_with_secondary_i64` with the same callback shape
to access the second slot. Both operations return `Result<I64, FiberLocalError>`.
Outside a task or during reentry into the same slot, the callback is skipped
and the call returns an error. A synchronous helper can access the other slot
while the first callback is active.
The callback must finish synchronously. Access through the scoped
parameter is limited to reading and assigning the dereferenced scalar.
Both values belong to the task and are retained after worker handoff.

Publish with `--host-threads --keyed-fiber-local` for named I64 and U32
slots. Declare the key with `put_constant`. For example, an I64 constant
`jobs.RETRIES` with value `0` supplies the initial task-local value.

```text
builtin::task_local_with_key_i64(constant::jobs::RETRIES, |slot| {
    *slot = 2i64;
    *slot
})
```

`builtin::task_local_with_key_u32` takes a U32 declaration and returns
`Result<U32, FiberLocalError>`. Two declarations with equal initial
values have distinct keys. Callers in different packages share a slot
when their references resolve to the same constant declaration in the
same task. Pass the declaration directly to preserve its exact binding.

Publish the hosted builtins with `--blocking-offload` to enable
`builtin::task_offload_i64(move || wrapper(arg)).await`. The zero-argument
`move` closure calls one synchronous `I64` function with scalar captures.
The synchronous LLMLang wrapper can call a scalar C import. The local pair
and the destination of a fixed movable pair each own a bounded pool that
runs the closure while the task is suspended. Pool admission failure or
submission without an active blocking dispatcher returns `None`.

On Linux x86-64, an admitted offload returns `Some(BlockingResultI64)`
with the call's `value` and captured `errno` when the call returns normally.
Use `task_offload_i64` for operations that write host C errno and
`task_offload_libc_i64` for operations that write the generated LLMLang
libc slot. Both require the same direct-call closure shape. The worker
clears the selected slot before entering the call and restores its
previous value after capture. The initiating task can apply the received
error in its own slot. Cancellation defers frame cleanup until the
worker settles. The [blocking offload fixture](tests/blocking_offload_target.py)
checks both errno sources through independently compiled C, with a
sibling releasing the host C call on the initiating thread.

The combined `--host-threads --pinned-fiber --blocking-offload` profile
also exposes `builtin::task_fiber_offload_libc_i64(move || wrapper(arg))`.
A checked movable fiber can match its receipt directly and read the
scalar `value` and `errno` fields. The closure transfers only arguments
accepted by a concrete synchronous scalar provider. The same provider
must pass the ordinary movable call checks if the fiber also invokes it
outside the offload boundary.

The fiber can submit only on its destination after committing a
handoff. The foreign call runs on a dedicated blocking worker. If
cancellation is recorded before the fiber takes its receipt, the fiber
returns from the operation with `None` after the worker settles and can
observe the request with `task_fiber_cancel_current`. The original
fiber's slot remains selected when its frames resume. The
[shared errno fixture](tests/shared_errno_target.py) checks the source
wrapper and the underlying native executor against the generated
shared object at `O0` and `O3`.

A movable fiber can keep the checked Linux file owner from
`match stdlib::io::stdin()` live across that operation. Within the
successful arm, `let descriptor = resource::get(&owner);` copies a
descriptor for a delegated scalar call and ends the borrow before the
fiber parks. The checker rejects other uses of that descriptor and
escape of the owner from the matched arm. The resource-specific
cleanup uses the existing consuming close on the fiber's normal
cancellation exit.

Publish with `--host-threads --stackless-handoff` to enable
`builtin::task_run_movable_i64(task)` and
`builtin::task_switch_worker().await`. The synchronous driver takes a cold
`I64` computation and returns its result after the destination worker has
joined. Admission failure returns `None`. One explicit switch returns
`true` after the computation resumes on the destination worker. A switch
in a local task or a second switch on the destination returns `false`.
The generated Rust requires the complete computation to satisfy `Send`.
After parking the computation, the source transfers the pinned frame and
its task-local errno slot together. The destination installs the slot
before polling. `builtin::task_run_movable_pair_i64(first, second)` admits
two such computations at once. Each starts on the source thread and can
switch once to the same destination. Admission closes at batch entry.
The driver waits for both tasks to settle, joins the destination worker,
and returns a `TaskPairI64` in input order. The existing local pair keeps
its cancellation and blocking offload controls on its owning thread.

Publish with `--host-threads --movable-scope` to admit cold computations
during a synchronous `builtin::task_run_movable_scope_i64(|scope| ...)` call.
The callback borrows the scope. It uses
`builtin::task_submit_movable_i64(scope, task)` to submit an owned
`I64` computation. Each admitted task starts on a worker and can switch
once to the second worker. The native backend checks that the computation
is `Send` and owns its captures or borrows static data.
`builtin::task_close_movable_admission(scope)` closes admission once and
leaves scheduled work intact. A submission after closure returns `false`
and drops the cold computation in the submitting context.
When the callback returns, the driver closes admission and joins both
workers after all admitted tasks settle. It returns the callback's value.
On targets that unwind, scope cleanup closes admission and requests child
cancellation under the same queue lock. The driver joins both workers before
the panic leaves the scope.
`builtin::task_submit_movable_i64` discards child results after cleanup.

Use `builtin::task_submit_movable_child_i64(scope, task)` to retain one
result handle for an admitted child. The handle can only live within the
admission callback. `builtin::task_movable_child_completion(&child)`
returns a readiness view that can be observed independently of the result.
The view uses the existing completion checks and asynchronous waits.
After cleanup, `builtin::task_take_movable_result_i64(&mut child)`
transfers the outcome once. It returns `Ok(None)` while pending,
`Ok(Some(Some(value)))` for normal completion, `Ok(Some(None))` for
cancellation, and `Err(TaskAlreadyJoined)` after the outcome is claimed.
Readiness remains observable after a claim. Scope exit discards unclaimed
outcomes.

`builtin::task_cancel_movable_child_i64(&child)` requests cancellation of
that child and returns `true` when it first records the request. A duplicate
request or a terminal child returns `false`. A parked child wakes for
cleanup; a running poll may still return normally. The scoped handle keeps
its exclusive result claim, and the scope remains open to new submissions.

`builtin::task_current_cancel_requested()` reads the active task's request
as `Some(false)` or `Some(true)`. The request stays set once recorded.
Calling outside a task or from a foreign frame returns `None`. The query
neither parks nor exits the task. An active poll can observe the request and
still finish with its ordinary return value.

An authored hosted stackless body can use
`builtin::task_cancel_checkpoint().await` to act on a pending request.
It returns `true` when the current task has no request and `false` when
the context cannot enter a checkpoint. With a recorded request, execution
stops at the await. The dispatcher drops the suspended frames, including
nested awaits, and publishes cancellation after any outstanding foreign
receipt and task cleanup settle. The caller observes a cancelled task
outcome through the existing result interface.

A same-executor asynchronous join needs a scope body that the dispatcher
can suspend and resume as the parent task. The current callback is
synchronous. The current submission path accepts `Send + 'static` frames,
so it cannot admit a frame that borrows a child handle from that callback.
An async scope body needs a lifetime tied to its exact scope, with the
scope retaining and settling its children before it releases the parent
frame. The first async scope can keep owned child captures.

`builtin::task_cancel_movable_scope(scope)` closes admission and requests
cancellation of admitted children under the same queue lock. It returns
`true` if admission closed or a child received a new request. An active
poll can continue to its next suspension or return. A parked child wakes
for cleanup on its owning worker. The driver joins both workers before
returning the callback's value.
[Stackless handoff fixture](tests/stackless_handoff_target.py)

Compiler built-ins use the `builtin__` prefix. The server returns
`ValidationFailed` for a direct reference outside the [`builtin` package](../../packages/builtin/README.md).
It checks every function body in the package and its dependencies, including
unbound implementations. The rule also covers scalar `fail` statements,
which are the canonical form of `builtin__fail`. Packages call the exported
`builtin` interfaces through bindings.

The compiler writes its Rust translation unit in a temporary directory and
removes the directory when compilation ends. Executables and libraries go
under `<state-dir>/artifacts/`. Package directories are read-only during
import and build.

The checked-in packages use repository profile `llmlang.spg.tables.v15`.
The [MCP supervisor](../../docs/server.md#upgrade-through-mcp) manages
daemon-capable releases only: a release whose daemon publishes the
endpoint file and shares it through the bundled daemon manager. Convert a
JSON catalog of formats 6 through 11 offline before handing the state
directory to the supervisor. For example, run
`llmlang-server --state-store json --state-dir PATH --migrate-v11-copy` on
a private offline copy of a v11 state directory to convert legacy snapshot
dependency pins. The command rewrites the copied catalog and managed
packages. State format 12 uses dependency versions. For standalone v10
package directories, import them with a v10 server in dependency order and
place copies under `<state-dir>/packages/<name>/<version>/` before
migrating the offline copy. The command returns the new snapshot IDs as
JSON. The same command updates older verification run rows in an offline
copy of a catalog with version-pinned dependencies.

The native backend collects built-in calls while lowering reachable functions.
A parameterless entry point reaching `builtin__syscall` can use a Linux
`_start` and `exit_group` when the reachable code needs no Rust `std`.
Programs using `LaunchArgs` or built-ins backed by `std` use the Rust entry
point. The Linux entry point sets `SIGPIPE` to ignored so writes to closed
pipes return `EPIPE`.

For executables, `build_package` returns `debug_artifact` alongside
`artifact`. The stripped ELF uses `.gnu_debuglink` to find the adjacent
debug file. Set `OBJCOPY` to select another executable providing GNU
`objcopy` options. The native integration test also uses `readelf`.

#### Experimental pinned countdown

For hosted Linux x86-64 executables in edition `2.5.8.1.1`, the optional
`pinned_heavy_loop` field of `build_package` names a fully qualified
provider export. Launch it once from `main` with
`builtin::task_run_cancellable_fiber_pair_i64` and a zero-argument
closure that calls that provider directly. The launch must be outside
repeating control flow, including a `while` condition. A launch inside
a loop cannot establish single placement even if its call site is
unique. Other ordinary launches can still run inside loops.

The provider must be a safe, pinned `() -> I64 effects(suspends)` body
with an `I64` literal result. Checked `U64` loops start at a literal,
count down to zero or up to an exclusive literal bound, and use a
unit step. The compiler recognizes one loop, two sequential loops or
a pair of nested loops with distinct counters. For rotating policies
it checks the CPU budget at counter multiples of 64 and at every outer
backedge when a short inner loop could miss the check.

The optional `pinned_heavy_quantum_ns` build field accepts the
exact integers `100000` and `200000` with a selected `pinned_heavy_loop`.
The experimental default remains `200000` nanoseconds. Other values and
body shapes are rejected. Admission checks that the native per-thread
CPU clock supports the selected budget. Omitting `pinned_heavy_loop`
selects the ordinary pinned scheduler and preserves its artifact path.
The alternate budget has a distinct artifact path.

With a selected `pinned_heavy_loop`, `pinned_heavy_policy` accepts
`fifo`, `uniform`, or `fair-share`. FIFO emits no loop checkpoint and rejects
an explicit quantum. Uniform and fair-share use the same
bounded CPU quantum choices. This launcher always uses one pinned
worker and one heavy permit. Fair-share uses the executor's single
group with weight one. Each explicit policy has a distinct artifact
path. Omitting the policy preserves the existing countdown launch
and artifact path.

## Native atomics

Edition `2.5.8.1.1` supports `Atomic<T>` and the shared parameter type
`AtomicRef<T>` for `Bool` and signed and unsigned 8-, 16-, 32- and
64-bit integers on Linux x86-64. Publish the exact wrapper package through
the running daemon, then add its returned snapshot ID as the
`builtin` dependency of the caller.

```sh
python3 -B draft/build/server/atomic_builtins.py \
  --state-dir /path/to/private/llmlang-state \
  --server draft/build/server/target/debug/llmlang-server
```

In source, `builtin::atomic_new_u32(0u32)` constructs an owned cell.
Use `builtin::atomic_store_u32(&cell, 1u32, Release)` and
`builtin::atomic_load_u32(&cell, Acquire)` for shared access. The
operation family includes exchange, wrapping integer add and subtract,
bitwise fetch operations, integer min and max, strong and weak compare
exchange, and fences. `AtomicCompare<T>` exposes `observed` and `success`.
A failed comparison performs no write.

Order arguments are contextual literals spelled `Relaxed`, `Acquire`,
`Release`, `AcqRel` or `SeqCst`. The server validates allowed positions
and success/failure pairs when it resolves a call. It checks the wrapper
signature, body, contract and target against the registered implementation
identity. The verifier records the selected wrappers as primitive
assumptions. Ordinary LLMLang programs access cells through shared
references to naturally aligned backend storage. A raw pointer or
overlapping memory view cannot supply this reference.

The native integration test checks LLVM load, store, RMW and comparison
widths and alignments and x86 `xadd` and `cmpxchg` encodings at both
optimization levels. It checks wrapping arithmetic and failed comparisons,
and compares finite host-thread store-buffering observations with the
bounded source model. General preservation of semantic dependency cycles
under LLVM optimization and LLMLang synchronization boundaries for thread
handoff, join, locks and channels are pending.

## Bounded source memory model

`memory_model.explore(Fixture(...))` checks the proposed ADR-052 behavior
for a bounded execution path. Each thread supplies an ordered list of typed
events. Each location identifies an allocation and an exact byte range.
Atomic accesses use aligned 1-, 2-, 4- or 8-byte integer storage. The
fixture can describe a guard, a value that depends on a read, or another
read-to-write dependency for a selected control or address path.
Explicit synchronization inputs connect boundary events.

The model enumerates each modification order (`mo`) and exact read source
(`rf`). It records sequenced-before (`sb`), synchronizes-with (`sw`),
happens-before (`hb`) and one valid sequentially consistent order per
witness. Compare exchange records the observed value and success or failure.
Race witnesses keep their event relations and report the conflicting pair.
Defined ordinary reads assemble the latest visible writes byte by byte.

The fixture bound is 12 events and 12 locations with at most 20,000
candidate executions. The search applies sequenced-before write coherence
while enumerating modification orders. For a given object it explores all
orders that preserve the sequence of writes in each thread. The supported
inputs are fixed execution paths,
including explicit guard conditions. The model reports unsupported
fixtures for ordered phase transitions between atomic and ordinary views
of the same storage and for uninitialized ordinary reads. Allocation
lifetime changes remain pending.

The server extracts one straight-line `thread_run_scoped_i64` call over
separately declared local `I64` atomic cells for an ordinary result
guarantee, with at most six atomic events in the two threads. It checks
named loads, literal stores, fetch-add with a literal delta, strong and
weak compare exchange with literal operands, standalone fences,
checked result arithmetic, and the declared start-failure value. The
successful result may also use one named I64 observation copied to a
caller-owned scalar as the parent closure's last statement. The worker
must return a named observation in this form. The SC order covers SC
atomics and fences, including the coherence constraints that connect
them through weaker atomic operations. The
[store-buffering fixture](tests/host_threads_target.py) compares exact
outcome sets and selected witnesses with the Python reference model.
The fetch-add orders in this profile are Relaxed,
Acquire, Release, AcqRel, and SeqCst. A fetch-add wraps at 64 bits. Its
named result observes the immediately preceding write in modification
order. A successful comparison adds one RMW to modification order. Its
write depends on the read that establishes the comparison's success. A
mismatched or spuriously failing comparison uses its failure ordering,
and its witness records the read without a write.
A named comparison result exposes `.observed` in the worker's result
arithmetic and `.success` as a condition selecting a result expression.
Both fields can be bound to immutable locals. The model evaluates both
fields from the same atomic event. Result arms contain only expressions
in the supported arithmetic and observation fragment.
A store can also use the value of an earlier named atomic load from the
same thread, with an optional addition or subtraction of a signed I64
literal. An addition accepts the literal on either side. A subtraction
uses the load value as its left operand. The model follows the load's
read-from source, excludes cyclic value dependencies, and rejects the
proof if the store arithmetic can overflow in a modeled execution.
Other store operand arithmetic and conditional atomic effects lie outside
this profile.
The model derives fence synchronization through the publication
read-from link and retains each fence's position in the thread. The source
verifier supports the Release and Acquire fence orders.
A separate profile checks local I32 atomics with named loads, literal
stores, and named literal-delta fetch-add with Relaxed, Acquire,
Release, AcqRel, or SeqCst ordering.
Fetch-add wraps at 32 bits and returns its predecessor's value. The
worker returns one
observation or adds two observations, each explicitly widened with
`as I64`. The model checks I32 literal
bounds, records 32-bit observation bits, and sign-extends the result.
Mixed cell widths require another proof profile.

This proof depends on the exact selected Linux x86-64 primitive bindings.
A rejected guarantee reports the model's exact read-from witness. Other
source shapes require a supported model to pass the verification gate.

The native server evaluates this profile in Rust and stores local receipts
for successful checks. The bounded Python model is an independent oracle for
the hosted atomics integration fixture and the unittest suite below.

The [witness ledger](tests/fixtures/adr_052_witnesses.jsonl) records the
complete outcomes and read-source and modification-order witnesses for
28 named fixtures. The tests compare the matching weak-order cases with
the [RT-04 Z3 and cvc5 ledger](../../../research/language-design/RT-04/atomic-rmw-fences/results.json)
and compare 256 SC load/store layouts with an independent interleaving
enumerator. The comparison and replay passed with Python 3.12.14,
Z3 4.13.3 and cvc5 1.4.2.

```sh
python3 -B -m unittest draft.build.server.tests.test_memory_model
python3 -B -m draft.build.server.tests.test_memory_model --witnesses > /tmp/adr_052_witnesses.jsonl
cmp /tmp/adr_052_witnesses.jsonl draft/build/server/tests/fixtures/adr_052_witnesses.jsonl
```

## Verification

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml
cargo test --locked --manifest-path draft/build/server/Cargo.toml
cargo build --locked --manifest-path draft/build/server/Cargo.toml
python3 -B draft/build/server/tests/mcp_transport_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/mcp_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server
```

The transport test checks the HTTP daemon and the client's HTTP bridge
without Boogie or Z3.
The verifier test uses Boogie and Z3 and checks publication, import, and compilation.
Pass `--suite authoring`, `--suite numeric`, `--suite abi`, `--suite io`,
or `--suite scheduling` to `mcp_e2e.py` to run a single CI group; omit the
option to run all groups.
The native test imports packages, builds artifacts, and executes the binaries.
For edition `2.5.8.1.1`, the MCP test covers exact and interface-bound async calls,
versioned structure signatures and dependency pins, state contract authoring
and reimport, native record construction and field access, and hosted C export
in debug and optimized builds. The SPG graph test checks a nested C record
against an independently compiled C17 fixture. The test target is Linux
x86-64 System V. The implementation was checked with Rust 1.85.1,
GCC 14.2.0, GNU Binutils 2.44, Boogie 3.5.5 and Z3 4.13.3.
The C export test passes and returns a mixed integer/floating record and
a larger nested record. A C17 client covers direct links and dynamic symbol
resolution. Compiling the generated header with packed records is rejected
by its layout assertions. Calls using `int`, `size_t` and `ssize_t`
exercise negative values and the unsigned upper bound.

For an upgrade test, provide a daemon-capable executable for the previous
release, the current executable, and the previous checkout's `draft`
directory. The suite seeds the catalog through the bundled daemon manager,
so the previous release must publish the endpoint file. Pass
`--old-format 11` for the daemon-era route (the default); earlier formats
migrate offline with `--migrate-vN-copy` and do not seed this suite. When
no separate previous build is available, pass the current executable and
the repository's `draft` directory for both positions.

```sh
python3 -B draft/build/server/tests/mcp_upgrade_e2e.py \
  draft/build/server/target/debug/llmlang-server \
  draft/build/server/target/debug/llmlang-server draft
```

## Local publication of conditional claims

The optional Python [premise authority](premise_authority.py) lets a local
operator publish and withdraw endorsements of a server-verified scalar
snapshot. Use Python 3.11+ with cryptography 41+ and a private directory.
Use an initialized [MCP client](mcp_client.py) connected to your trusted
server. The following calls run **commit_workspace**, which publishes
the ordinary package before any endorsements. The authority only controls
the additional claim ledger. It cannot block or revoke an SPG package.

```python
import premise_authority as a

a.initialize(path, trusted_public_keys, quorum=2)  # once per policy
events = a.capture(client, workspace_id, revision)
claim, roles = a.register(path, events)
# Each independent issuer reviews the full events and recomputes a.subjects(events).
# For each approved obligation it returns the hex signature of a.ballot(claim, oid, True).
for oid, public_key, approve, signature in incoming_votes:
    a.submit(path, claim, oid, public_key, approve, signature)
preview = a.decide(path, claim)
publication = a.decide(path, claim, publish=True)
a.revoke(path, retired_public_key)
current = a.decide(path, claim)
```

The operator owns the database, trusted connection, event capture and
registration. Never ingest user-supplied events or databases. Protect
against rollback and unauthorized writes at the OS level. Use raw Ed25519
public keys in lowercase hex. Each ballot covers the complete transcript
digest and exact obligation. Every call and every non-root body needs the
configured number of distinct active approvals. Any active signed objection
vetoes publication. An issuer can object after granting. Removal of that
issuer permanently excludes both votes. Operations serialize in SQLite.
Treat errors and absent receipts as refusal. Check the exact receipt ID in
`current["history"]` and require `active` at use time. A later quorum may
issue another receipt but cannot reactivate a withdrawn signature.

This profile requires one binding, an acyclic connected graph of ordinary
portable scalar calls within one package, and a successful legacy solver
report whose preview runs survive in the committed snapshot. The local
verdict trusts the server and its solver. No independent theorem checking,
strict certificate admission, external revocation distribution or guarantee
about votes withheld from this local store is provided. Run the integration
test from the repository root with the server dependencies above and
`SERVER=/absolute/path/to/llmlang-server python3 -B draft/build/server/tests/test_premise_authority.py`.

### Local Linux shared-library reuse

Set `LLMLANG_FIXED_TOOLCHAIN_CACHE=1` at daemon startup only on a trusted
fixed build image. Keep rustc, its sysroot, system libraries, linker,
compiler wrappers, flags supplied through the environment and search
paths immutable until restart. Use the default (off) for mutable hosts,
path-sensitive tools or tools with required per-launch side effects.
Restart to flush entries before any environment change.

For Linux x86-64 C shared builds without a separate runtime provider,
the server still validates the snapshot, lowers calls and stages the
currently installed archives on every request. After this step it can
reuse the generated ELF in memory, scoped by state directory, emitted
source, compiler program and flags and ordered staged library names and
bytes. The enabled compiler runs in the staging directory with relative
source name `package.rs` so temporary paths do not enter panic locations.
The default route still passes the absolute source path. The two most recent
insertions are retained in FIFO order, at most 16 MiB
per artifact. Concurrent misses may compile twice. Published files are
never cache inputs. Header generation and the normal publication path
still run. Timing journal category `native-action` reports key computation
and either hit (restore) or miss (including rustc) with the action digest. This gives no proof
credit and leaves verification status unchanged.

### Private Linux native action exchange

The optional [RUSTC adapter](native_action_exchange.py) shares one backend
action between trusted local daemons on a fixed Linux x86-64 build image.
It recognizes the optimized single-static-import C shared command emitted
by this server. All other commands use the configured compiler directly.
Keep the process-local cache off so a local hit cannot skip authorization.
The server still checks packages, resolves archives, generates the header
and publishes the build. Only the complete compiler ELF crosses the
exchange. No proof or caller authority is transferred.

Start the adapter with `--serve DIRECTORY` in a new owner-only directory.
It listens on IPv4 loopback and writes its ephemeral port to `port`.
Give each daemon a distinct private file of 32 random bytes and place a
copy under `DIRECTORY/peers/<id>`, where id is the lowercase SHA-256 hex
digest of those bytes. Keep the directory private to the trusted operator.
Supply `policy.json` with arrays `readers` and `publishers` containing
admitted ids. Replace that file atomically. A producer needs both roles
to populate a miss. Each authenticated lookup checks the current reader
and the original publisher. Removing a role denies reuse, and restoring
the role explicitly reauthorizes existing entries. Restart to clear all
eight FIFO slots. Concurrent offers preserve the first complete entry.

Set these environment variables separately for each server.

| Setting | Value |
| --- | --- |
| RUSTC | Absolute path of the executable adapter |
| LLMLANG_ACTION_DIR | Absolute exchange directory |
| LLMLANG_ACTION_KEY | The daemon's private file |
| LLMLANG_ACTION_COMPILER | Absolute backend executable path |
| LLMLANG_ACTION_IMAGE | Lowercase SHA-256 of the operator's fixed build image inventory |
| LLMLANG_ACTION_REGISTRY | Optional ordered registry TOML to compare against the checkout |
| LLMLANG_ACTION_JOURNAL | Optional private append-only diagnostic path |

Use an immutable checkout and a fixed PATH, sysroot, loader, linker,
compiler dependencies and startup files. The adapter hashes the server,
launcher, compiler, emitted Rust, command and staged library inputs and
binds the operator-supplied image digest. It does not enforce image
immutability. Eligible compiles run with only PATH and LC_ALL=C and a
relative source name. Registry mismatch, role denial and revoked entries
compile locally without publication. Transport or integrity errors fail
the build. Artifacts larger than 16 MiB stay local.

The exchange uses standard-library HMAC-SHA256 with fresh challenges for
both directions. Transport is local and unencrypted. Use only on a
trusted single-user machine with private storage and trusted publishers.
A publisher can supply executable bytes. This profile supplies no isolation
against hostile local processes, no distributed trust service and no
multi-host transport. See the [controlled trial](../../../research/toolchain-and-collaboration/RT-11/PRIVATE-ACTION-EXCHANGE-01/protocol.md)
for the scope and executable test setup.

## Optional issuer review at package commit and build

The experimental `issuer-admission` Cargo feature adds an owner-configured
review step to the ordinary MCP server. It is disabled by default. It uses
[the Rust consumer](../../src/server/issuer_admission.rs) and [the owner
API](issuer_admission.py). It does not change the language or adopt a new
proof policy. It requires a private, new state directory, one binding, a
connected acyclic graph of local scalar calls, a verified solver report
and no package dependencies. Other profiles cannot be committed in that
state. Keep unrelated work in ordinary state directories.

Build and test from the repository root with the usual verifier tools
and Python 3.11+ with cryptography 41+ for the administration client.

~~~sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features issuer-admission --bin llmlang-server
ISSUER_SERVER="$PWD/draft/build/server/target/debug/llmlang-server" python3 -B draft/build/server/tests/test_issuer_admission.py
~~~

With `draft/build/server` on the Python module path, the owner provisions
the **new** directory before starting any server.

~~~python
import issuer_admission as gate

policy = gate.initialize(state, public_keys, quorum=2)
~~~

Use distinct lowercase hexadecimal Ed25519 public keys. Preserve both
`issuer-policy` and `issuers.sqlite3` with the state. Use a persistent
JSON or SQLite state store to retain local approvals through restarts.
A build without the feature refuses provisioned state. A build with the
feature checks for provisioning when opening the state. Missing both files
means ordinary mode. The owner must prevent removal, substitution and
rollback of these files and protect daemon access.

After `verify_workspace`, send the full returned subject and local verifier
report to each authorized reviewer. Independently check the source,
obligations, workspace, revision, query, toolchain and pinned policy before
signing. A reviewer's detached signature is the lowercase hex encoding of
an Ed25519 signature over `gate.ballot(subject, role, approve)`. Approvals
and objections are separate permanent votes. The owner records them locally.

~~~python
subject = preview["issuer_admission"]["subject"]
for role, issuer, approve, signature in reviewed_votes:
    gate.submit(state, subject, role, issuer, approve, signature)
~~~

Call `commit_workspace` on the same workspace and revision. The server
runs verification again. It requires a quorum on every distinct call pin
and every non-root body, with no active signed objection. Each vote covers
the entire subject. Run timestamps are excluded so a fresh proof with the
same scope can match. Consult `issuer_admission.closed` and `allowed`
separately. A refusal can carry a successful local `verification` report.
Treat errors and missing evidence as refusal. The server holds an immediate
SQLite transaction through package publication. A competing owner write
can time out. Confirm the write succeeded before relying on withdrawal.

The owner calls `gate.revoke(state, issuer)` to permanently withdraw the
issuer's approvals and objections. Future `build_package` requests must
still have an active quorum from the original publication votes. Historical
packages and existing artifacts remain visible. Import alone supplies no
local approval. This feature provides no revocation of files already in
circulation, remote trust federation, proof of native artifact correctness
or new verification verdict. The separate post-publication claim ledger
above cannot grant authority in this mode.
