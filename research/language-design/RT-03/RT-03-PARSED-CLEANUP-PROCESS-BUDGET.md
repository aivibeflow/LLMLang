# RT-03 — Ordinary process deadlines on the composed parsed cleanup workload

- **Registry study** — `source-paths-and-cleanup`, criterion `c3`
- **Local ID** — `RT03-PARSED-CLEANUP-PROCESS-BUDGET-01`
- **Baseline** — `489f4f227125481d5ae194185a82c8ef04a6b109`
- **Evidence** — Ordinary process-case admission, exact runtime traces and compiler identities
- **Decision status** — Exploratory
- **Updated** — 2026-12-20

## Question

The [parsed ownership and cleanup study](RT-03-PARSED-OWNERSHIP-CLEANUP.md)
observed cross-call transfer, cooperative cancellation, work accounting
and ordinary unwind. Its divergent destructor was externally monitored.
The [analysis-budget study](RT-03-PARSED-CLEANUP-ANALYSIS-BUDGET.md)
found no ordinary termination obligation on those exact source bodies.
Its solver resource limits applied to an independent scalar proof.
The [panic study](RT-03-PARSED-CLEANUP-PANIC.md) observes an additional
native destructor path without finding a cleanup-aware termination
analyzer. This study asks a narrower question about a maintained
boundary on the actual composed source. Can ordinary publication
preserve a reachable cleanup timeout and refuse the case, while
distinguishing it from the authored work budget and from a stale
finite process claim after a provider rebind?

## Workload and exact changes

The runner reauthors all eleven historical canonical bodies. Ten
original non-entry implementation identities and the exact historical
three-step replacement identity match the original receipt. The
original dispatcher body is kept byte-for-byte, with an I32 signature
when exposed as a callable helper. Its formerly selected executable
signature was `ExitStatus`. Retaining that signature on a helper
reached the [observed native type refusal](PARSED-CLEANUP-PROCESS-BUDGET-01/initial-entry-refusal.json).
The new process entry still returns `ExitStatus` and selects a case
by argument count. This is necessary because the stock monitor clears
the candidate process environment. The observer gains a case selector
and preserves the previous logging and synchronization operations.
The stock process route uses its fixed unoptimized build. The earlier
external replay used its own optimized artifact.

For the finite cohort, six process cases compare the previous
normal, cancellation, work-budget, typed error, native panic and
composed cancellation/budget/unwind histories. The same ordinary
budget rebind replaces the two-step literal with the historical
three-step implementation. A stale claim still expects the former
work-budget result and ordered trace. A corresponding fresh claim
uses the updated independent observations. The original abort and
standalone divergent cases are outside the finite cohort.

The additional composition invokes the same original callback
successively for cooperative cancellation, returned ownership with
the selected work budget, and the original divergent destructor.
The adapter records whether the work arm used all three steps or was
left incomplete. The stock process requirement deliberately demands
the corresponding trace with subsequent ordinary cleanup and normal
exit. The [preregistration](PARSED-CLEANUP-PROCESS-BUDGET-01/protocol.json)
records the exact hypotheses and the mandatory captured-stream fields.

```mermaid
flowchart LR
    A["Exact parsed callback and original owned bodies"] --> B["Ordinary finite case matrix"]
    A --> C["Cancel, run bounded work, enter divergent destructor"]
    B --> D["Change budget binding from two to three steps"]
    D --> E["Stale claim refuses; refreshed finite claim passes"]
    C --> F["Same emitted ELF observed under an independent one-second bound"]
    C --> G["Ordinary five-second process-contract watchdog"]
    F --> H["Retain ordered partial trace"]
    G --> I["Retain TIMEOUT and refuse required publication"]
```

The work counter limits how many application steps the body takes.
The two runtime monitors bound observation of an executable.
None of these bounds is a limit supplied to a source termination
analyzer.

## Observations at both budgets

| Selected body and ordinary claim | Stock process observations | Required commit |
| --- | --- | --- |
| Fuel two, matching finite claim | All six process cases passed. Mode 2 ran two work steps, emitted 82 for remaining work and exited 20. Mode 7 completed the authored unwind after marking its incomplete work. | Published as `TESTED_WITH_ASSUMPTIONS` |
| Fuel three, stale fuel-two finite claim | Four cases passed. Mode 2 and mode 7 failed the old contract. Mode 2 ran three work steps, emitted 83 for complete work and exited zero. Mode 7 retained the overflow unwind and updated the work outcome. | Refused with `VerificationFailed` |
| Fuel three, matching updated finite claim | All six process cases passed on the same emitted Rust source as the stale comparison. | Published as `TESTED_WITH_ASSUMPTIONS` |
| Fuel two, composed divergence | Stock process row records `TIMEOUT`. The exact same ELF's independent prefix reaches cleanup marker 104 after two work steps and status marker 191. | Refused with `VerificationFailed` |
| Fuel three, composed divergence | Stock process row records `TIMEOUT`. The exact same ELF's independent prefix reaches cleanup marker 104 after three work steps and status marker 190. | Refused with `VerificationFailed` |

The bounded prefix records cancellation observation and owner cleanup,
followed by the transferred owner's work and cleanup. Both exact
divergent branches then transfer the selected owner, enter the
destructor for tag four and return no subsequent close marker 204.
The independent check obtains this prefix from the compiled process
with the same eight inert arguments and empty environment, before the
stock process gate runs that image. The prefix and the stored stock
result are separate observations of the same executable. The
independent monitor stops after one second and the stock
[process monitor](https://github.com/aivibeflow/LLMLang/blob/489f4f227125481d5ae194185a82c8ef04a6b109/draft/src/server/process_contract.rs#L288)
uses its existing five-second wall deadline. Its deliberate
`{"status":"TIMEOUT"}` output does not retain partial stdout.
The observed timeout keeps the case unresolved as a termination
question. The admission rule treats it as failure to establish
the stated process contract and refuses publication.

The formal status in all five candidates is
`ASSUMPTIONS_RECORDED`. The retained ordinary report assumes the
foreign observer and eight hosted task primitive boundaries. These
are separate from the executable process cases. An ordinary request
without process execution reports `PROCESS_CASES_PENDING` and does
not compile the process image.

## Reproduction and evidence class

The [runner](PARSED-CLEANUP-PROCESS-BUDGET-01/check.py) checks the exact
historical source and prepared server identities. It records distinct
images for verification and commit. The [compiler observer](PARSED-CLEANUP-PROCESS-BUDGET-01/capture-rustc.py)
forwards the same compiler command and records the generated Rust
source and temporary ELF before returning to the unchanged stock
process monitor. The replay does not archive an executable. The
[audit](PARSED-CLEANUP-PROCESS-BUDGET-01/audit.py) compares the original
and revised run against the pinned historical case traces, checks the
exact selected binding and receipt status, and independently
reconstructs the two divergent prefixes from the observed finite
arms and the original destructor witness. It normalizes only the
variable stderr path content for the panic disposition and retains
the verbatim process reports in the archived receipts.

[Seed 37](PARSED-CLEANUP-PROCESS-BUDGET-01/replay-37.json.gz) and
[seed 91](PARSED-CLEANUP-PROCESS-BUDGET-01/replay-91.json.gz) agree on
all categorical observations and their ordered traces. There are
40 recorded stock process-case rows across the two seeds, including
four timeout rows. Each required commit compiles its own process
image and checks the same requirement. The exact per-invocation
identities are kept in the receipts. The two stale and refreshed
three-step candidates compile the same Rust source hash. Changing
the selected work implementation changes that source hash between
the two-step and three-step versions. The [audit ledger](PARSED-CLEANUP-PROCESS-BUDGET-01/audit.json)
records the final observations. The diagram and table explain
the categorical outcomes and no throughput or timing comparison
was measured.

Use Linux x86-64, the prepared server built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and Rust 1.85.1 with
its ordinary verification environment. The runner keeps one
candidate in a private temporary catalog at a time.

```sh
study=research/language-design/RT-03/PARSED-CLEANUP-PROCESS-BUDGET-01
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    > "$out/$seed.json" || exit 1
  gzip -n -c "$out/$seed.json" > "$out/$seed.json.gz"
done
python3 -B "$study/audit.py" "$PWD" "$out/37.json.gz" "$out/91.json.gz" |
  cmp "$study/audit.json" -
```

## Remaining criterion

The ordinary process gate now preserves a concrete reachable cleanup
timeout on the exact composed workload and distinguishes its two
work-budget revisions. This is bounded execution. A checked source
termination model that derives the required obligations and reaches `UNKNOWN` under a
small analyzer budget, with a separately warranted result under a
higher analyzer budget, is still missing for this workload. A formal
route must check the generated obligations and independently establish
applicable primitive and source correspondence under
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
The [Stage 1 criterion](../../research-management/registry/stage-1.json)
therefore stays open. Local links and evidence were checked.
Hosted Mermaid rendering and independent human review remain pending.
