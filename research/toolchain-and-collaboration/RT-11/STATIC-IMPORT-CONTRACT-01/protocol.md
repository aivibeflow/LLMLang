# STATIC-IMPORT-CONTRACT-01

Stage 3 compiler-invalidation/c2 at d1d19c4e8336fc9198ed859508c5dab35d874704.
“Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss.”

The [prior boundary](../ORDINARY-COMPILED-ACTION-BOUNDARY-01/REPORT.md)
already covers one stock compiler action. Test a distinct maintained
path, the [static archive import](../../../../draft/build/server/tests/c_import_target.py)
with the first two versions in [fixture](fixture.json) plus a second C
export. Use the maintained transform declaration, plain contract and
reenter(value) calling transform(value) with I32. Use library rtprobe,
symbol transform, C17 PIC source int transform(int x){return x+1;}
then replace 1 with 9. Keep both exports in one shared object. The
scalar caller must consume the exact changed premise under ADR-039.
If mixed verification is unsupported record that boundary and try
separate provider placement of the import, retaining both observations.
No compiler wrapper, cache simulator or product edits.

~~~mermaid
flowchart LR
    A["Reused or rebuilt C archive"] --> S["Stock archive staging"]
    E["Exact edited call"] --> B["build_package"]
    S --> B
    B --> P["Compare ELF, header and both exports"]
~~~

Run one ordered warm daemon sequence with an independent new catalog
and newly compiled C input per matched control. Prime v1, edit v2,
repeat v2, replace the archive at fixed v2, disable optimization at
fixed replacement. Finally remove archive availability by using a
fresh catalog without the library and check refusal. Linux x86-64 only,
fixed rustc, same server. Record compiler and request times plus
external archive creation cost separately, verifier evidence separately.
Allow 90 s per RPC and 30 s per tool, retain failures, retry setup
errors only. No inference on speedup.

Predict retained installed input through the edit, fresh native
compilation per build, exact warm/fresh files and results 41 and 8
(input 7), then 41 and 16. Reject on wrong call, stale behavior,
inventory or digest discrepancy. Check order, mutations, exact
requests and fresh outputs independently. Distinguish supplied object
reuse from server-managed action admission. Leave c2 open without
actual compiler admission, even if all archive comparisons agree.

## Diagnostic amendment after first trial

The unoptimized pair differed. Repeat the complete schedule once
with the same inputs and daemon settings, capturing exact unequal
byte offsets, surrounding bytes and ELF sections from each pair
before teardown. Compare the complete raw files first. Test whether
all unequal regions are accounted for by staging paths and build IDs,
retaining any unexplained differences. Keep first.json.gz as observed,
without attributing its unavailable bytes from the second run.
Capture provider rule rows for an extra independent source check.
