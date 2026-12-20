# RT-11 rustc metadata views after a consumed contract edit

- **Registry study** `compiler-invalidation`, criterion c2.
- **Experiment** ORDINARY-RUSTC-DECODED-METADATA-01.
- **Review baseline** `0bbb18f085bb698f70aa097c48a192b5d7f0ee54`.
- **Ordinary authoring baseline** `489f4f227125481d5ae194185a82c8ef04a6b109`.
- **Evidence** Exact reconstructed archives, stock compiler diagnostic and independent output audit.

The [ordinary incremental comparison](RT-11-ORDINARY-RUSTC-INCREMENTAL.md) observes three reused code generation objects after an edit that invalidates consumed proof evidence. The [downstream consumer replay](RT-11-ORDINARY-RUSTC-METADATA-CONSUMER.md) narrows the differing Rust archives to serialized metadata while recording matched outcomes for the tested consumers. This experiment asks whether the same official Rust release exposes a difference in its decoded metadata about the two edited archives. The [registered scope](ORDINARY-RUSTC-DECODED-METADATA-01/protocol.json) fixes the unchanged earlier capture and one archived old-version negative control.

```mermaid
flowchart LR
    A["Exact ordinary warm and fresh archives"] --> B["Check pinned archive bytes and source identities"]
    B --> C["Same rustc release lists five metadata views"]
    B --> D["Independent format-9 header check"]
    C --> E["Compare edited peers and old-version control"]
    D --> E
    E --> F["Keep unprinted data and full-archive gap open"]
```

A difference in any measured diagnostic field would invalidate equality at that boundary. If the selected old archive produced the same root and public item view as the edited subjects, the control would fail to distinguish the intended edit. The first attempt used the later review checkout for the ordinary capture. Its pinned stage-3 registry check correctly refused because the newer checkout already contains follow-up evidence. The two successful runs use the historical checkout for authoring and the current baseline for the review inputs.

## Results

On the exact warm and clean v2 archives, all five diagnostic outputs agree byte for byte. The combined output has 140 lines, the root view 32, the item tree 105, and the feature and language-item views three each. The root lists 19 dependency records. For v1 versus v2, the root differs at the crate hash, the item view changes six names and both short views still agree. The changed items contain two exported functions, one restricted function and three public record structs.

The stock decoder agreement extends beyond the earlier independently read header. It still leaves a 1,792-byte serialized metadata payload difference and a 1,791-byte root offset difference. The experiment exercises fields printed by the selected diagnostic. It does not derive equivalence of every metadata table, MIR body, debug payload or future consumer. Unequal full archives remain distinct artifacts. The [raw receipts](ORDINARY-RUSTC-DECODED-METADATA-01/raw.json) preserve both hashes and all printed fields. The [independent assessment](ORDINARY-RUSTC-DECODED-METADATA-01/evidence.json) measures the root and item differences from that raw output and checks the exact header offsets.

A claim that the cache reused an invalid result would require a differing relevant observation for a supported consumer. A claim of full ordinary artifact equivalence would require an independent account of the unprinted fields or exact bytes. Neither claim follows from the diagnostic. Criterion c2 remains open for explanatory work at those boundaries.

## Reproduction and review

Use the same server and Rust 1.85.1 binaries as the earlier capture, and the exact historical authoring checkout. The optional diagnostic flag is enabled only in a new subprocess after the ordinary published archive has been rebuilt. Nothing changes the build or verification context. [Runner](ORDINARY-RUSTC-DECODED-METADATA-01/check.py) · [Independent audit](ORDINARY-RUSTC-DECODED-METADATA-01/audit.py)

```sh
study=research/toolchain-and-collaboration/RT-11/ORDINARY-RUSTC-DECODED-METADATA-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" --checkout "$PWD" --author-checkout "$RT11_BASELINE"     --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC_RESEARCH" > "$out/$seed.json" || exit 1
  cmp "$study/raw.json" "$out/$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$study/raw.json" > "$out/evidence.json"
cmp "$study/evidence.json" "$out/evidence.json"
```

Two seeds agree on complete recorded output and byte identities. The diagram was checked against the exact build and independent diagnostic boundaries. External reproduction and full serialization equivalence remain open.
