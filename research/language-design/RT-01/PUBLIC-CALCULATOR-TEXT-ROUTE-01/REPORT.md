# RT-01 public calculator: text authoring route qualification

- **Registry:** `agent-workflow-pilot`.
- **Status:** Stage 7 c2 and c3 remain open.
- **Experiment:** `PUBLIC-CALCULATOR-TEXT-ROUTE-01`, support gate only.
- **Exact research baseline:** `104e76523b98b909732251fc27c2b018699ea9fe`.
- **Maintained Toolchain:** exact `draft` tree `42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`;
  tested server `54c44787f1867483036717251693a39d325849f6870aa89d5b8fac0329865d3a`.
- **Decision status:** No on-project model comparison qualified here.

## Question and relation to previous observations

[PLAN §7.5](../../../../PLAN.md#75-developer-experience-and-adoption) compares
semantic and text workflows independently of language differences. The
[agent study protocol §1](../../../../agent-test-tasks/PROTOCOL.md#1-separate-the-questions)
requires a supported text import and edit path, a lossless round trip, and
equivalent permissions before a matched authoring study. Editing the string
in a single `put_function` request still uses the semantic Change Set
submission, so it cannot establish that prerequisite for an entire existing
project.

The [previous live readback experiment](https://github.com/aivibeflow/LLMLang/blob/fbd4f09e73ca8dc04d18932b29c1ddc4dfc75127/research/language-design/RT-01/AGENT-INCUMBENT-READBACK-01/REPORT.md)
did establish real author-chosen READ/EDIT and checked native outcomes in a
separate scalar workspace experiment. The prior pricing studies compared
structured and textual body transport inside actual Toolchain edits. This
study neither repeats those model calls nor conflates them with a whole
project text-import path.

We chose the existing [public 0003 calculator assignment](../../../../examples/0003-calculator.md)
and [checked-in whole reference package](../../../../draft/examples/0003-calculator/README.md),
not a newly synthesized source fixture. Its upstream native test admits the
actual public package and separately checks CLI output channels and status.
The trial compiler is from the same immutable maintained tree as the
previous readback build. [Input pins](pins.json) bind each file of the
calculator and all four unchanged dependencies in the documented order:
builtin, syscalls, darwin_io, stdlib. The calculator is binding version
`1`, language version `2.5.8.1.1`, storage profile `llmlang.spg.tables.v15`.
The ordinary build target is `linux-x86_64` at O0. All state is disposable;
there is no edit to checked-in sources or publicly shared state.

## Method

The [prospective protocol](protocol.json), source/runtime locks, evaluator,
and three fixed projections were published at
`3274c19c2c1bf618ec5cb3de184565fdbcac053b` before opening the first
workspace in the qualification. For every lane start a fresh maintained
loopback daemon and prepare the four exact unchanged dependencies. Copy
the original public calculator project in one of three ways:

1. **As checked in:** all files, unchanged.
2. **Authoritative without debug:** omit only text table debug sidecars,
   leaving package metadata, manifest, every binary dump and every
   companion index unchanged.
3. **Whole text projection:** retain all original text debug files,
   indices, and metadata; omit the binary dump carriers. No modified
   source, forged identity, generated package or alternate editor is used.

The latter two deletion-only projections distinguish which representation
is authoritative without editing the language or the original package. After
a successful import, the runner opens and inspects an exact workspace,
builds the returned subject and executes the independently frozen thirteen
stdin/stdout/stderr/status scenarios through a separate native evaluator.
After an ordinary refusal it compares the pre/post catalog instead of
pretending an edited project or a model attempt happened. Lossless unedited
text import is only a prerequisite, not sufficient to validate same-authority
editing and publication.

```mermaid
flowchart LR
  A["Existing checked-in calculator; exact dependency graph"] --> I["Fresh ordinary import per fixed projection"]
  I -->|Exact snapshot admitted| W["Open and inspect exact ordinary workspace"]
  W --> N["O0 executable and separate 13-case CLI judge"]
  I -->|Ordinary refusal| S["Verify unchanged catalog and inspect advertised routes"]
  N --> G["Authoring readiness decision"]
  S --> G
  G -->|Text route prerequisite missing| H["No model, held-out edit, comparison, or ranking"]
```

## Observations

| Fresh lane | Exact copied files | Omitted | Ordinary import and workspace | Independent process observations |
| --- | ---: | ---: | --- | ---: |
| As checked in | 49 | 0 | Accepted; opened revision 0 | 13/13 matched |
| Authoritative without debug JSON | 34 | 15 debug sidecars | Accepted; opened revision 0 | 13/13 matched |
| Whole text projection | 34 | 15 binary dumps | `ValidationFailed: No such file or directory (os error 2)`; catalog unchanged | Not reached |

Both real successful lanes produced the same exact existing snapshot
`2eaffaba6df801b04679c09e216648bcade856d1e73914da3fa0dfcf816fb08d`,
used the same public version, and matched identical full outcome vectors:
all distinct physical invocations, 26 total across the two lanes. They had
different native artifact digests in the separate disposable builds. This
is an exact snapshot/workspace and observed behavior match; it is not a
claim of byte-identical generated ELF or that no other source path could
ever be built. Neither lane changed a body, performed a contract migration,
or executed full verification as a new acceptance claim.

The text copy contains all indexes, package metadata, manifest, and
original emitted textual table data; document and source bytes match the
reference. Its failed import left all four dependencies present and added
no calculator snapshot. There was no calculator workspace, native binary,
or candidate proof for that lane. The generic domain error does not expose
a filename; its attribution to the missing binary carriers is supported
by the single frozen difference between the complete copy and text copy,
the inverse no-debug control, and the maintained source, not by a claimed
more specific error the server did not emit.

### Why this is the current route boundary

The current ordinary [package import server](../../../../draft/src/server/lib.rs)
reads package metadata, calls the default [SPG loader](../../../../draft/src/library/spg.rs),
then recomputes and checks the selected snapshot identity. That loader walks
the required profile tables, reads each companion index, opens the binary
dump via `File::open(dump_path(...))`, and compares the observed binary
contents to the index. Its optional text-dump mechanism is an output
projection, not an alternate reader for an editable source package.
[The publication guide](../../../../draft/docs/example-publishing.md) names
these emitted tables and explicitly documents unmodified package import.

The real `tools/list` in each cold daemon exposed ten tools, including
`import_package`, `apply_change_set`, `verify_workspace`, and
`commit_workspace`. Catalog and workspace/snapshot resource templates
provided inspection and existing published graph access, but there was
no separate maintained editable text project import tool in that roster.
Passing textual function bodies through `apply_change_set` is still
supported semantic workspace editing, not the alternative studied here.
Adding one's own text-to-SPG converter or moving the text through the same
operation would change the trial and cannot count as exact alternative
evidence.

## Reproducibility and independent checks

The [raw receipt archive](raw.jsonl.gz) contains the measured ordinary
JSON-RPC calls and responses for discovery, all dependency imports,
pre/post-catalog states and exact calculator import/open/inspect/build.
It retains artifact digests and literal process input/output bytes with
exit status; authentication headers and session tokens were never
collected, and only disposable filesystem prefixes were projected.
Original and published wire digests are separate where projection occurs.
The isolated [CLI judge](judge.py) relies on the 13 [frozen literal cases](scenarios.json)
from the public task. The [separate audit](audit.py) verifies the exact
allowed file differences and joins the actual tool subject, real opened
workspace, exact O0 build request, and independent native observations.
Offline controls replace a native result, change the supposedly opened
snapshot, and remove the text-lane row. All are rejected. That tests the
evidence gate, not an attack or a production security feature.

Build the checked-in maintained server using the previously pinned Rust
1.85.1 locked build (`CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked`) and the
approved local Toolchain environment. Take `SOURCE` from a checkout containing
the exact `draft` tree and public example input pinned in [pins.json](pins.json).
The runner requires the recorded stock server executable identity for exact
replays. A path-dependent rebuilt executable should be identified as a
separately pinned replay, not passed off as the archived binary.
Use the ordinary local Rust compiler, Boogie 3.5.5.0, Z3 4.13.3, and .NET
8.0.22 equipment from the existing [readback runtime lock](https://github.com/aivibeflow/LLMLang/blob/fbd4f09e73ca8dc04d18932b29c1ddc4dfc75127/research/language-design/RT-01/AGENT-INCUMBENT-READBACK-01/runtime-lock.json).
Then:

```sh
p=research/language-design/RT-01/PUBLIC-CALCULATOR-TEXT-ROUTE-01
out=$(mktemp -d)
timeout 600s python3 -B "$p/run.py" --source "$SOURCE" --server "$SERVER" --scratch "$out" --output "$out/fresh.jsonl"
python3 -B "$p/audit.py" "$out/fresh.jsonl"
gzip -cd "$p/raw.jsonl.gz" > "$out/archived.jsonl"
python3 -B "$p/audit.py" "$out/archived.jsonl" | cmp - "$p/summary.json"
```

Use categorical and behavioral equality for fresh results rather than
requiring equal artifact digests, local identity labels or elapsed times.
The measured raw lane clocks are not scored authoring times.

## Decision and next test

The qualified current path is reading and building an already committed SPG
snapshot; the unmodified text projection is not a supported importable
representation for this existing project on the exact maintained profile.
A genuine semantic-vs-text study cannot start on this candidate. No model
was invoked and no held-out contract transition, agent quality, cost per
acceptance, or recommendation is claimed. **c2 and c3 remain open.**

The next discriminating check needs an ordinary, documented
source-to-workspace authoring route under the same permissions: for the
same calculator, first recover the exact original functions, contracts,
bindings and dependency graph from checked text without prebuilt SPG dumps;
then pass the independently frozen allowed edit and its expected refusal
through both routes. Only after the qualified comparison is reachable
should separate development and held-out existing-project trials run.
A successful unchanged import alone would still be insufficient.
