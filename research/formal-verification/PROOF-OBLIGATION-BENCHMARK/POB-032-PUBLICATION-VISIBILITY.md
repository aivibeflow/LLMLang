# POB-032 — Stipulated visibility and hosted release/acquire publication

- **Registry study** — `contract-corpus-routing`, criterion `c3`
- **Benchmark** — [POB-032](cases/POB-032.json), obligations O1 and O2
- **Local ID** — `POB-032-PUBLICATION-VISIBILITY`
- **Baseline** — `341e984f3976185cbcd00f98bedc462025aeb7d9`
- **Status** — Finite routes and three hosted histories executed
- **Evidence** — Ordinary verification and required publication, exact submitted solver bytes, and ordinary hosted native observations
- **Decision status** — Exploratory
- **Updated** — 2026-12-20

## Problem and exact inputs

[POB-032](cases/POB-032.json) stipulates a synchronization edge under
which the reader is required to see the initialized payload. The
benchmark models the edge and requested stale read as two Booleans.
Its O1 is the conditional visibility proposition. O2 requires returned
payload one within the stipulated assumption, with O1 as a prerequisite.
The original [oracle](composed_oracles.py) also evaluates both
propositions outside that assumption. Such rows are useful diagnostics
and do not count as contract failures.

The finite Toolchain subjects encode each Boolean as I64 zero or one.
For each original variant, the runner submits two ordinary proof
requests. O1 checks the conditional postcondition over both edge
values. O2 places the edge assumption in the precondition and checks
the returned value. The independent audit recombines the two results
according to the benchmark dependency. The native finite sample
executes the same exact algorithm bodies and includes all rows.

| Edge | Stale choice | Corpus label | Reference and alternative | Mutation | POB outcome |
| --- | --- | --- | --- | --- | --- |
| false | false | Outside assumption | 1 | 1 | O1 true by implication; O2 value true |
| false | true | Outside assumption | 0 | 0 | O1 true by implication; O2 value false |
| true | false | Admitted normal | 1 | 1 | Both obligations hold |
| true | true | Admitted boundary for the positives; admitted negative for the mutant | 1 | 0 | Both obligations hold for the positives and fail on the mutant |

The four rows apply independently to all three variants, so the
[finite audit](POB-032-PUBLICATION-VISIBILITY/audit.json) has twelve
explicit criterion and admission labels. The two outside rows per
variant never become benchmark failures. The O1 Toolchain premise
allows them solely to check the conditional formula.

## Ordinary verification

| Subject | Ordinary observation | Traceability |
| --- | --- | --- |
| Reference at O1 and O2 | Body conformance and public refinement verified, each required commit published. | The independent audit interprets the selected submitted procedure and precondition, with four O1 or two O2 admitted Boolean pairs. |
| Alternative at O1 and O2 | Both ordinary checks verified, both required commits published. | The explicit edge selection returns the same four values as the reference. |
| Stale-permitting mutant at O1 and O2 | Body conformance rejected and required commit returned `VerificationFailed` at each goal. Refinement of the declared contracts verified separately. | Each exact counterexample is `edge=1, stale=1`, observed zero and `confirmed-source`. |
| Whole hosted ordered operation, strong result | Authored, then body conformance and public refinement were both `UNSUPPORTED`; required commit returned `VerificationFailed`. | The exact report states that the verifier has no applicable model for the reachable native primitives. The declared primitive contracts and their identities appear as assumptions. |
| Same native bodies, plain contract | Ordinary publication reports `ASSUMPTIONS_RECORDED`; native builds report `unchecked` and return the values below. | The exact body and unsupported strong subject are compared independently of the native output. |

The initial hosted proof request required result three unconditionally
and was refused before submitting an applicable proof. Its
[initial protocol](POB-032-PUBLICATION-VISIBILITY/protocol-initial.json)
and [exact proof records](POB-032-PUBLICATION-VISIBILITY/hosted-initial.json) are preserved. The [amended protocol](POB-032-PUBLICATION-VISIBILITY/protocol.json)
allows the documented `-1` sentinel for thread-start or join failure
and requires result three otherwise. The amended request retains the
same unsupported body and refinement dispositions. The finite
predicates and all runnable bodies are identical in the two rounds.

## Hosted histories

The ordinary Toolchain package allocates a fresh atomic flag, payload
and acknowledgment per invocation. A scoped host thread performs the
reader, while its parent runs the writer. In the ordered history,
the parent initializes the payload with a relaxed atomic store, then
release-stores one to the flag. The child polls that flag with
acquire loads before reading the payload. The only flag write of one
is the selected release, which fixes the intended read-from
relationship for the successful observation. Both controls use
atomic accesses. The child acknowledges the sample by release-storing
to the acknowledgment, with a parent acquire after that sample. This
orders the delayed writer actions in the controls.

```mermaid
flowchart LR
    A["Three fresh atomics"] --> B["Initialize payload, then release flag"]
    A --> C["Read pair before any writer publication"]
    A --> D["Release flag, delay initialization until after read"]
    B --> E["Acquire sees 1 and reads payload 1"]
    C --> F["Flag 0, payload 0"]
    D --> G["Acquire sees 1 and reads payload 0"]
    E --> H["Meets both publication premises"]
    F --> I["Outside synchronization assumption"]
    G --> J["Outside prior-initialization assumption"]
```

| Controlled history | Native flag / payload | Observations across both builds and seeds | Premise |
| --- | --- | ---: | --- |
| Initialize before release | 1 / 1 | 32 | Stipulated edge and prior initialization |
| Read before writer publication | 0 / 0 | 32 | No observed publication edge |
| Release flag before initializing payload | 1 / 0 | 32 | Flag edge present, prior initialization absent |

In the last history the writer cannot initialize the payload before the
reader samples it because it waits for the explicit acknowledgment.
This is an ordered counterexample to omitting the initialization
premise. It supplies no observation of a forbidden stale read after
a correctly sequenced release. These three bounded histories do not
provide evidence for completeness of the hardware memory model.
[ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) defines the
underlying order and coherence obligations. The [hosted shared-slot
experiment](../../compiler-and-translation/RT-13/RT-13-SHARED-SLOT-ATOMIC.md)
covers a different publication workload over multiple target routes.

## Replay

The [canonical bodies](POB-032-PUBLICATION-VISIBILITY/bodies.json) and
[runner](POB-032-PUBLICATION-VISIBILITY/check.py) exercise the ordinary
package tools and a fresh import catalog. The tested binary comes from
Toolchain source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`.
It is pinned by SHA-256 in the protocol. The driver records exact
Boogie and Z3 identities and preserves the [submitted inputs](POB-032-PUBLICATION-VISIBILITY/wire/).
The [seed 37](POB-032-PUBLICATION-VISIBILITY/replay-37.json.gz) and
[seed 91](POB-032-PUBLICATION-VISIBILITY/replay-91.json.gz) receipts
preserve each ordinary disposition and observed result. The finite
bodies, proof inputs, native finite rows and hosted observations agree.
The hosted strong obligation and context IDs and whole ELF digests
vary across the two replays, and retain their recorded values.

The [audit](POB-032-PUBLICATION-VISIBILITY/audit.py) enumerates all
benchmark rows, compares exact labels with the pinned corpus, evaluates
the actual selected Boogie body and checks the wire preconditions on a
16-point diagnostic domain for every finite subject. It distinguishes
the hosted verification refusal from its actual separately published
plain native executions. There are 48 native finite evaluations and
96 native hosted evaluations across seeds and optimization levels.
The table conveys all measured outcome categories directly.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-032-PUBLICATION-VISIBILITY
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    "$BOOGIE" "$Z3" "$out/$seed-wire" > "$out/$seed.json" || exit 1
  gzip -n -c "$out/$seed.json" > "$out/$seed.json.gz"
done
diff -qr "$out/37-wire" "$out/91-wire"
diff -qr "$study/wire" "$out/37-wire"
python3 -B "$study/audit.py" "$PWD" "$out/37-wire" "$out/37.json.gz" "$out/91.json.gz" |
  cmp "$study/audit.json" -
```

## Limitation and next exact check

The finite O1 and O2 evidence closes this specific scalar comparison.
The ordinary native proof request remains unsupported, even with the
explicit host error outcome. A next test requires an exact supported
native model that distinguishes the payload initialization from the
flag publication and supplies a submitted obligation for the hosted
function. The [stage criterion](../../research-management/registry/stage-1.json)
remains open. No architecture or language rule changes. Local links
and evidence were checked; hosted Mermaid rendering and independent
human review remain pending.
