# Unified profile audit addendum · 20 December 2026

This independent source review covers changes after `3e8dd1d2` through
published head [`a6bd5162e037565a45f0c052db90a9f1bb0c4c7e`](https://github.com/aivibeflow/LLMLang/commit/a6bd5162e037565a45f0c052db90a9f1bb0c4c7e).
It extends the [semantic audit](2026-12-15-adr-073-075-semantic-audit.md),
[integrity audit](2026-12-15-adr-073-075-security-audit.md) and
[previous trace](2026-12-15-unified-trace-follow-up.md). The source review
traces the published code and named test assertions. The Rust, cold-package
and performance results below are retained observations from the cited
checkpoints.

## Changed requirements and evidence

| Requirement | Implementation and test boundary |
| --- | --- |
| ADR-073 exact selected dependency context and ADR-075 U-IMP-6/7 | A changed `syscalls` version behind the existing `stdlib` import preserves the compiler and `stdlib` VersionHashes. On the scoped dispatcher fixture with a `syscalls` import, cold File and SQLite reject both old O0/O3 build receipts. A fresh O0 build records the new dependency context with unchanged contract links and generated Rust. `build_package` compares the recorded receipt against the final selected inputs. [Build check](../draft/src/server/lib.rs#L4249) · [Cold controls](../draft/build/server/tests/bootstrap_scoped_bounded_dispatch_e2e.py#L59) |
| ADR-074 U-FN-1/2/3/9 and ADR-073 caller-owned references | The counted renderer reader checks canonical `USize` text and the two ordered retained vector requirements, then reconstructs the complete typed body. `SemanticFunction::from_row` checks the named projection and identities. `guarded_renderer_defines_output_without_validator_precondition` round-trips the logical named row, rejects a changed retained contract and checks seven `to_vec` and 96 `extend_from_slice` occurrences. The guarded candidate BodyHash is `18400befa664def4887f32158bb9fa020392c85ce1a53b5d4faf75ee945cc291`. [Named reader](../draft/src/library/named_function_text/byte_renderer.rs) · [Record identity](../draft/src/library/semantic_identity.rs#L158) · [Renderer test](../draft/src/server/startup_frame/renderer_guarded_comparison.rs#L235) |
| ADR-074 comparison storage boundary and ADR-075 graph membership | The shared semantic record check explicitly refuses named counted renderers, raw copy and calculator comparisons. The exact renderer test also refuses its bare AST. Local and linked graphs call that same check before inserting rows. Raw copy and calculator exercise all three refusal paths via `require_archive_refusal`. The whole validator comparison separately refuses the established authoring gate and has no accepted ordinary named-compound writer. [Storage](../draft/src/library/spg.rs#L638) · [Graph ingress](../draft/src/library/graph.rs#L708) · [Copy control](../draft/src/server/raw_copy_archive_comparison.rs#L500) · [Calculator control](../draft/src/server/calculator_archive_comparison.rs#L334) · [Validator gate](../draft/src/server/frame_validator/ordinary_body_comparison.rs#L365) |
| ADR-082 VER-ARCH-005/006/007/011 and exact caller semantics | The window diagnostic attaches the matched source to the replayed receive query. It checks the ordered guard before unsigned subtraction and compares every two-byte encoded length with independent slice lookups at boundary positions. The unit test compares the query hash after changing each premise. File and SQLite compare both query digests and reject a changed window or an annotated initializer. The launcher test checks five fixed limits and the read-prefix invariant under a positive-count/remaining-length premise. These results concern sourced arithmetic and bounds. Selected active launcher ownership, termination and executable correspondence remain open. [Window check](../draft/src/server/startup_frame/window_proof.rs) · [Cold refusal](../draft/build/server/tests/bootstrap_current_frame_preflight_e2e.py#L184) · [Launcher prefix](../draft/src/server/startup_frame/launcher_receive.rs) |
| ADR-073 target/provider correspondence for the RT-09 metadata candidate | The shared address helper checks a resolved exclusive whole-array binding, target extent and alignment, and the emitted base address. The archived `stat`/`fstat` test supplies ambient-loan origins to the existing metadata model. Controls reject misalignment, shared/interior loans and stale requirements. The active caller still needs complete loan derivation, exact provider write-frame and non-retention evidence, and ordinary storage and lowering. [Shared projection](../draft/src/library/canonical_ast/fixed_abi_loan/address.rs) · [Archived caller](../draft/src/library/canonical_ast/fixed_abi_loan/caller.rs) · [RT-09 scope](../research/compiler-and-translation/RT-09/RT-09-FIXED-ABI-LOANS.md#typed-local-origin-and-address-candidate) |

The complete validator comparison preserves the ordered capacity, capacity,
layout, stride and signed reader sites under the exact contract
`64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509`.
The four distinct implementation pins are `1e7222ad99ceb96ed99a992df63c941a42c8d6f14cd0718c5ee3d677ba17ada7`,
`e73407dc02d4c2c0644b34e186a58d2eac39d07c5179fe86afee709efbc6546c`,
`37de9364406ac9ae8346eb35557242d30784be671f5a2d6ece265a380c28f0a3` and
`7e78603ed7132d8b439a73660e497eab5f9fbee3197ef57f8c4bdbfd9ff812cd`,
respectively. The canonical validator binds the ordinal guard, stride
sentinel and the exact reader before narrowing the returned `I32` to `U8`.
The guarded ordinary BodyHash `8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65`
is distinct from the original comparison body. Query
`57ec29668bda783170c0d466bcee1a3b668b63885297b40b8be9b5c4bd314611`
records 18 independent outcomes at O0/O3, including agreement from the
typed-emitted variant. A re-keyed ordinal ceiling and a swapped emitted
call both fail the focused controls. This comparison leaves complete
verification of the new body and production lowering open.
[Provider resolution](../draft/src/server/frame_validator.rs#L87) ·
[Canonical guard](../draft/src/library/canonical_ast/signed_opcode.rs) ·
[Recorded validator results](../plan-adr.md#cold-compiler-frame-requirements-128)

```mermaid
flowchart LR
    N[Canonical renderer text and vector requirements] --> T[Reconstructed typed comparison body]
    T --> H[Re-derived function identity]
    H --> R[Shared record refusal before graph insertion]
    V[Exact receive prefix and provider query] --> W[Conditional window arithmetic]
    W --> D[Diagnostics on the refused frame proposal]
```

The first path checks recovery of function identity and refusal at admission.
The second attaches diagnostic evidence to an already refused proposal.
The U135 observer/rechecker is a separate recorder of sampled RSS. It
recomputes stage assignments and package audits from retained readings.
The published helper follow-up found no verifier process in 8,398 sweeps
despite positive controlled discovery. That leaves workload helper coverage
unresolved. Sampling does not establish semantic correctness, exact peaks,
or absence of full graph scans. [Research measurements](../research/semantic-representation/spg-and-identity/ADR-073-075-LARGE-SPG-SCALE-2026-12-15.md#follow-up-verifier-process-discovery)

## Remaining evidence

- The new renderer test round-trips a logical row. Its named and bare-AST negatives call standalone record validation. A direct renderer-specific local and linked graph probe, and a crafted named Protobuf decoder/refusal probe, would cover the two missing entry-point exercises. The shared gate is visible in source and exercised by the new archive rows. [Renderer test](../draft/src/server/startup_frame/renderer_guarded_comparison.rs#L369) · [Wire decode](../draft/src/library/record.rs#L254)
- The compact receipt negative asserts `MissingDependency`. Checking the precise receipt mismatch diagnostic would separate it from earlier dependency errors. The positive rebuild limits this ambiguity by establishing that the changed catalog is usable. The frame preflight remains a refusal and does not compose the whole validator, renderer and launcher with an active provider closure. [Replay controls](../draft/build/server/tests/bootstrap_scoped_bounded_dispatch_e2e.py#L80) · [Frame preflight](../draft/src/server/startup_frame.rs#L328)
- The retained cold self-projection still records restored `stdlib` `eee98608…` against the archived guard `8055227a…`. Clean unified Stage 2 still requires an active publication and a bootstrap receipt. Authorization, concurrency and process isolation remain outside this update. U141, U142 and final U147 readiness are open. [Cold bootstrap boundary](../plan-adr.md#current-compiler-cold-self-projection-boundary-128-149) · [Earlier integrity limitations](2026-12-15-pr-1069-follow-up.md)

## Follow-up controls

The [renderer wire test](../draft/src/library/canonical_ast/byte_renderer_source.rs)
reconstructs the same logical row through the canonical Protobuf codec,
checks byte-identical re-encoding, and verifies the comparison refusal
at standalone storage and at both local and linked graph ingress.
The [compact replay](../draft/build/server/tests/bootstrap_scoped_bounded_dispatch_e2e.py)
now checks the exact mismatch message. Reopening the retained File and
SQLite catalogs confirmed that message at O0 and O3 after the transitive
repin. These controls address the focused ingress and diagnostic gaps above.
