# RT-38 composition of PC99 physical load observations

The [GRUB handoff experiment](RT-38-SEL4-X64-LOADER-MATERIAL.md) compares the bytes of each segment against two exact upstream seL4 ELFs before the kernel executes. For [X64-M3](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria), a later argument consuming those observations needs a precise statement about which physical addresses they justify. This study proves the composition rule over three physical segments and checks the actual layout bounds from the pinned load receipts.

## Material relation and proof

The [older layout model](X64-ELF-CLOSURE-01/Layout.lean) classifies an address as outside the segment, inside its zero-filled tail, or inside its file-backed prefix with a computed file offset. The new adapter applies that relation to the physical base. A combined address lookup returns the first segment's material at that address. Lean checks that an ordered triple has no ambiguous byte even though the lookup is written in a fixed order. A separate theorem derives one pointwise memory relation over the union from three local agreement premises. The file-bound lemma limits file-backed readings to the admitted image size.

```mermaid
flowchart LR
  Layout["Pinned ELF identities and segment bounds"] --> Scope["Lean checks ordering, gaps and file extents"]
  Dumps["Observed per-segment RAM equality"] --> Premise["Per-segment agreement premise"]
  Scope --> Join["Unique material and conditional union agreement"]
  Premise --> Join
  Join --> Later["Initial RAM relation for a later binary proof"]
```

The proof consumes observations as explicit premises. Lean verifies relationships between the file, RAM functions and decoded intervals. Python and the preceding Bochs replay remain responsible for decoding the exact ELF and comparing its bytes with the observed RAM. Enlarging one memory interval to cover the gaps would assign a value to bytes that the loader receipts do not cover. Leaving three separate equations would give a downstream proof no explicit lemma for their union.

## Results and scope

Lean checks three general results and 30 exact-layout facts across the two profiles. In each profile, the three segment beginnings are file backed, the three tail beginnings are zero-fill, and the first byte after the first segment and the exclusive end of the third segment have no origin. Each file extent is within the pinned ELF size. The three negative examples per profile prove that swapping the first two ranges or introducing a one-byte overlap breaks the ordering predicate, and that shifting the last file range so its end is one byte beyond the input breaks its extent bound.

The union agreement theorem has no reported axioms. File bounds and uniqueness depend on `propext` and `Quot.sound`; the [receipt](PC99-LOAD-COMPOSITION-01/evidence.json) preserves the independent axiom reports for both the reused and new proofs. The results are conditional on the segment observations and on the exact decoded layouts. This covers neither the Multiboot2 information structures nor physical bytes in the gaps. Later address translation, target ISA semantics, platform correspondence and the composed binary theorem remain open.

## Reproduction

Use Lean 4.36.0. The [runner](PC99-LOAD-COMPOSITION-01/check.py) checks the old model, exact build receipt and exact load receipt against revision `c85c8a892d035670601ee456259013083dc5a555`, then compiles the [new model](PC99-LOAD-COMPOSITION-01/Load.lean) and generated fixture facts. Seeds 37 and 91 produce byte-identical reports. The diagram order and edges were checked against the model and receipts. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/PC99-LOAD-COMPOSITION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" "$out" > "$out/compose-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/compose-$seed.json" || exit 1
done
```
