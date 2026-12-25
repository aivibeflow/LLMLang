# OPTIMIZED-SOURCE-CORRESPONDENCE-01

RT-13, optimization-preservation c2, base
055e6ea56938ee4a404549c6af979cbcfe85938e. Does the actual optimized
artifact preserve the ordered first defined error and selected pure
record fields, including when unused arithmetic looks removable?
Keep c2 open pending independent hosted end-to-end proof. Follow the
[checked add](../RT-13-PRODUCTION-CHECKED-ADD.md),
[read occurrence](../RT-13-PRODUCTION-READ-OCCURRENCE-SLICES.md)
and [F80](../../../formal-verification/RT-33/F80-LIVE-EXPORT-01/REPORT.md)
studies. Here no external read or floating-point observation is involved.

## Frozen inputs and falsifiers

[cases.py](cases.py) defines both packages, exact bodies and contracts,
all 105 signed pairs and all 256 unsigned inputs, and independent
expectations before any builds of those subjects. Hold the signed
subtraction and division checks in opposite orders. MIN and zero
must distinguish the first error. A lazy negative branch must suppress
the divide at -1 and zero. Returning n in place of the decrement must
differ at -1 and one. All four bodies must agree where the chosen
change is unobservable. Construct two ordered U8 fields by quotient
and residual. Moving named initializers alone must preserve both
fields. Exchanging field values must differ at 1. Recheck reverse,
lazy, changed and swapped against the original contracts in isolated
workspaces. Preserve verifier refusals and any unexpected admission.
Compare successful values, success/error alone, full tagged outcomes,
and both named fields versus their sum. Keep order of failures distinct
from an unobserved internal execution trace.

Use actual HTTP MCP apply, inspect, verify, commit, clean reimport and
build_package on Linux x86-64 with unchanged edition 2.5.8.1.1, stock
debug server and rustc 1.85.1. Freeze the runner before measuring.
Capture exact graphs and the ordinary rustc argv and source through
a pass-through RUSTC wrapper. Use both server optimize settings O0
and O3. Separately compile the emitted source at opt-level=s using
otherwise identical arguments, explicitly outside MCP. Test linked
Rust Result calls and SysV record returns. Repeat cleanly in separate
state. Report object, generated source, selected graph, dependencies,
symbol spans, elapsed and size identities separately. Never infer
a size win. Every supported input must agree with the oracle and
across profiles. Reject dropped cases, changed pins, altered byte,
wrong result or missing error in the receipt audit.

After capture restrict a Lean decoder to the exact observed optimized
leaf instruction subset where supported. Prove source and decoded
behavior agree, universally where feasible and otherwise over the
registered finite values. Bind theorem inputs to stored source and
actual linked symbol bytes. Require deliberate altered-value, swapped
error and order controls to disagree. Distinguish trusted ELF extraction,
source parsing, ABI and machine semantics from proof. O0 is a concrete
differential baseline. No universal compiler theorem or policy change.

```mermaid
flowchart LR
  S[Exact source and rules] --> G[Selected SPG]
  G --> C[Captured compiler input]
  C --> N[Native O0 O3 and size replay]
  N --> O[Independent outcome oracle]
  N --> L[Restricted Lean byte interpretation]
```

Allow 90 seconds per native tool and MCP call, 180 seconds per Lean
module, 900 seconds per collection after server compilation. Preserve
raw failures and publish amendments before repeating affected trials.
No out-of-band source edits, hidden omissions, benchmarks of unrelated
code, CI claims, assumptions of compiler correctness or architecture
changes. Keep exact unsupported profiles visible.

### Capture amendment A

[t1](t1.json.gz) at ab596d508 reached commit and then misread binary
package data as UTF-8. Store every file as hex. Preserve lazy's actual
admission against first's rules. No roster, rule or profile change.

### Offline decoder correction

The [first draft log](decoder-draft.log) records a failed local proof.
The changed leaf uses F7 D9 (NEG RCX). The draft had reused FF C9's
ModRM byte C9 for both DEC and NEG. Require the exact two opcode pairs.
Keep the original observations from c3c984cb1 unchanged. Require
the mutated error byte at offset 55 to decode specifically as division.

### Reproduction check

After successful local decoding, add signed and unsigned range lemmas
and check the same frozen runner on a separate pair of clean trials.
Compare to t2 using check.py. Require exact selected graphs, compiled
source, symbol bytes, optimized linked hashes, complete outcomes and
control classifications. Fresh snapshot identifiers must match their
own commits, imports and builds. Whole O0 files and intermediate rlibs
may vary. Keep reproduction separate from the original denominator.
