# POB-006 cleanup through emitted Rust control flow

- **Registry study** `contract-corpus-routing/c3`
- **Benchmark** [POB-006 O1](cases/POB-006.json)
- **Experiment** `POB006-EMITTED-MIR-01`
- **Baseline** [Pinned revision](POB006-EMITTED-MIR-01/baseline)
- **Status** Exact bounded compiler-output comparison completed; the ordinary formal O1 remains open

## Question and scope

Can the original zero-through-three-resource cleanup traces be recovered from the Rust compiler's emitted control flow rather than assuming a lexical release order? The [symbolic projection](POB006-SYMBOLIC-CLEANUP.md) modeled reverse lexical cleanup and an escaped owner, then matched that model to the [native ordered process observations](POB006-ORDERED-PROCESS.md). This experiment follows the actual generated Rust MIR normal control flow, including explicit Drop successors and moved locals, and compares it with new ordinary process outputs for the same bodies.

The [preregistered scope](POB006-EMITTED-MIR-01/protocol.json) requires rejection of unhandled traversed instructions and agreement with all native traces and exit values. It also distinguishes an omitted or duplicated release from a release-order change. This matters because O1 names exactly-once release after acquisition, while the ordered process receipt checks the stronger exact sequence. A reordering that preserves O1 still violates that receipt.

```mermaid
flowchart LR
    A["Exact original LLMLang bodies and required process cases"] --> B["Ordinary generated Rust and linked ELF"]
    B --> C["Repeat same rustc input with MIR emission only"]
    B --> D["Actual native descriptor event and mask trace"]
    C --> E["Follow MIR branches, moves and Drop calls"]
    E --> F["Match native trace and recompute exact O1 boundary"]
    D --> F
```

## Method

The [rustc mirror](POB006-EMITTED-MIR-01/mirror-rustc.py) first forwards the actual compile unchanged. While the same generated source and compiler arguments are still present it repeats the invocation with MIR emission and a separate output. It records generated-source, ELF and MIR SHA-256 values and the actual namespaced static archive link. The ordinary verification command still executes the first ELF. MIR is an additional compiler representation for the same Rust input and is not presented as a checked proof of ELF translation.

The [reader](POB006-EMITTED-MIR-01/audit.py) locates exact selected source functions by their retained implementation hashes. It starts from the generated LLMLang entry function, follows ordinary successors for each real registered input, and interprets the bounded subset of the emitted Rust operations needed by the actual paths. For each resource destructor, it checks the emitted Drop wrapper's exact disposal target, then follows its scalar tag arithmetic to the known foreign observer boundary. That last boundary assumes the published observer's contract for a valid resource. The actual native descriptor masks and event all-close checks observe that same premise at the tested inputs. The reader does not execute or infer unwind successors, arbitrary MIR statements, or machine-level kernel behavior.

Small scratch perturbations remove the first selected normal drop, make the next statement repeat its owner, or swap the two owners. They are never compiled into a descriptor program. Unreleased or already moved/dropped locals are refused by the reader. Swapping two otherwise valid releases preserves O1 but changes the exact process receipt. Separate event-stream perturbations independently show the same distinction for both three-resource inputs.

## Results

| Candidate | New native traces matching the MIR reader per replay | O1 at original inner marker | O1 at outer marker |
| --- | ---: | ---: | ---: |
| Reference | 8 of 8 | 8 of 8 | 8 of 8 |
| Deferred | 8 of 8 | 5 of 8 | 8 of 8 |

For nonempty deferred failures the newest resource moves to the outer scope and remains live at the first marker. Its later drop is present in MIR before the outer marker, and the native process ends with the same zero descriptor mask. Both replays detect the same three normal-MIR perturbations. There is no emitted ordinary source-bound multiset/order obligation for these Drop bodies. The actual process verifier reports `ASSUMPTIONS_RECORDED` for the formal portion and passes the required process cases. This strengthens source-to-compiler-output correspondence at the finite normal paths and still leaves the original generated-formal criterion open.

The categorical table is sufficient for the finite results. There is no timing, device workload, unchecked runtime effect or production behavior change.

## Reproduce

The [capture runner](POB006-EMITTED-MIR-01/check.py) uses the exact prepared server and prior [ordered process fixture](POB006-ORDERED-PROCESS-01/check.py). The retained [first](POB006-EMITTED-MIR-01/seed-37/replay.json) and [second](POB006-EMITTED-MIR-01/seed-91/replay.json) ledgers have the actual output evidence, compressed MIR and artifact identities. Use the ordinary Rust 1.85.1 and Linux x86-64 verification environment. The initial wrapper assumed the imported static archive retained its user-facing name; the completed replays record the actual ordinary namespaced link instead. The diagram was reviewed against the executed route. Hosted rendering was not tested.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-EMITTED-MIR-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --output "$out/$seed"
done
python3 -B "$study/audit.py" "$out/37" "$out/91"
```
