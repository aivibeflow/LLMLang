# RT-05 a common archive for recursive values, native providers and proof terms

- **Registry study:** `spg-artifact-layouts`, criterion c3.
- **Experiment:** MIXED-NATIVE-ARCHIVE-01.
- **Baseline:** `913e03e8319d1ef79e4f023215262eeb292a365b`.
- **Decision status:** Research only under [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) and [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md).

The [scalar mixed archive](RT-05-MIXED-ARTIFACT-ARCHIVE.md) compares
whole, by-kind and by-record layouts with a finite proof-role receipt.
This experiment puts addressed recursive values, a separately callable
foreign binary and an actual, independently checked Lean term in one
repository schema. It asks whether those roles retain their own exact
identities and how SQLite storage differs from logical address reuse.

## Preregistered controls

| Criterion | Observable test and falsifier |
| --- | --- |
| A1 · Restore the native and recursive references | Construct the maintained two-member recursive candidate, link a pinned C provider and bind both exact addresses into one operation. Repeat with an equivalent recursive rename, one recursive body edit, one foreign code edit and a proof-only edit. Reconstruct both references and compare the resolved trace and native result against independent finite expectations after every import. |
| A2 · Check genuine proof bytes and applicability | Use a real Lean export of the finite arithmetic observations and independently check it with Nanoda. Require the exact source model, selected recursive and foreign references, proof root and checker identity. A well-addressed valid proof of the old operation offered after either implementation edit must refuse. Keep proof scope at the finite abstract arithmetic model and independently observe the actual decoded and native routes. |
| A3 · Compare a common physical store | Use the existing mixed archive's whole, by-kind and by-record partitions with one SQLite repository schema. Verify each round trip from a new store handle. Measure new logical address bytes, exact encoded archive bytes, both initial and post-edit SQLite page use and allocated file blocks. Separate these from executable and proof artifact sizes. A lost row, wrong deduplication total or byte-count contradiction falsifies the comparison. |

The bodies and their proof claim are local research fixtures. Neither
the scalar archive format nor the candidate recursive encoder changes
a deployed language or repository profile.

## Model and exact admission

The current candidate store addresses a pair of mutually recursive
members and an exact caller. Local recursive selectors are preserved
inside the addressed group, and the caller fixes its required contract
and selected member. The foreign row identifies a real C shared library
and one C ABI symbol. A combined operation relates to both roles
through exact immutable dependencies. The stored bytes are recovered
from the archive and the loader calls the exact decoded foreign binary.

The independent arithmetic model computes from fuel parity, generator
revision and the foreign increment. Lean proves the sixteen exact
abstract results for the declared test inputs. The export is a real
proof term, and Nanoda checks it under an empty axiom allowlist. Typed
term checking is supplemented by equality with the expected operation
scope, abstract source digest, declaration and exact proof bytes. This
is a finite proof of the separately generated observation statement.
The executable and decoded graph observations are checked independently
against its expected values and the declared event strings.

```mermaid
flowchart LR
    R[Addressed recursive group and exact caller] --> A[Common mixed archive]
    C[Exact C binary and symbol] --> A
    L[Exported Lean theorem] --> A
    A --> S[Whole, by-kind or by-record SQLite blocks]
    S --> G[Reopen graph and resolve exact dependencies]
    G --> N[Run decoded recursive and native routes]
    G --> P[Check proof scope and term independently]
    N --> O[Compare the same sixteen arithmetic and trace cases]
    P --> O
```

The common SQLite schema uses a block table keyed by exact digest with
canonical content bytes and an archive root table keyed by selected
label. Each layout uses the same root and block tables. A fresh
connection reads each root, rehashes its canonical blocks, reconstructs
the graph by its dependency order and validates actual artifacts.

## Observations

All 15 archives, five states in each of three layouts, survive their
physical round trips. The independent model agrees with 240 measured
value and ordered-trace pairs. The equivalent recursive rename reuses
the exact archive. The recursive body edit and foreign binary edit
change the combined operation. Changing only the theorem declaration
preserves the operation and changes the proof bytes. The retained old
proof is independently typechecked again. Its original scope is
refused after either code change, and relabeling it with the new scope
also refuses because the exact expected proof bytes differ.

| Edit | Whole encoded / SQLite growth, bytes | By kind encoded / SQLite growth, bytes | By record encoded / SQLite growth, bytes |
| --- | ---: | ---: | ---: |
| Recursive provider | 679,604 / 679,936 | 659,827 / 659,456 | 658,851 / 659,456 |
| Foreign binary | 679,548 / 679,936 | 679,824 / 684,032 | 677,002 / 679,936 |
| Proof only | 679,570 / 679,936 | 655,529 / 655,360 | 656,134 / 655,360 |
| Equivalent rename | 0 / 0 | 0 / 0 | 0 / 0 |

Encoded growth is the total length of newly addressed canonical archive
blocks, before SQLite page placement and after the binary payload
encoding. SQLite growth includes actual page allocation for the root
and block tables. Initial databases take 700,416 bytes for whole
storage and 708,608 bytes for either split layout. Allocated filesystem
block bytes match the SQLite file sizes at each measured boundary on this
overlay filesystem. The native library is 14,936 bytes in each provider
version. The proof term ranges from 491,142 to 491,183 bytes, before JSON
base64 representation. Its size dominates the corpus. For the foreign
edit, the by-record layout writes the fewest new encoded bytes, while
its SQLite page increase exactly ties the whole layout.

![New encoded address bytes and SQLite page growth for three edits](MIXED-NATIVE-ARCHIVE-01/storage.svg)

The chart expresses all pairs in KiB and preserves the page and
logical-byte distinction. Equivalent rename contributes zero for both
measures and is omitted from the plot. No elapsed time, throughput
or production compression comparison was measured.

## Reproduction and decision boundary

Use CPython 3.12.14 with SQLite 3.53.1, GCC 14.2.0-19 on Linux x86-64,
and the pinned Lean 4.36.0 exporter and Nanoda tools used in the
[exact proof cache experiment](../../formal-verification/RT-33/RT-33-LEAN-SMT-ARTIFACT-CACHE.md).
The [checker](MIXED-NATIVE-ARCHIVE-01/check.py) reads the pinned archived
prototype and the [C source](MIXED-NATIVE-ARCHIVE-01/foreign.c), builds
the exact artifact and rechecks every archive after reopening.
The [ledger](MIXED-NATIVE-ARCHIVE-01/evidence.json) identifies the tools,
proofs, scopes, physical sizes, case counts and refusal outcomes.
Hash seeds 37 and 91 reproduced it byte for byte. The
[chart generator](MIXED-NATIVE-ARCHIVE-01/chart.py) reads that ledger.

```sh
study=research/semantic-representation/RT-05/MIXED-NATIVE-ARCHIVE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$ROOT" "$(command -v cc)" "$LEAN_BIN" \
    > "$out/archive-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/archive-$seed.json" || exit 1
done
python3 -B "$study/chart.py" "$study/evidence.json" > "$out/storage.svg"
cmp "$study/storage.svg" "$out/storage.svg"
```

The tested candidate scope supplies the mixed-role round trips and
measures native storage separately from logical encoded bytes. It leaves
production Protobuf integration, proof-to-compiler refinement, external
resource effects, indexed package leases and general proof authority open.
The diagram follows the two checked paths. Hosted Mermaid rendering and
separate technical review remain outstanding.
