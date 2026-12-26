# Proposed executable entry for the scoped Linux read

Base `73267cf9cb0ca3f78e1bbdc624c9c90e8cf21615`.
[Application and replay](../../tools/bootstrap/check_staged_read_entry.py) ·
[LLMLang helper](../../tools/bootstrap/lexical_read.llmlang) ·
[Paired receipt](implementation-074-staged-read-entry.json).

**The proposed entry graph is reproducible. Publication remains refused.**
The external environment premise stays unapplied. The earlier
[provider graph](implementation-074-read-interval.md) is now reachable
from a proposed executable selection in the same ordinary MCP request.
Only the provider implementations have stored identities.

## Application and graph

The current linux-examples stdlib carries the exact OpenOptions and
FileCreation declarations. [Declaration retention](../src/server/stdio_entry.rs)
previously rejected them outside the framing publication. The added case
checks the current provider version, both direct import pins and exact
declaration equality. This changes no provider, contract or catalog row.

A fresh application imports the pinned stdlib and retains its nominal types
and public requirements. A single seven-operation edit proposes a local
path-taking helper, its interface and Linux binding, then an ordinary
`() -> ExitStatus` main, its interface, Linux binding and entry selection.
The main calls `scoped_reader::lexical_read(b"input")` and maps the owned
result to exit status 0 or 1. No launch callback, opaque call or additional
statement is permitted by this pilot.

The ordinary structural Result projector rejects the helper before the
entry selection operation runs. [The failed-edit check](../src/server/memory_read/entry.rs)
reads the complete request against the unchanged workspace. It checks the
two signatures, bodies, target and selection, including the success origin,
typed reborrows, interruption, error, EOF and scope disposal through the
existing conditional checks. The application retains the exact public
open and read requirements. Provider replay independently checks the
selected Linux implementations and cleanup.

[The publication walk](../src/server/publication.rs) visits initialization
roots and resolves the two proposed package calls under the application's
own import. It follows their actual provider bodies, dependent bindings and
lifecycle edges to a fixed point. The staged graph has one proposed local
edge, 13 package links, 13 stored participants, ten selected bindings and
four exact dependency records. The two `proposed:` keys identify diagnostic
nodes only. They cannot enter the function table or verification history.
The selected participant and link sets must exactly match the typed
provider replay. Additional foreign slots, callbacks and static participants
fail the check.

## Startup and remaining gate

Open requires hosted Rust support. The [ordinary hosted wrapper](../src/server/native/hosted_main.rs)
and selected static plan reproduce a single no-argument call to llmlang_main
followed by process exit. The check binds the runtime and wrapper source
digests. The wrapper check covers its structure and absence of selected
static initializers. It cannot establish all effects of the final linked
host runtime. No lowered application exists for the refused helper.

The remaining implementation must project the scoped Result body and
local call into ordinary semantic rows on a private candidate, lower the
same checked bodies, then reconcile actual startup, runtime, calls and
cleanup against this graph before allowing publication. In particular the
verifier still needs evidence that every internal runtime participant
preserves descriptor applicability and exclusive storage throughout the
interval. Reject opaque or unverified participants. The external premise
cannot discharge these internal obligations. No evidence here authorizes
the generic File.read_exact or implies eventual return, stream isolation
or durability.

## Reproduction

Use the Linux toolchain and dependencies from the
[caller tests](implementation-074-read-caller.md#reproduction). Add
`closed_read_rejects_unreviewed_scope scoped_startup_rejects_arguments_and_other_results`
to those Rust test filters. Then run the focused application replay.

```sh
out=$(mktemp -d)/staged
PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_staged_read_entry.py draft/build/server/target/debug/llmlang-server "$out"
diff -u draft/reports/implementation-074-staged-read-entry.json "$out/entry.json"
```

Twelve focused Rust tests passed. File and SQLite started with clean
Git imports, rejected 17 altered requests, preserved the workspace
revision and reproduced identical staged receipts after restart.
A separate no-I/O executable was verified, committed, restored from
clean Git and built on each store. Both builds rejected the staged
graph digest as an expectation for that control. Native execution of
the control was **unchecked**. No scoped executable was committed or run.
