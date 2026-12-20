# POB-008 sequential FIFO through the ordinary verified scalar route

- **Registry study:** `contract-corpus-routing`, criterion c3.
- **Experiment:** POB008-SEQUENTIAL-FIFO-01.
- **Baseline:** `615f369de38f4919b191ffd00b6828c0b21e1a6b`.
- **Evidence:** Independently generated transition relation, exact submitted Boogie inputs, ordinary commit and native histories.
- **Decision status:** No queue implementation or concurrency policy adopted.

## Question and method

[POB-008](cases/POB-008.json) checks all sequences of at most four
enqueue-zero, enqueue-one and dequeue operations. The result
contains the removed values in order and the final queue. This
study asks whether ordinary LLMLang defines the same sequential
transition and whether a newest-first source fails the original
claim. The [preregistered protocol](POB008-SEQUENTIAL-FIFO-01/protocol.json)
sets the complete history set, the encoding and falsifiers.

The [source bodies](POB008-SEQUENTIAL-FIFO-01/bodies.json) encode
zero as decimal digit 1 and one as digit 2. The oldest item is the
least significant digit; zero is the empty queue. State is stored in
one I64. The return packs the next queue and a tag distinguishing
enqueue, empty dequeue, and dequeue of zero or one. The independent
oracle uses ordinary sequences, removes the first element for FIFO
or the last element for the negative control, and encodes only
after applying the transition. It generates 61 exact state and
operation pairs. Full states admit dequeue only.

| Check | Observed result and independent evidence |
| --- | --- |
| Carry the exact table into ordinary proof and publication. | The positive body and public refinement verify. The selected SPG body uses the exact provided contract and binding. The captured verifier input includes each eligible table row and the declared result clauses. |
| Execute every original history on the actual native route. | All 121 histories, including the empty one, matched the independent model at O0 and O3. Each mode made 426 observed calls. Each step checks the next queue and exact operation response. |
| Distinguish newest-first behavior. | The ordinary verifier rejects the mutant body and refuses commit despite equal public and provided declarations. The separate finite history oracle shows 16 affected full histories. The verifier confirms input `q=12, op=2`, where the newest-first packed result is 10 and the expected FIFO result is 7. |

```mermaid
flowchart LR
    H["All histories of at most four commands"] --> O["Independent list transition and exact tag"]
    O --> T["61 declared state/operation rows"]
    T --> V["Ordinary proof and publication"]
    V --> N["Native O0/O3 step on each prefix"]
    V --> R["Refuse newest-first source"]
    O --> N
    O --> R
```

At the confirmed witness, decimal 12 encodes the sequence
([1,0]), with 1 oldest. FIFO removes 1 and leaves packed state 1
with tag 3, for return 7. The altered operation removes 0 and
leaves packed state 2 with tag 2, for return 10. The positive
[submitted input](POB008-SEQUENTIAL-FIFO-01/captured/reference.bpl)
and [mutant input](POB008-SEQUENTIAL-FIFO-01/captured/mutant.bpl)
retain the same table scope and distinct source lowering.

The table includes a dequeue from a full four-item state. It is
part of the exact source obligation. No history of length at most
four dequeues after building a full four-item state, so this row
does not count as a native history observation. The finite
experiment provides no linearizability, shared-memory scheduling or
unbounded queue guarantee.

## Reproduction and remaining boundary

Use CPython 3.12.14 and the [prior ordinary verifier environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts).
The [runner](POB008-SEQUENTIAL-FIFO-01/check.py) pins the exact
prepared server source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
and stores exact solver input and observed native digests. The
[first](POB008-SEQUENTIAL-FIFO-01/raw-37.json) and
[second](POB008-SEQUENTIAL-FIFO-01/raw-91.json) runs have identical
verified claims, captures, native observations and refusal witnesses.
The [comparison](POB008-SEQUENTIAL-FIFO-01/evidence.json) shows
equal O3 ELF digests and different whole O0 digests at equal sizes.
The cause of the artifact difference was not tested. Both build
receipts are `unchecked` independently of verified source publication.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB008-SEQUENTIAL-FIFO-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/captured-$seed" > "$out/$seed.json" || exit 1
  diff -qr "$study/captured" "$out/captured-$seed" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" > "$out/evidence.json"
```

No timing was measured. The artifact and public proof scope remain
restricted to this sequential encoding, and
[other benchmark families](../../research-management/registry/stage-1.json)
remain open. Diagram consistency was checked locally. A hosted
rendering and separate technical review were outside the run.
