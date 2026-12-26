# File read and closed process scope

Base `274686c9a6eedad2ee01e3c0a4120eb6c8614cf6`.
[Graph receipt](implementation-074-read-interval.json) ·
[Lexical source](../../tools/bootstrap/check_lexical_read.py#L9-L36) ·
[Earlier lexical check](implementation-074-lexical-read.md).

The December 26 20:29:10 MSK decision establishes an **ASSUMED**
environment premise for closed verified processes only. See
[ADR-052](../adr/052-ownership-and-memory-model.md),
[ADR-059](../adr/059-linux-syscall-result-domains.md) and
[ADR-060](../adr/060-stdlib-io-sync-files.md). The replay records its
own dependency hash alongside the exact source, selection and graph
digests. **It remains inapplicable to this edit.** The kernel premises
and process premise have different scopes. Neither establishes internal
non-interference.

## Reachability and ownership

[The interval checker](../src/server/memory_read/interval.rs) starts at
the current Linux open, reader and retained disposal implementations.
It uses the [publication verifier walk](../src/server/publication.rs)
on each root. It compares full owner/implementation sets, checks exact
package links and target selections, rechecks signature and contract
identities, and checks dependent provider inputs where present. Direct
path helper calls are replayed from the typed conversion. Graphs with
foreign slots, callback selections, static initializers, unknown functions
or changed links fail this restricted comparison. Feature rows marked
incomplete remain visible. Absence of a feature tag cannot prove safety.

| Selected root | Functions | Package links | Incomplete general feature rows |
| --- | ---: | ---: | ---: |
| stdlib.io.open | 11 | 9 | 10 |
| stdlib.io.read | 5 | 4 | 5 |
| stdlib.File.dispose | 3 | 2 | 3 |

There are 13 distinct functions and 11 distinct package links. The open
path includes checked C-string conversion, scan, append and abort before
acquisition. It reaches openat, stat on a failed acquisition path, fstat
on success, and retained disposal. The reader reaches read and the File
type retains disposal. This lifecycle edge does not close a borrowed File.
Disposal reaches close. All five wrappers use the same pinned syscall
primitive. No additional call to fcntl, dup, clone, an unknown callback
or a second consuming owner appears in those graphs.

The [source check](../src/server/memory_read/lexical.rs) and
[conditional affine comparison](../src/server/native_resource/affine/read_site.rs)
are both prerequisites. They cover the local owned success result,
metadata rejection, fresh initialized array, suspended parent, child
release on each ordinary return, reborrow at the same cursor on EINTR,
and one disposal on owned scope exit. The graph comparison bounds the
calls those checks depend on. It does not certify all runtime behavior
or prove a global file descriptor table invariant.

## Remaining attachment

The stdlib publication has no process entry. The attempted function
is a path-taking library edit. Its inline candidate has no ordinary
stored semantic function or entry edge. The [staging comparison](../src/server/read_exact_staged_plan.rs)
explicitly tests that distinction. The actual selected Echo entry
`9fa81e123f985371de779b22cbad6603a2e9487a3f063e1966f9b0ed1ef4ef26`
shares the exact stdlib and destructor, but its nine bindings omit
both this open and this reader. An unrelated process build cannot
discharge the requirement. Substitution of the reader graph digest
for the Echo process digest is rejected.

The missing implementation is a pre-publication check rooted at the
actual proposed executable entry that includes the scoped body in the
same typed graph. Check the selected startup, runtime and all reachable
threads, callbacks, foreign boundaries and cleanup for table participation,
alias escape and conflicting close, replacement or mode change across the
entire interval. Reject any unknown participant. Bind the resulting
evidence to that entry, dependency graph, environment premise and exact
body before reuse. The current library-only failure path cannot supply
that evidence. No new syntax, raw descriptor authority or kernel axiom
is proposed. The scoped and generic edits remain refused. Stream offsets,
contents, progress and durability remain outside the claim.

## Reproduction

Run the [focused commands](implementation-074-read-caller.md#reproduction)
with `closed_read_rejects_unreviewed_scope` added to the test filters.
On the same toolchain compare the additional paired evidence.

```sh
python3 -c 'import json,sys; r=json.load(open(sys.argv[1])); print(json.dumps({k:r[k] for k in ("lexical","different_process")},indent=2,sort_keys=True))' "$out/retry.json" | diff -u draft/reports/implementation-074-read-interval.json -
```

Eleven focused Rust tests passed. File and SQLite restored clean Git
packages, rejected 19 source mutations and wrong build bindings, verified
the selected providers, committed unchanged stdlib and reproduced the
diagnostic after restart. Both stores rejected the changed Echo context.
The earlier provider and returning-frame summaries reproduced exactly
after checking the additional Echo version against its separate negative
control. The 24 regular-file observations and pipe sequence at O0/O3
remain unchecked. No native pilot executable was published.
