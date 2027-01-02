# RT-33 — Projected provider replacement, iterator progress, and the recursion boundary


- **Registry study** `vcg-04-modular-generation`, c3 and c4
- **Experiment** `VCG-MODULAR-WAVE-01`
- **Status** Completed for the registered nine-arm batch. Both broader criteria remain open.
- **Baseline** `153976c60f209f761da543f3a8b7e3e3760287f9` on main
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)

## Question and registration

Can an ordinary verification run distinguish a provider that meets its own state rules but breaks its caller's invariant from a caller that redirects its own write? Does a maintained iterator query distinguish a stalled cursor from an advancing cursor that loses correspondence with the number of calls? At what stage does the ordinary Toolchain refuse a self-call whose argument would decrease?

The [protocol](VCG-MODULAR-WAVE-01/protocol.json) and [source templates](VCG-MODULAR-WAVE-01/bodies.json) were first pushed at `582c79815797cfe372c7a13ecc6e67b4c181ae4f`. Before executing any arm, `ab830b4b21d310fbe450b4a27cae2f65f7d2dd7b` pinned the freshly built server, corrected the scalar guard and subtraction templates to use the maintained binary-expression encoding, clarified the write roster wording, and froze the [capture runner](VCG-MODULAR-WAVE-01/capture.py). A Git remote read independently confirmed that exact branch tip before the first run. All nine arms ran on both registered seeds. The predictions, roster, and budgets remained the same across this pre-observation correction. A refused positive, accepted negative, mismatched role or formula, or timeout falsifies the corresponding prediction.

Earlier work checked a [projected exclusive call](RT-33-VCG-PROJECTED-CALL.md), [two independent parent writes](RT-33-VCG-CROSS-PARENT-WRITES.md), and [repeated shared observations](RT-33-VCG-REPEATED-OBSERVATION.md). This batch changes the identity of a locally conforming exclusive provider and, independently, changes a subsequent caller write while retaining the provider. The [split](RT-33-VCG-SPLIT-LOOP-RANK.md) and [filter](RT-33-VCG-FILTER-BUDGET.md) studies separate functional loop checks from an external rank model. Here the ordinary position iterator exposes a strict cursor-progress clause inside its transmitted formula. The [recursive arena model](RT-33-NATIVE-VCG-RECURSION.md) explains why a well-founded rank and exact actual argument both matter. The new recursion arms test the ordinary authoring boundary for local exact pins.

## Method and evidence boundary

The maintained server received regular MCP package creation, editing, stored graph inspection, verification and publication requests in disposable catalogs. The forwarding wrapper recorded solver input and passed it to the pinned Z3 executable. The separate [auditor](VCG-MODULAR-WAVE-01/audit.py) derives ordered state roles and executes a restricted source-step model, interprets the captured goals without calling Z3, and checks the ordinary binding and outcomes. It accepts the stored SPG (semantic program graph) as the selected source, compares its contents with the registered templates, and checks that result rows bind the correct implementation, rules, projection and write paths. This supplies bounded semantic correspondence. Full Toolchain translation, verifier infrastructure, the solver where used by the ordinary gate, and the transport observer are outside that independent check.

```mermaid
flowchart LR
    A["Fixed body and contract edits"] --> B["Ordinary identity resolution"]
    B -->|State or iterator accepted| C["Verify stored source"]
    B -->|Exact self-reference cycle| D["Atomic authoring refusal"]
    C --> E["Native role reports and actual solver input"]
    C --> F["Ordinary publication or refusal"]
    E --> G["Independent role and source-step audit"]
    A --> G
    F --> G
```

The path through authoring explains the different evidence available for exact local recursion. The acyclic scalar authoring control reaches stored call compatibility. State and iterator cases go further and exercise generated obligations. An ordinary scope omission experiment at a required admission gate would supply different evidence from altering a detached report.

## Projected state and calls

The callee writes `upper = 2` and then `lower = 1` on a leaf at `left.base`. Its leaf rules cap `upper` at each write and require `lower <= upper` at exit. The caller additionally caps `left.base.lower` at one at each write and requires its disjoint `reserve` field to be preserved at exit. Each caller reference forwards an exact implementation and an unchanged required function-contract hash. The exercised function contract is empty. The substantive call obligations come from the leaf and enclosing structure rules.

Each arm produced three provider state rows and 12 caller rows, including three pre-call observations, six ordered checks over three writes, the leaf's call and enclosing exits, and the caller frame. Every first preview sent 15 negated state goals. The independent finite model evaluated each goal across 30 admitted provider states or 27 admitted caller states from the registered grid. It also compared concrete rejected before/after states and rechecked the ordinary commit disposition.

| Arm | Independent and ordinary outcome | Publication |
| --- | --- | --- |
| Exact provider, direct write to `upper` | All 15 rows verified. The caller frame binds the full ordered footprint and preserves `reserve`. | Published |
| Provider writes `lower = 2` | All three standalone provider rows verified. The owner cap fails at caller step 1, callee step 2, and remains false at the subsequent caller write. | `VerificationFailed` |
| Caller redirects its own final write to `lower` | Same provider identity as the reference. Its checks and nested call rows verify. The owner cap fails at the direct caller write, step 2. | `VerificationFailed` |

Across the three cold previews per repeat, 42 of 45 state rows verified and three were rejected. The warm reference preview kept the same 15 state rows, reported 18 reused state checks and sent no fresh query. The published package contained 15 distinct structure-check obligation identities and verification contexts, with three verified run records per identity after the two previews and commit. The changed inputs were verified in isolated cold catalogs. Those outcomes establish changed-subject rejection, while the warm reference shows reuse only for an unchanged subject in the same catalog.

Detached controls removed and duplicated a state row, substituted an incorrect implementation, and changed a verdict under unchanged inputs. A fifth control used the stale reference callee identity in the changed-provider row. All 13 per-repeat control instances failed the independent roster check. These altered receipts stayed outside ordinary package admission.

## Iterator step and recursion

The iterator's state includes a cursor, the count of callback observations, and the mapping from those callback slots to yielded indices. The first-observation contract relates the returned index to the exact first matched yielded item. Its loop invariant equates the cursor with the call count and requires the prior observations to be nonmatching. A yielded false callback consumes one item and increases the observation count by one. At a representable miss, the native formula also requires the cursor to strictly increase. The two sequence summary roles are body conformance and public refinement for the same stored contract, backed by one query per preview. The checker identified eight disjuncts of the negated query in order and compared them on 24 prefix-correct heads per arm. It separately evaluated the local overflow goal on three directed heads near maximum Usize.

| Source step on a miss | Failing preservation heads | Failing progress heads | Directed overflow goal failures | Ordinary preview and publication |
| --- | ---: | ---: | ---: | --- |
| `index + 1` | 0 | 0 | 0 | `VERIFIED`, published |
| `index + 0` | 6 | 6 | 0 | `UNKNOWN` with countermodel, commit refused |
| `index + 2` | 6 | 0 | 1, at Usize max minus one | `UNKNOWN` with countermodel, commit refused |

The local overflow check allows the modeled legacy overflow at maximum Usize after a yielded miss. The auditor checked the overflow goal only at the directed bounds, without enumerating a huge quantified prefix. A stagnant cursor can coexist with an iterator that still consumes items. A changing cursor cannot prove that the supplier or callback returns normally. A finite residual rank for a normally returning finite supplier is a separate termination premise, and the ordinary report emitted no separate termination role for these arms. The combined query separates the missed-step checks as disjuncts even though its summary roles do not report an individual verdict for each disjunct.

The scalar authoring control stored one call-compatibility edge from `count` to the acyclic `leaf`, with both exact identities and the required `result == 0` contract. Both self-call templates returned `Conflict` with `cyclic local identities: count`. Their workspace projections stayed identical before and after, and neither sent a solver request. For the model on a positive I64 argument `n`, `n - 1` is representable and strictly decreases the nonnegative rank, whereas `n` fails strict decrease already at 1. Both exact self-calls are outside the tested authoring support. The cohort does not measure a recursive verification verdict or native recursive execution.

## Open criteria and the next discriminating tests

| Registry criterion | Evidence from this batch | Remaining prerequisite |
| --- | --- | --- |
| **c3** Exercise and compare emitted call, loop and recursion obligations | Exact projected call and state rules, a frame transition, two iterator conformance/refinement roles, and a local progress clause. Exact recursive candidates were refused during authoring. | An ordinary profile must represent the residual loop measure, its entry and progress premises, the supplier and callback normal-return obligations, and a separate strict-decrease result. The recursive profile must resolve an exact recursive group and retain each guard, actual argument and required contract. Its generator must separately emit functional and rank obligations on those same stored occurrences. Compare the emitted roster and formulas with independent checked rules, including a recursive negative that still decreases but violates its functional contract. Wider frame and effect profiles remain outside this fixture. |
| **c4** Invalidate the result when an obligation, provider, write path or rank changes | Real provider and write-path changes refused publication. Both altered iterator cursors refused on their actual functional queries. A detached auditor refused role deletion and stale subjects. | After the separate rank route exists, change only its measure or recursive argument and verify ordinary refusal of stale or nondecreasing evidence. At the required production admission boundary, remove exactly one required generated obligation or present verified history for a different obligation while keeping source, profile and expected inventory fixed. Show that admission requires regeneration and checking or refuses admission. Detached receipt controls cannot establish this behavior. |

A per-role report for local progress could improve diagnosis while retaining the existing combined formula. Closing either criterion requires a source-bound termination route and observation at the specified admission boundary. No architectural or feature-policy change is proposed.

## Reproduction and quality checks

The raw [seed 37](VCG-MODULAR-WAVE-01/raw-37.json.gz) and [seed 91](VCG-MODULAR-WAVE-01/raw-91.json.gz) archives retain the exact requests and structured replies plus captured solver input, including configured timeouts. The [audited projection](VCG-MODULAR-WAVE-01/audit.json) is byte-identical across the seeds. The auditor compares projected role results and normalized formula bodies. It omits transient workspace and run identities, timestamps, wrapper paths, and SMT process options from the comparison. Raw path differences remain visible in the receipts. There were no timing measurements or statistical extrapolations.

Use Linux x86-64, CPython 3.12.14, Cargo `1.85.1 (d73d2caf9 2024-12-31)`, Rust `1.85.1 (4eb161250 2025-03-15)`, and Debian Z3 4.13.3 with the executable and version pins in the protocol. The server was freshly built with the locked manifest and debug symbols disabled. Its SHA-256 is `c12f24db383b374e709439d19190e3d2f9179380987c5e51e81626584d05630c`. The path to the server binary is a local input. If a rebuild in a different location produces different bytes, record the new identity separately before measuring it as a new run. The Rust executable digest is `f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed`. The server build emitted seven pre-existing dead-code warnings and completed successfully.

```sh
study=research/formal-verification/RT-33/VCG-MODULAR-WAVE-01
registration=ab830b4b21d310fbe450b4a27cae2f65f7d2dd7b
mkdir -p "$OUT"
for seed in 37 91; do
  python3 -B "$study/audit.py" "$study/raw-$seed.json.gz" > "$OUT/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$OUT/audit-$seed.json" || exit 1
  PYTHONHASHSEED="$seed" timeout 180s python3 -B "$study/capture.py" \
    "$SERVER" "$Z3" "$OUT/raw-$seed.json" "$registration" || exit 1
  python3 -B "$study/audit.py" "$OUT/raw-$seed.json" > "$OUT/replay-$seed.json" || exit 1
  cmp "$study/audit.json" "$OUT/replay-$seed.json" || exit 1
done
```

Both archived audits and both fresh runs reproduced the same audited projection from a clean detached worktree. The transition checker reported zero new verdicts against the pinned main revision. The registry checker reported `new report has no study` on this branch, where the report awaits the integrating study link.

Q1 scope, identities and prospective controls are bound by the remote registration. Q2 covers all nine recorded arms per seed. Q3 is the bounded independent semantic and receipt check. Q4 retains the original tests and the exact unmeasured prerequisites above. Q5 covers the report and branch artifacts. Shared registry integration and interim Sol Medium review belong to the integrating wave. The Mermaid source was checked against the call order and evidence boundaries. Hosted rendering was outside this run.
