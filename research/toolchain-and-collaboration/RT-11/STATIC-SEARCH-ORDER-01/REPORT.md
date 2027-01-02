# Static archive search order changes the delivered code

**RT-11 · STATIC-SEARCH-ORDER-01 · 2026-12-26**
[Stage 3 build-action-authority/c2](../../../research-management/registry/stage-3.json)
remains open. Executable evidence for the tested Linux x86-64 profile.
[ADR-019](../../../../draft/adr/019-bidirectional-native-library-abi.md)
and [ADR-073](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/073-unified-imports-and-foreign-calling-conventions.md)
apply. No change to either decision is proposed.

> Classify actions by determinism. Compare action encodings and dependency discovery against a clean rebuild and test remote reuse after changing an input, registry order, tool identity or authority.

## One request, four executable outcomes and a refusal

With B in the left directory and A in the right directory, the same
ordinary HTTP MCP `build_package` request returned a library whose
`llmlang_c_reenter(7)` gave 16 with left-first search and 8 with
right-first search. Replacing A by C changed the right-first result
to 24. The left-first result stayed 16. Both orders had the same
slot contents at each phase. Warm and fresh builds reproduced both
order effects in each series.

A malformed state-local `librtprobe.a` caused all eight corresponding
requests to return `BuildFailed` with the regular static archive
diagnostic despite the two valid alternatives. The four warm refusals
left the previous ELF and header unchanged. All four fresh refusals
left empty product directories. Installing valid D locally yielded
32 under both orders. The state-local input can determine both
delivery and refusal. An inventory that ignores lookup order loses
information even if it includes every archive digest.

~~~mermaid
flowchart LR
    I["Same request and slots B, C"] --> L["Left first gives 16"]
    I --> R["Right first gives 24"]
    I --> S["Local file takes priority"]
    S --> X["Malformed file gives BuildFailed"]
    S --> D["Valid D gives 32"]
~~~

## Comparison with clean builds

The [first series](first.json.gz) and [clean replay](clean.json.gz)
each used two persistent servers with opposite LIBRARY_PATH orders
and twelve separate fresh servers. The [resolver](../../../../draft/src/server/c_abi.rs#L683)
tests state first and then absolute search directories. Each fresh
arm independently rebuilt the entire phase layout. A separately
linked C executable called each newly provisioned valid archive by
explicit path, 34 checks per series. The first three slots below are
state, left and right. A dash denotes absence and X denotes the
malformed local input.

| Phase | Slots | Left first | Right first | Deliveries / requests across both series |
| --- | --- | ---: | ---: | ---: |
| initial | – – A | 8 | 8 | 8/8 |
| equal | – A A | 8 | 8 | 8/8 |
| diverge | – B A | 16 | 8 | 8/8 |
| change | – B C | 16 | 24 | 8/8 |
| invalid | X B C | Refused | Refused | 0/8 |
| override | D B C | 32 | 32 | 8/8 |

All 20 successful warm/fresh pairs matched in full ELF and header
byte comparisons before teardown. All 40 successful probes also
returned 41 from the independent scalar export. The same provider
gave the same file digests across both series. ELF SHA-256 prefixes
for A, B, C and D were `566bfc6d064f`, `d0add06730ef`, `4ae914746d28`
and `51bd25c25e7b`. The header stayed `cc6e4a14d577`. The
[audit output](audit-invocation.json) retains full hashes. All 40
successful builds recorded one passed rustc stage each. None of the
eight refusals recorded one. The build proof journals were empty.

## Candidate action encodings

An alias means two equal candidate keys with different outcomes.
A split means two different keys with equal outcomes. The outcome is
the raw ELF and header digest pair or the registered refusal. The
[checker](audit.py) compared every unordered pair of the twelve warm
cases per series. Both runs independently gave these counts.

| Candidate input in addition to the request | Aliases / 66 | Splits / 66 |
| --- | ---: | ---: |
| None | 53 | 0 |
| Slot digests including absences, order omitted | 2 | 9 |
| Order and current digest at the initial right path | 8 | 9 |
| Ordered slots through the first existing file, including prior absences | 0 | 7 |

The two unordered aliases are exactly the opposite-order comparisons
at diverge and change. Tracking only the original file also misses
an earlier new candidate. For example, left-first equal and diverge
kept the right digest while the result changed from 8 to 16.
The ordered prefix distinguished all different outcomes here, at
the cost of seven splits including the left-first change from
initial to equal. Byte-identical archives at different slots cannot
be distinguished by the probe. The slot identities are logical names
and the raw temporary roots differ. The projections omit other
toolchain and authority inputs. These are finite key comparisons,
with no observed cache admission or remote transport.

## Costs and independent controls

Each row sums twelve requests including two refusals, in milliseconds.
Provision includes archive creation and direct C probes. Compiler
time is part of RPC time. The runner includes setup and teardown.

| Series | Arm | Provision ms | RPC ms | rustc ms |
| --- | --- | ---: | ---: | ---: |
| First | Warm | 1199.094 | 5083.518 | 4459.815 |
| First | Fresh | 3171.271 | 4862.458 | 4283.565 |
| Replay | Warm | 1931.581 | 5674.437 | 4998.035 |
| Replay | Fresh | 3770.906 | 4899.248 | 4335.813 |

Internal series times were 20.024 and 22.146 seconds. Outer
[first](first-invocation.json), [replay](clean-invocation.json) and
[audit](audit-invocation.json) times were 20.459, 22.654 and 0.285
seconds, totaling 43.398 seconds including process startup. All exited
zero with empty captured stderr. There were no retries, missing trials
or paid runs. The earlier shared server build is accounted for
[separately](../PRIMED-ARCHIVE-WITHDRAWAL-01/QUALIFIED-REPLAY.md).
One fixture and fixed warm-first execution give no speedup estimate.

The separately implemented audit checked the published package files,
exact imported snapshots, request, search strings, recorded archive
bytes, C results, output digests and the fixed outcome matrix. All
eight altered records per series were rejected, covering omission,
duplication, reordering, wrong snapshot, reversed search, stale probe,
altered input and changed verdict. It shares the producer receipts and
the native toolchain. Selection is inferred from behavior and inputs.
The runner did not trace file opens or retain full matching ELFs.
Daemons and physical roots differ across orders. The result is
conditional on these controlled layouts.

## Provenance and reproduction

The [protocol](protocol.md), [inputs](inputs.json), [runner](run.py)
and [audit](audit.py) were fetched from PR #1098 at
`dae55f2eaec9114faa2873962883917feb05883e`. Before measurement the
published RT-11 tree matched the prepared files and the reference
`a53a71b89ee2c938afec571e81e7862e8d7f1949` was an ancestor. Both
clean worktrees used the published SHA. The [qualified binary](../PRIMED-ARCHIVE-WITHDRAWAL-01/qualified-build.json)
came from `023c590405e6527689e015389b48e3b2ae882f51`. All three
draft trees were `42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`.
Its SHA-256 was `b7e71f952f8989c818f5ad66ad8eb2125d4604bd5dfa3dda6a02c5bc09a45d94`.
All 12 tool hashes matched the qualification and build receipts before
execution. Tool versions included Rust 1.85.1, Python 3.12.16, GCC
14.2 and GNU binutils 2.44. Paths in the records are host-local.

To check the archived evidence from the repository root use Python 3.12
with assertions enabled. For fresh reproduction use the separate
worktrees and exact commands in the [protocol](protocol.md#decision-rule-and-budget)
with the qualified executable.

~~~sh
d=research/toolchain-and-collaboration/RT-11/STATIC-SEARCH-ORDER-01
python3 -B "$d/audit.py" "$d/first.json.gz" "$d/clean.json.gz"
~~~

For c2 the remaining discriminating test needs a maintained remote
admission path. Prime a reusable result, reverse lookup order with
the same slot digests, then change reader authorization separately.
Compare actual served results, refusals and compiler activity against
fresh controls before attributing any hit to a safe admission rule.
