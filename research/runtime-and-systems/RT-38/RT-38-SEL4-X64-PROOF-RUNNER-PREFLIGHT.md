# RT-38 X64 proof runner target and option preflight

**Registry study** `x64-m0-upstream-refinement`, criterion c3.

**Experiment** `RT38-X64-PROOF-RUNNER-PREFLIGHT-01`.

**Baseline** Repository `43719a62c5b5cff242d2fcdf4b929611cf0b4f87`,
l4v `12c300e75bb0ca0c82f76496fafacd7e614c0aba`,
seL4 `62e345c240a15671484530b4e6e069ce266c28d7`,
and Isabelle2025-2 `e64f55a6b7d0e803f73f13e346e7630f3f021dc8`.

**Evidence** Actual upstream list-mode processes, GNU Make dry expansions
and pinned comparison of Isabelle source controls.

**Decision status** Exploratory under proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and method

The [X64 source baseline](RT-38-SEL4-X64-UPSTREAM-BASELINE.md)
identifies the PC99 verification scope. The [proof-input readiness
replay](RT-38-SEL4-X64-PROOF-INPUT-READY.md) checks the 16 required
regression target names and reports the declared Isabelle session
dependencies. To interpret a future full session replay, the next
prerequisite is to confirm which target and proof options actually
reach its launcher. The [protocol](X64-PROOF-RUNNER-PREFLIGHT-01/protocol.json)
defines six comparisons of the exact launcher, child environment
and Make selections. All tests run in list mode on the same host.

The checker observes successful process launches with `strace`
inside a small fixed environment, then records only the named
public variables, arguments and target list. GNU Make evaluates
the unchanged build recipes in dry-run mode. The probe reads
the selected target, architecture build directory and expanded
CMake arguments. The final printed proof commands also show the
explicit global Isabelle settings `skip_proofs=false` and
`quick_and_dirty=false`. They were never executed.

```mermaid
flowchart LR
  H["One Linux x86-64 host"] --> L["Pinned l4v launcher in list mode"]
  L --> P["Observe regression child architecture and flag values"]
  P --> M["Expand installed seL4 target recipe"]
  P --> C["Compare exact Isabelle condition and option source"]
  M --> R["Record actual target and inherited proof conditions"]
  C --> R
  R --> F["Separate full Isabelle replay still required"]
```

## Results

| Launcher input | Selected target and preset | Eligible permissive groups in the inspected sessions |
| --- | --- | --- |
| No architecture parameter | ARM, i.MX6, `ARM_verified.cmake` | None in the inspected slice |
| Explicit X64, clean environment | X64, PC99, `X64_verified.cmake` | None in the inspected slice |
| X64, generic quick flag present with empty string | X64, PC99 | AInvs, Refine and CRefine quick-and-dirty groups |
| X64, generic quick flag present with literal `0` | X64, PC99 | The same three quick-and-dirty groups |
| X64, two direct flags present with empty strings | X64, PC99 | None in the inspected slice |
| X64, the same two direct flags containing literal `0` | X64, PC99 | Refine skip group and CSpec bitfield quick-and-dirty group |

All six list-mode runs report the same 16 selected test names.
Only `L4V_ARCH` in the actual child environment and the
corresponding Make expansion identify whether those names target
ARM or X64. The target is independent of the host machine in
this observed launcher.

The exact outer launcher tests whether the generic quick flag is
present. It injects three nonempty quick-and-dirty child values in
both presence controls. The pinned Scala session source uses
nonempty strings when resolving conditions and combines each
theory-group option list with the session options. The pinned
ML build source checks whether each required variable can be read
strictly. Its linked library source rejects the empty string.
Together these rules explain the eligible groups derived from
the observed child environment. The scoped ROOT scan finds eight
environment conditions that can select permissive groups.
The literal `0` control also reaches the CMake recipe as the
exact argument `-DSORRY_BITFIELD_PROOFS=0`. This test stops at
argument expansion and does not measure CMake's Boolean
interpretation of the value.

Each regression process attempts `isabelle options -g skip_proofs`.
The invocation returns `ENOENT` because the workbench is absent.
The target list still exits successfully. This observes the
upstream optional preference query and leaves its true value
unmeasured. Neither a clean printed command nor successful list
mode establishes which theory options a future proof build used.

The [receipt](X64-PROOF-RUNNER-PREFLIGHT-01/evidence.json) records
the exact input identities, relevant child environments, selected
targets, printed Make commands and failed preference lookups.
The [independent audit](X64-PROOF-RUNNER-PREFLIGHT-01/audit.py)
rederives the six-row comparison, eight scoped conditions,
16 common names and six unavailable preference queries from the
receipt. No prover process or checked session was observed.

## Reproduction and next gate

Use CPython 3.12.14, GNU Make 4.4.1 and strace 6.13 on Linux,
with CPython's `psutil` and `lxml` packages as for the
[earlier input replay](RT-38-SEL4-X64-PROOF-INPUT-READY.md#reproduction).
The runner retrieves only small declared public source files
into the supplied cache and checks each Git blob before use.
Cached inputs support an offline repeat.

```sh
study=research/runtime-and-systems/RT-38/X64-PROOF-RUNNER-PREFLIGHT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/sources" "$out" \
    > "$out/preflight-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/preflight-$seed.json" || exit 1
done
python3 -B "$study/audit.py" > "$out/audit.json"
cmp "$study/audit-evidence.json" "$out/audit.json"
```

Both seeded receipts match byte for byte. The table and diagram
display discrete outcomes. Hosted Mermaid rendering was outside
the check.

The preflight supports requiring an explicit X64 target and an
explicitly checked clean proof environment for a future replay.
It does not replace the exact generated configuration check or
the [published proof scope](RT-38-SEL4-X64-UPSTREAM-BASELINE.md),
which excludes fast-path claims. In the full replay, record the
actual environment and per-theory options with the exact
`ASpec`, `ExecSpec`, `Refine` and `CRefine` session results.
Independently audit theorem coverage and dependencies against the
selected PC99 configuration. The storage and memory constraints
identified in the earlier baseline still apply.
[X64-M0 c3](../../research-management/registry/stage-6.json) stays open.
