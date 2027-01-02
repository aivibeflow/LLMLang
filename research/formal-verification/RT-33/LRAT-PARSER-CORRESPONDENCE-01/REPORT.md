# RT-33 — Canonical DIMACS and ordered RUP text through native execution

**Study** `smt-07-12-proof-checker`, LRAT-PARSER-CORRESPONDENCE-01.
Mixed executable and Lean evidence, 2026-12-25. Completed for this
fragment. Both registry criteria remain open. No change to
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
or production admission.

**Result.** For arbitrary byte arrays accepted by the new Lean function,
the bytes are exact canonical renderings of the checked input and proof,
the proof ends with an empty addition and the input has no model.
On 1,618 representable frames the existing LLMLang export agreed with
the Lean executable and an independent Python implementation at both
optimization levels. The ordinary server rejected the strict option
before evidence validation.

| Criterion and falsifier | Observations | Outstanding test |
|---|---|---|
| c3 · Any stale reference, wrong wire, missing ending, satisfying assignment for an accepted proof or native discrepancy | [Proofs](Bridge.lean) and [independent reconstruction](audit.py) support the text fragment. Zero disagreements on the paired native subset. | Prove all admitted native frames refine the checker, including decoding and execution. Connect a bounded byte entry to that proof. |
| c4 · Any acceptance after changing source, assumption, polarity, query or invalidating the witness | The compiled context gate refused all 1,184 mutations. [Ordinary requests](raw.json.gz) establish an unsupported option. | Derive context from real obligations and replay both valid and stale evidence under an implemented strict policy, including commit and recovery. |

## Protocol and chronology

Baseline `1e31652d81ac6924b3729e7029aad6597d1b7da8` on the #1098 line.
Isolated branch `work-1098-lrat-parser-correspondence-dec25`. Published
and checked the remote tip for the [protocol](protocol.md) and
[fixtures](fixtures.py) at `db920647985b5474e22a9da595e4f32fc71de076`,
then the checker and runner at `1ce30eb69d3f567e0c4ec382c8961d484e00dcd3`.
The [initial run](initial.json.gz) stopped after 15.927 seconds before
MCP because the propagation source had moved. Published and read back
the amended archive lookup at `0401861921fe259ac487d30a6d1523af52ec4ba1`
before repeating the full collection. The archived body digest matched
the [earlier native study](../RT-33-LLMLANG-LRAT-NATIVE-TRACE.md).
Both runs produced identical Lean executable hashes, module receipts,
inputs and all 3,063 responses. Count the repeated observations once.

```mermaid
flowchart LR
    W[Exact bytes] --> R[Lean read and accept]
    W --> A[Python parser and live map]
    W --> P[Prior Std route]
    R --> T[Trace soundness and ending]
    R --> F[Checked frame round trip]
    F --> N[LLMLang shared objects]
    A --> V[Eight valuations and expected words]
    V --> C[Compare by case]
    N --> C
    S[Expected and submitted contexts] --> G[Lean proof or model gate]
    R --> G
```

## What the proofs cover

[Bridge](Bridge.lean) reuses the [DIMACS guards](../RT-33-LRAT-DIMACS-GUARD-LEMMAS.md)
and ordered trace semantics. It replaces the proof reader on this path
with total Lean functions. A successful read requires byte equality
after printing both decoded objects. Thus even a discarded deletion
label must equal the prior high ID. The grammar uses LF, single spaces,
canonical signed literals ordered by variable, 1–3 variables, at most
32 rows, IDs 1–96 and at most 64 actions. It excludes RAT and comments.
The 1,024 and 4,096 byte caps precede UTF-8 decoding. The trusted
[JSON driver](Main.lean) allocates records before checking its own
8,192 byte field bounds. These are input limits, with no process memory
or execution cost theorem.

* `correspondence` combines exact reconstruction, the closed trace,
  the terminal empty clause with nonempty hints and unsatisfiability
  over the three-variable valuation domain. `decoder_history` inducts
  over the evolving live table. Every hint must exist even after an
  earlier conflict. Additions use the next ID. Nonempty, distinct,
  live deletion lists remove those entries before subsequent steps.
* `frame_exact` guarantees that unpacking an emitted frame returns the
  very same rows and actions. The 15 words omit the declaration bound
  and source context. Neither can be authenticated by the export.
* `gate_binds`, `proof_exact` and `model_exact` concern a typed context.
  The gate compares revision, scope, bound, premise, goal and polarity,
  the exact query bytes and decoded rows. The premise and negated
  requested conclusion form two signed unit clauses. A proof excludes
  all models. A countermodel must satisfy both clauses, fit the bound
  and carry no proof. The caller supplies the trusted expected context.
  No general source translation or JSON parser correctness follows.

## Execution and independent checks

The [audit](audit.txt) regenerates rosters and exact input bytes,
parses decimal tokens independently, tracks signed literals and live
IDs, runs ordered propagation, enumerates eight assignments for each
decoded formula and constructs the native arguments independently.
It compares each decoded packet and returned verdict. The two primary
families are 27 × 27 ordered clause pairs with both hint orders and
150 derived-clause cases varying deletion and both final hints.
The other 79 include malformed input, truncation and resource probes.

| Path | Accepted | Refused | Total |
|---|---:|---:|---:|
| Canonical text | 90 | 61 decode and 1,536 trace | 1,687 |
| Native O0 | 86 | 1,532 | 1,618 |
| Native O3 | 86 | 1,532 | 1,618 |
| Original contexts | 8 proofs and 32 countermodels | 152 | 192 |
| Changed contexts or evidence | 0 | 1,184 | 1,184 |

The 69 unpaired inputs comprise 61 decoder refusals and eight frames
outside the compact format. Four of those eight passed in Lean alone
(multiple deletion, 32 rows, 64 actions and 4,096 proof bytes).
The 33-row and 65-action cases failed. The padded 1,024/1,025 byte
queries and 4,097 byte proof also violate syntax, so those negatives
cannot isolate the size guard. Empty input clause with a live hint
passed. Zero clauses with a dangling hint, stale and duplicate deletes,
self references, missing endings and tails failed. The prior Std path
accepted two additional inputs, a wrong deletion label and a trailing
comment. This experiment makes no universal claim about that parser.

The 32 source contexts each have six original trials and 37 changes.
The audit enumerates counterexamples directly from premise and signed
goal and checks the original proof against their absence. Fourteen
receipt mutations independently test roster, bytes, subject, witness,
ABI, verdict, artifact, snapshot, diagnostic and axiom handling.
This is a separate implementation by the study author, pending
independent review.

## Product boundary and artifacts

The [runner](run.py) used the maintained MCP client to create a fresh
package, apply five revisions, verify and commit. All five authored
identities match the historical publication. The final function
`de6809afdff420ff7ff20475e8e565724ad9a12909c511f50172d48268690ee7`
has contract `d219705a905b01d3555b08013ded39a113ac518264040500fea10a01df482592`.
Its verified guarantee only bounds the result to 0 or 1.
Snapshot `6ace933e997d80428af71abcac39224b7cd861490ed153a9668f16c0ded386fa`
produced two Linux x86-64 SysV shared libraries. **Both builds reported
verification_status unchecked.** Calls to `llmlang_c_lrat_native_trace`
used 15 signed 64-bit arguments. The raw SHA-256 observations were

* O0 `e3bff61fa21d49b1e232aa2d858f9ba2203adbba14b60085d92df79f980a7031`
* O3 `d767de22936356dc45eeb37a2e059692aa210111ad308a88b055a84123b8d0fc`
* Lean `8019c590de41e1cf34186d7634853871c80d367a9284c731884065a82a413f00`

The [receipt](raw.json.gz) records tool and generated C hashes, MCP
requests and results, raw word results and exact bytes. Native code
hashes matched the prior study. Temporary binaries were discarded.
Receipt checks compare recorded hashes. A fresh run measures new files.
There is no compiler, ABI, ELF or universal native implementation proof.

At revision 5, both verify and commit returned `InvalidArguments` for
unknown field `evidence_policy` with value `strict`. Workspace inspection
was identical before and after. No evidence was adjudicated by either
request. The proof and model trials run solely through the Lean gate.

## Replay and limitations

Linux 6.18.64 x86-64, glibc 2.41, Lean 4.36.0, Rust 1.85.1,
Boogie 3.5.5 and Z3 4.13.3. One complete collection took 24.795 s,
including Lean compilation 16.433 s, execution 0.143 s, publication
7.072 s and build plus calls 0.417 s O0 and 0.542 s O3. No throughput
or timing inference. With those tools, readelf, the Lean toolchain bin
directory and the repository's server dependencies available, run from
the repository root on this evidence branch with unchanged draft files.

```sh
R=research/formal-verification/RT-33/LRAT-PARSER-CORRESPONDENCE-01
python3 -B "$R/audit.py" | diff -u "$R/audit.txt" -
L="$(lean --print-prefix)/bin/lean"
(ulimit -s 65536 && LEAN_STACK_SIZE_KB=65536 python3 -B "$R/recheck.py" "$L")
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked \
  --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
work=$(mktemp -d)
timeout 900 python3 -B "$R/run.py" "$L" draft/build/server/target/debug/llmlang-server "$work/run.gz"
python3 -B "$R/audit.py" "$work/run.gz"
```

The fresh audit allows a new run revision, snapshot and binary hashes
while requiring the recorded native code hashes, authoring operations,
source files, rosters, results and internal snapshot consistency.

All eight modules compiled with warnings fatal. The 25 axiom reports
include eight with only propext and 17 with propext, Classical.choice
and Quot.sound. No domain axioms or proof placeholders appeared.
As a supplemental check, invoking Lean's leanchecker on all eight
module names together exited 139 without diagnostics, also with a
larger stack and a one-thread setting. Cause unresolved. The
[separate replay](recheck.py) rebuilt each module, checked source,
axiom log and generated C against the receipt, then invoked leanchecker
on each module individually. [All eight passed](recheck.txt).
This uses the same Lean kernel. An independent kernel and production
strict admission remain outside the evidence.

During integration, a fresh build reproduced the combined failure.
Running `leanchecker -v Ordered Trace Strict Wire Dimacs Guards Bridge Main`
terminated with SIGSEGV (shell status 139), with empty stdout and stderr.
The eight separate invocations reproduced the archived replay log.
Lean 4.36.0's `LeanChecker.lean` uses `replayFromImports` for these calls.
It loads the imports, then replays the target module's new constants in
Lean's kernel. Running one process per module isolates the checks but
does not independently validate the kernel or explain the combined failure.
