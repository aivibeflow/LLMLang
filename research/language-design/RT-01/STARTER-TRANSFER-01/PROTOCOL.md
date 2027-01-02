# RT-01 starter transfer for the public pricing branch

Prospective STARTER-TRANSFER-01 under
[sealed-assignment-calibration c2 and c3](../../../research-management/registry/stage-7.json).
Base `b51729bef30722a5e15255a56436af19a9599cd6`.
The [public review roster](../DEV-DISCRIMINATION-01/REPORT.md) has no
independent decisions. None are supplied here. This is organizer-side
development with public tasks, no private cases, participants or model
calls. Keep both criteria open.

## Locating all 55 starting points

[Machine-readable mapping](starters.json) records the exact source path,
SHA-256, starting sentence, kind, direct parents and transitive parent IDs,
including parent implementation routes, for every task T01 through T55.
Resolve all relative paths from repository root at the base above.
[Build and check](mapping.py) joins the
[older assignment index](../PUBLIC-CALIBRATION-ROSTER-01/evidence.json)
to the [public starter inventory](../PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json).
The files under organizer_sources are exact top-level code candidates in
the linked public reference study, for locating implementation work. Their
hashes bind the current files. They can include tests, completed solutions
or narrow projections. Do not ship those directories to participants.
Transitive imports outside them require the full pinned repository.
Parent runners locate the predecessor study, not a certified predecessor
snapshot. The [handoff notes](starter-needs.txt) name the artifact or
capability to supply in each case. The verbatim starting sentence governs.

| Starting-point class | Tasks | Current disposition |
|---|---|---|
| Empty | T01, T46–49 | Materialize T01 in this study. The other four require appropriate types, IR or proof surfaces. |
| Parent assignment | T02–06, T08–19, T22, T26–30, T37, T39–40, T50 | Only T02 and T03 receive a proposed executable handoff here. Pin a reviewed build and attached fixtures for each other row before admission. |
| Described starter | T07, T20–21, T23–25, T31–36, T38, T41–45, T51–55 | Identify or build a compatible controlled harness and supply its baseline independently of organizer oracles. |

The historic starting-point parser counts only the endpoints of T40's
T36–T39 range. [T40](../../../../agent-test-tasks/examples/T40-distributed-order-service.md)
and the [workload map](../../../../agent-test-tasks/examples/README.md)
require all four adapters. Expand both interior IDs in the new handoff
graph. This leaves 27 parent-dependent assignments and changes the graph
from 30 lexical links to 32 direct prerequisites. T30 release transitions
are within one task. This is a preparation map, not evidence that an
unlinked artifact cannot exist elsewhere.

## Why transfer an actual package?

[Earlier pricing work](../RT-01-PRICING-PILOT-PREFLIGHT.md) creates each
candidate separately. The [T03 starter experiment](../RT-01-T03-DEVELOPMENT-STARTER.md)
uses C to distinguish helper edits. Neither requires T02 and T03 to revise
the same accepted gross-only LLMLang snapshot across fresh server catalogs.
If import changes identity or a stale edit changes an existing binding,
a workflow difference may reflect setup rather than the assignment.

~~~mermaid
flowchart LR
    E[Empty T01 workspace] --> G[Verify and publish gross quote]
    G --> P[Copy one SPG package]
    P --> I[Fresh import for inline change]
    P --> H[Fresh import for helper extraction]
    I --> S[Reject stale hash then edit]
    H --> S
    S --> V[Verify and enforce publication decision]
    V --> N[Read ordered native output streams]
    H --> C[Separate helper probe version after acceptance]
~~~

Both paths remove the old C export, replace quote against its actual
content hash, bind against the old implementation and re-export the same
symbol. Each control gets a separate daemon catalog. The helper path first
adds a private helper so its exact identity and contract can be named.
Compare stale refusal against the immediately preceding resource, after
that legitimate edit. Require identical content identity also across the
earlier import. A follow-on observation package adds a C probe only after
publication of the production-shaped extraction.

Uses [ADR-031](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/031-llmlang-server-mcp-package-authoring.md),
[ADR-037](../../../../draft/adr/037-scalar-contract-language.md) and
[ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md).
The [current operation decoder](../../../../draft/src/server/changes.rs)
does not expose the description or caller-derivation fields of
[ADR-078](../../../../draft/adr/078-function-descriptions-and-caller-derivations.md).
Do not send unknown fields. Keep [body templates](bodies.json) in JSON and
published sources in SPG. No change to those interfaces or language rules.

## Registered comparisons and decision

Use [transfer.py](transfer.py) with [audit.py](audit.py) for one ordered
block. T01 starts with create_package, name pricing, language 2.5.8.1.1,
no version or public binding. Commit gross-only version 1. Transfer that
one directory including proofs, package manifest and indexes to both
consumer paths, import via MCP and independently verify the opened revision.
The baseline server is stopped before import. Validate one quote binding,
no private helper at baseline, initial domain and exact postcondition.
Each changed version 2 uses the original function signature and publishes
only quote. Test the following fixed controls.

| Task | Accept | Refuse |
|---|---|---|
| T01 | Gross on the entire rectangle | Gross plus two must yield a confirmed source witness and blocked commit |
| T02 | Inline discount at gross at least 1000 | Strict comparison must fail at gross 1000 |
| T03 | Subtract the pinned helper applied to gross | Passing unit price must fail verification and commit. Inline logic with unused helper must pass numerical checks but fail independent call scope. |

Five imported paths each first submit an all-zero incorrect expected
content hash. Require Conflict on object hash, unchanged readback and
successful subsequent edit at the same expected revision. Each verifier
rejection requires a legal counterexample with a recomputed wrong value
and VerificationFailed on commit. Require one exact caller, callee and
contract triple on the extracted quote and none on the unused-helper
control. The latter is an organizer rejection, not a verifier rejection.

Independently decode little-endian signed I64 triples (unit price, quantity,
result) for all four numerically passing paths. Check 40020 ordered inputs
each against repeated addition and a threshold decision. Check 40001
ordered gross/result pairs for the private helper via separate probe version.
The oracle shares the task, fixtures and server readbacks, not the native
implementation. Record digest of every produced image. Native images are
transient. Preserve raw streams, full request and reply sequences, stale
and failure evidence, SPG source directory, packet bytes, manifest digest,
tool versions, timestamps, commands and exit codes. No independent actor
attestation follows from a hash. A missing path, wrong observable, missing
expected refusal, failed reload or unbound evidence blocks admission.
These are exhaustive value checks for this bounded profile and separate
structural controls. No agent effect, confidence interval, hidden-task
generalization or complete starter review follows.

## Reproduction

Linux x86-64, CPython 3.12.16, Git 2.56.1, Rust 1.85.1, Boogie 3.5.5
on .NET 8.0.22, Z3 4.13.3. Use the read-only server binary built at
`8bb2bb9998dc4fca33b0143faebf12d687cc64c5` with
`cargo build --offline --locked -j 3 --manifest-path draft/build/server/Cargo.toml --bin llmlang-server`.
The draft/src and draft/build/server trees match the base. For this block
the exact binary digest is mandatory. Build paths and tool changes can
affect it. Use a retained copy or register a separate build before use.
Set SERVER to its absolute path, BOOGIE and Z3 to the executable paths,
and place rustc, the solver and the system linker on PATH.

Development only, before publication. Use a disposable directory, package
scratch_invoice and threshold 733, three quote inputs per native image and
four probe inputs. [Mutation tests](test_dev.py) use only this scratch
ledger. Development checks are not registered results.

~~~bash
set -euo pipefail
s=research/language-design/RT-01/STARTER-TRANSFER-01
python3 -B "$s/mapping.py" --check
d=$(mktemp -d)
python3 -B "$s/transfer.py" dev "$SERVER" "$d/dev"
python3 -B "$s/test_dev.py" "$d/dev"
~~~

After confirming this exact protocol commit is published on the shared
branch, run only in a clean checkout. One registered block, no retries.
Limit producer to 1200 seconds, each audit and preparation to 120 seconds
and MCP calls to 120 seconds. Stop if remaining Work/Codex drops below
50 percent. No network services beyond the local MCP transport. Preserve
any partial outputs on failure. Independently record the manifest digest
before analyzing or exporting. No model exposure in this stage.

~~~bash
set -euo pipefail
s=research/language-design/RT-01/STARTER-TRANSFER-01
echo "ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df  $SERVER" | sha256sum -c -
w=$(mktemp -d)
python3 -B "$s/mapping.py" --check
timeout 1200 python3 -B "$s/transfer.py" registered "$SERVER" "$w/raw"
lock=$(sha256sum "$w/raw/pins.json" | cut -d' ' -f1)
echo "$lock"
timeout 120 python3 -B "$s/audit.py" "$w/raw" "$lock" > "$w/audit.json"
timeout 120 python3 -B "$s/prepare.py" T01 "$w/T01"
for task in T02 T03
do
  timeout 120 python3 -B "$s/prepare.py" "$task" "$w/$task" --root "$w/raw" --lock "$lock"
done
diff -qr "$w/T02/starter" "$w/T03/starter"
~~~

[Preparation](prepare.py) exports one assignment brief from the ordinary
CLI and a start.json list of MCP tool and argument pairs. For T01 invoke
only create_package. For each child replace ABSOLUTE_STARTER_DIRECTORY
with the absolute path of its own copied starter folder, import in an
empty catalog, check the snapshot against the second request and open
that workspace. Keep all raw organizer files and other assignments outside
the single packet. No private commission, blind review or participant
submission is authorized by this protocol.
