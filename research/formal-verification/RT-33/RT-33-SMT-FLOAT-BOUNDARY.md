# Floating proof reuse during ordinary MCP verification

**RT-33 · SMT-FLOAT-BOUNDARY-01 · smt-32-37-integration c3 and c4 remain open**

## Question and prior work

Can an ordinary caller select solver evidence, and does a verification
already waiting for a solver use a receipt published by a concurrent
verification? The [state revision study](RT-33-SMT-STATE-CERTIFICATE-REVISION.md)
observed serial dispatch in one service and overlap across catalogs.
The [Boolean adapter](RT-33-SMT-TYPED-COMMAND-PROFILE.md) supplied its own
command grammar. Here every typed call goes to the maintained server at
`9e3bb2b35b58a4df4dd5627b1d60a0aa1af069af`. Only the relay, cache layout,
schedule and differential checks belong to the experiment. No change to
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) or
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
is proposed.

## Method and falsifiers

The [protocol](SMT-FLOAT-BOUNDARY-01/protocol.txt) was pushed and verified
at `58ca49c6bb6c60d9622a41be053134d7d828be22`. The
[managed run](SMT-FLOAT-BOUNDARY-01/managed.json) produced five distinct
receipt filenames in each shared directory. The [receipt scope](../../../draft/src/server/floating_native.rs#L45)
includes the daemon environment. The normal manager rotates the token and
the relay used different log paths. There is no attribution to either
variable alone. Before repeating all arms we published the
[extension](SMT-FLOAT-BOUNDARY-01/matched.txt) at
`1efe2804b809ffdb391ca3f64471a1c64481c11e`. The
[matched run](SMT-FLOAT-BOUNDARY-01/matched.json) uses one ephemeral token
and selects the relay directory in the child. Only this controlled
configuration tests identical receipt keys across services.

For each of F8E4M3FN, F8E5M2, F16, F32 and F64 the body returns its input
unchanged. A requires bit identity. B requires all zero bits. Word one
refutes B in each representation. In both subjects the public and provided
predicates coincide, so refinement holds even for an incorrect body.
A verified B body, a stale success, a changed role relative to isolation,
or treating deadline exhaustion as proof would contradict these checks.

[Collection](SMT-FLOAT-BOUNDARY-01/collect.py) starts empty SQLite catalogs
and records tool arguments, edits, replies, command and response lines,
monotonic timestamps and file names. It omits HTTP credentials.
For each format two separate fresh daemons run A and B. Three further
daemons share only the receipt directory. A genuine first SAT response
for A's domain is held. After sending cancellation on that session,
another A finishes, then B finishes, then the first A is released.
The two inner requests run sequentially inside the outer request's
interval. The matched arm adds an empty-catalog reader after publication.
The test controls response delivery, with no claim about simultaneous CPU
execution or observation of a particular file rename.

## c3 · Typed surface and actual transport

The captured initialize response advertises resources and tools. All ten
tool input schemas are archived. [Verify and commit](../../../draft/src/server/main.rs#L901)
take a workspace ID, expected revision and optional run_process_cases.
Both operations exercised omission, true, false and a string for that
option. The two booleans kept B rejected, including ten failed commits.
The string failed ten times. Each of five unadvertised fields for
capabilities, evidence, timeout, cancellation and SMT-LIB failed on both
operations for every format in both arms (100 InvalidArguments, no solver
traffic). This establishes rejection of those spellings. It supplies no
negotiated fallback. All ten same-session notices received HTTP 202.
All ten held operations remained outstanding through the competing calls
and returned VERIFIED after release. There is no evidence of interruption.

In both separate F32 deadline controls the held body's result was UNKNOWN
with a verification time limit. A second solver startup preceded successful
public refinement. Retry verified the body with two checks and reused only
refinement. This tests the server deadline, with no caller-controlled
budget or actual long computation. Zero certificates were generated or
replayed. These are solver verdicts and local receipts.

[Solver dispatch](../../../draft/src/server/z3_solver.rs#L176) accepts
internal assertion strings, value selectors and deadlines. The observed
wire uses version, reset, options, declarations, definitions, assertions,
check-sat, get-value and echo. [Independent replay](SMT-FLOAT-BOUNDARY-01/audit.py)
constructs the expected bit-vector and Boolean commands from width and
predicate, checks exact framing, and repeats each reset block including
value reads in fresh Z3. It checks stdout line for line. Fresh cvc5 receives
the same declarations and assertions under QF_BV with model production,
omitting reset, timeout, core option and echo. All 287 decisions agreed.
All 40 returned source witnesses preserve the input word and violate zero.
The cvc5 words were checked for width and nonzero value separately.
The two F8 types share width, so wire shape alone cannot identify them.

No direct canonical-query solver or SMT-LIB import tool appears in the
inventory. The separate [QF_LIA export](../../../draft/src/server/proof_certificates.rs#L85),
core and reason reads and Z3-specific check-sat-using paths are outside
this capture. QF_BV here is a replay choice. No product profile declaration,
general parser, assumption round trip or native cancellation was verified.
The next discriminating test requires a callable profile and evidence
selector with unsupported-feature diagnostics and an interruptible job ID.

## c4 · Fresh comparisons and costs

| Archived arm | Tool calls measured | Role results | Receipt hits | Z3 checks | Sum of call seconds |
| --- | ---: | ---: | ---: | ---: | ---: |
| Managed | 92 | 64 | 11 | 131 | 14.443 |
| Matched | 127 | 114 | 46 | 156 | 14.381 |

Times include rejected calls, concurrent intervals and imposed holds,
excluding setup, notices and offline replay. They are descriptive sums.
Each arm includes ten stale revision refusals without solver traffic.
Across 178 roles there were two prescribed UNKNOWN results, zero false
verified roles and zero disagreements among the 176 conclusive results.
These include fresh controls and repeated requests on the same subjects.

In each matched group fresh A and B used five checks each. The second
A published the same two filenames as fresh A. B added exactly the
fresh B public key and rejected its body. The held A completed its two
body checks and reused public refinement, saving three checks relative
to isolation. Both the warm A and new reader reported two hits and zero
checks. In every managed group the held A used all five checks. The file
counts, timestamps and role flags support reuse during a request. The
test does not stress conflicting writes of different contents to one key.

Only one ordering per format and environment was observed. Shared
directories are an experimental deployment. No product parallel scheduler,
arbitrary interleaving safety, concurrent edit to this same catalog or
certified cache promotion follows. Next compare both completion orders
across a revision change in one scheduler, with an obsolete successful
worker still pending and a fresh incorrect body selected.

## Reproduction

From the repository root on Linux use Python 3, the locked Rust build,
Z3 4.13.3 and cvc5 1.4.2 (282d5e0) on PATH. The raw files include server,
relay and solver SHA-256 values. The audit prints the cvc5 digest
`6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102`.
Timings and keys vary with environment.

```sh
p=research/formal-verification/RT-33/SMT-FLOAT-BOUNDARY-01
python3 -B "$p/audit.py"
python3 -B "$p/negative.py"
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
out=$(mktemp -d)
python3 -B "$p/collect.py" "$out/managed.json"
python3 -B "$p/collect.py" "$out/matched.json" --matched
python3 -B "$p/audit.py" "$out"
```

The [negative checks](SMT-FLOAT-BOUNDARY-01/negative.py) reject omitted,
duplicated, stale, wrong-query, reordered, wrong-subject and changed-verdict
evidence. Both criteria stay open under their existing tests.

A clean detached checkout at `afa0a6eec0fa91793635cdd1f4b87c21655e124a`
rebuilt the server offline and repeated both collections. The final audit
on those new traces returned identical counts apart from elapsed time.
The two registration notes retain their original bytes under .txt names
to distinguish them from registry reports. Their original paths at the
registration commits ended in .md.
