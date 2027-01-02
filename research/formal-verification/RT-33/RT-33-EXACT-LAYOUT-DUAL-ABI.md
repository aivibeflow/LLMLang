# RT-33 — Exact packet layout through Rust and C ABI artifacts

- **Status:** Reproduced bounded comparison of production authoring, publication, import and two native artifact routes.
- **Baseline:** Server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.9.1.1`, x86-64 Linux.

## Question

[PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) requires that a source claim stay tied to the relevant backend translation and exact subject. This experiment asks whether selecting a different physical representation for the same logical packet is visible in function identity and in both ordinary native artifact routes. The test also checks whether the same package declaration can distinguish incompatible layout selection from an unsupported artifact and runtime combination.

## Prior art and sources

The [native record-layout experiment](../../compiler-and-translation/RT-13/RT-13-NATIVE-RECORD-LAYOUT-2026-11-25.md) checks independent C producer descriptions and complete host byte buffers. The maintained [exact-layout test](../../../draft/build/server/tests/exact_layout_target.py) checks selected nested layouts through C and refuses transitive layout conflicts. The [T41 loaded arithmetic replay](../../language-design/RT-01/RT-01-T41-LOADED-ARITHMETIC.md) connects exact x86-64 code to checked I64 guards. This follow-up compares the production Rust archive and C shared library generated for each exact published snapshot of a simple fixed-layout record.

## Hypothesis and alternatives

If publication binds the selected type, changing its layout while keeping the authored functions and public contracts the same will change function identities and the packet bytes returned by both native artifacts. The logical field observations should agree. A check limited to interface hashes, field values, object size, or optimization flag would miss the layout change. An implementation could instead require separate interfaces for these layouts, which would surface the difference earlier at the cost of losing a shared logical name. This experiment uses the existing target type selection and tests its actual boundary.

## Model and assumptions

The copyable packet has a host-order U16 tag, a U16 port, and a U32 counter. Its three fields occupy all eight bytes at offsets 0, 2 and 4. In one profile the port is big-endian and the counter is little-endian. The other reverses those byte-order options. Each independent catalog includes both immutable layouts and selects one exact type. The four identical authored operations construct the packet, read the port or counter, and replace the port while returning its previous logical value.

The separate oracle computes all bytes with unsigned integer encodings, leaving the tag and counter bytes intact on a port write. It compares each observed byte and each logical result for twelve specified vectors, including all-zero, all-one, asymmetric and sign-bit boundary encodings. The Rust consumer reads an initialized eight-byte object after checking its size and alignment, using an exact archive export. The C consumer uses the generated header and asserts the same size, alignment and field offsets before inspecting unsigned character bytes. Both consume the exact snapshot reopened through a fresh Toolchain catalog. Neither consumer writes borrowed bytes directly.

```mermaid
flowchart LR
  S["Same declaration, source and interfaces"] --> P["Select a target layout and publish"]
  P --> I["Fresh import checks exact type pins"]
  I --> R["Compile and run native Rust archive consumer"]
  I --> C["Compile and run generated C ABI header consumer"]
  O["Independent byte and logical-value oracle"] --> R
  O --> C
  S --> N["Alternative type pin in the same workspace is refused"]
```

The positive paths compare the full packet before and after each call to replace the port. A negative oracle substitutes the other physical byte order while keeping the same logical results. A separate authoring control tries to add an explicit alternate type pin while the selected type is in use. It must fail without changing the workspace.

## Results

| Check | Observed result |
| --- | --- |
| Source identity | The structure, both available layouts and types, all four public interfaces and the empty contract retain their identities. Selecting the other layout changes all four implementation and function-signature identities and the published snapshot. |
| Import | All eight exact function signatures across the two snapshots refer to their corresponding selected type. The constructor's stored source binds that type in its exact record expression. |
| Native output | Eight artifacts (two layouts, two ABI routes and two optimization levels) completed 96 full vectors and 576 calls. The bytes, return values and untouched fields agree with the independent oracle in every vector. |
| Layout substitution | The other layout's bytes disagree in nine of the twelve vectors per profile. The remaining symmetric test values illustrate why successful logical reads or a narrow all-zero corpus cannot establish target layout. |
| Dispositions | Explicit alternate type authoring returns `ValidationFailed` with both layout identities and leaves the workspace revision intact. Asking the same published subject for a shared library under the independent runtime returns `UnsupportedProfile` before execution. |

The ordinary proof preview records `NO_OBLIGATIONS` for these four empty function contracts and allows structural publication. The subsequent native build responses say `unchecked`. The byte and outcome observations are independent evidence for the sampled executions. Neither of those Toolchain dispositions establishes a behavioral proof.

The four generated C headers and shared libraries are byte-identical across the two seeded runs. Each Rust archive contains one code object and `lib.rmeta`. The four code-object digests match across the runs, while each whole archive and its `lib.rmeta` member differ. The raw digest samples retain that variability separately from the reproducible receipt. The comparison localizes an observed difference to the Rust metadata member among the extracted members, without assigning a cause or treating the archives as byte-interchangeable.

## Limitations and decision boundary

These observations cover the selected profiles on Linux x86-64, one fixed declaration without padding, two native ABI routes, and the enumerated input corpus. They do not qualify other architectures, ABI models, packed or padded layouts, volatile accesses, or general cross-profile storage adapters. Matching archive code objects is not evidence that arbitrary Rust metadata changes are harmless to consumers. The runner compares the actual artifacts and does not adjust their bytes. No timing measurements or independently checked compiler proofs were taken.

## Draft impact and traceability

The comparison advances the [production correspondence gate](../../../PLAN.md#review-and-verification-gates), keeping source identity, backend disposition and executed behavior distinct. The test uses the existing [ABI boundary decision](../../../draft/adr/019-bidirectional-native-library-abi.md) and observes the separation in [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) between checked source claims and linked target evidence. It makes no change to the required profile or proof gate.

The [subsequent Rust metadata study](RT-33-EXACT-RUST-METADATA-PATH.md) replays one exact O3 output and independently varies the input path, working directory and output path.

## Reproduction

Use the locked Toolchain, CPython 3.12.14, Rust 1.85.1, GCC 14.2.0-19 and GNU binutils 2.44 on x86-64 Linux. Run with the normal server replay environment for these tools. The [runner](EXACT-LAYOUT-DUAL-ABI-01/run.py) pins the exact server binary and relevant implementation sources and emits the reproducible [receipt](EXACT-LAYOUT-DUAL-ABI-01/evidence.json). The [raw Rust archive samples](EXACT-LAYOUT-DUAL-ABI-01/observed-rust-archives.json) preserve the whole-file and metadata-member identities actually obtained at seeds 37 and 91. A fresh copy of those samples can differ. The diagram was checked against the runner. Hosted rendering was not tested.

```sh
study=research/formal-verification/RT-33/EXACT-LAYOUT-DUAL-ABI-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" "$LLMLANG_SERVER" "$RUSTC" "$(command -v gcc)" \
    "$(command -v ar)" --raw-archives "$out/archives-$seed.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
