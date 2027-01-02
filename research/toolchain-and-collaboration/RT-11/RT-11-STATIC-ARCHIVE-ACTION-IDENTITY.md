# RT-11 — Exact static archive inputs in ordinary C shared-library actions

**Registry study ID:** `build-action-authority`, criterion c2
**Research item:** RT-11 / PLAN §3.3 / `ARCHIVE-ACTION-IDENTITY-01`
**Status:** Completed for the selected Linux fixture. The wider criterion remains open.
**Outcome:** Exact ordinary build comparison and a checked action-input discriminator.
**Decision status:** Exploratory under [ADR-019](../../../draft/adr/019-bidirectional-native-library-abi.md) and [ADR-073](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/073-unified-imports-and-foreign-calling-conventions.md).
**Baseline:** `6b5302ce55425fd1a172938040e2d907486f6428`
**Evidence type:** Executable Toolchain observations, C ABI calls and independently recomputed action fingerprints.

## Problem and hypotheses

A reusable compiler action has to distinguish inputs that can change the complete delivered artifact. The [prior authorized transport experiment](RT-11-AUTHORIZED-ACTION-TRANSPORT.md) maps a consumed semantic dependency to candidate native and REAPI encodings. Its tool and registry controls compare candidate inputs. This study takes a different boundary. It asks whether a native static library can change the result of an ordinary request whose semantic snapshot, logical native declaration, generated source and compiler arguments remain stable.

The [registered test](ARCHIVE-ACTION-IDENTITY-01/protocol.json) fixes two intentionally provisioned native archives named `libarchive_choice.a`. Both implement the same Linux x86-64 C signature and symbol `classify`. A returns 17 for negative inputs and 11 otherwise. B returns 17 for negative inputs and 29 otherwise. The consumer calls the same published foreign provider in each run. An unrelated archive is also provisioned as a separate input selection control. Provisioning occurs through the [maintained local fixture setup](../../../draft/build/server/tests/mcp_e2e.py) before each request. No package declaration, verification gate or real deployment authority changes.

## Prior art and alternatives

The [ordinary consumed-contract build comparison](RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md) observes changed generated source and identical delivered bytes after a verified semantic dependency edit. Here the selected archive payload is the changed compilation input. The [native runtime closure](RT-11-NATIVE-RUNTIME-CLOSURE-2026-11-25.md) separately qualifies dynamic loader resolution. The current fixture uses one statically linked provider and measures ordinary Rust compiler inputs. The [C import interoperability suite](../../../draft/build/server/tests/c_import_target.py) establishes supported authoring and linking entry points, including an explicit missing archive refusal.

The experiment compares two detachable action fingerprints. The first includes the exact request, own server and compiler identities, compiler arguments, generated Rust and returned logical C import. The second binds those same fields together with the exact provisioned archive and the transformed static archive supplied to the compiler. Both keep declared semantic identity and linked bytes available for comparison. The projected fingerprint serves as a control with the two archive byte identities omitted. The fingerprints are single-experiment representations. The Toolchain makes its ordinary build decision without consulting either.

## Method and assumptions

The maintained Toolchain authors and publishes two packages. One provides the C declaration. One pins that provider and exports an LLMLang observer to C under a plain applicability contract. The preview records `ASSUMPTIONS_RECORDED` with a foreign primitive marked `ASSUMED`. The source verifier supplies no behavioral claim for the C implementations. The builds report `unchecked` separately. Every runtime observation uses a fresh process and the exact C calling convention. It calls the emitted function at −53, 0 and 61. An independent sign partition gives the expected return pattern.

```mermaid
flowchart LR
    P["Same exact published consumer and logical C declaration"] --> S["Normal target-specific archive selection"]
    A["Provisioned A or B archive"] --> S
    U["Unselected archive"] -. "unreferenced by the package" .-> S
    S --> T["Observe transformed archive at rustc entry"]
    T --> B["Ordinary hosted C shared-library compile"]
    B --> E["Hash whole ELF and C header"]
    E --> V["Call through C ABI in a fresh checker process"]
    T --> K["Compare projected and archive-bound action identities"]
```

The compiler wrapper logs the exact staged native archive before forwarding the compiler's arguments unchanged. Only private source, output and library directory path operands are replaced in the recorded argument projection. Their dependent files are identified separately by byte count and SHA-256. A clean catalog imports the exact same package snapshots and independently completes the B build. One successful ELF exists at a time. The runner measures archive identity, output bytes and the count of compiler processes, with no timing benchmark.

## Criteria and observed results

| c2 scoped check | Predicted result or falsifier | Observed result and independent check | Remaining work |
| --- | --- | --- | --- |
| Change the selected native archive while the documented compiler inputs outside it hold | If the two projections differ before archive identities enter the encoding, or both resulting ELF files and all C outputs match, this discriminator does not hold. | Both provisioned archives have 1,328 bytes and distinct hashes. The 1,668-byte transformed archives also differ. The logical declaration, 159-byte header, normalized argument vector and generated source are identical. The two projected action fingerprints match. Adding the archive identities separates them. The two 3,550,416-byte ELFs differ and the two nonnegative calls change as predicted. | Establish canonical production action inputs, including the applicable transformation and SDK identities, across production targets. |
| Check clean comparison, exact repeats, and irrelevant file provisioning | Gaps in observability, any matched A or B difference, or an unselected archive in the actual compiler closure falsify the scoped result. | The four A rows match in all recorded action and output fields. The clean B and warmed B rows also match. The standalone [receipt audit](ARCHIVE-ACTION-IDENTITY-01/audit.py) recomputes both fingerprints and the two complete output equivalence classes without invoking the fixture driver. | Observe actual eligibility and cache results after a policy authorizes reusing an exact action. |
| Record the selected archive's absence as a distinct normal build disposition | A compiler invocation, emitted artifact or irrelevant-file fallback falsifies the prerequisite check. | `BuildFailed` reports the missing named archive before rustc. No output exists. The unrelated library remains installed. | No completeness claim across other archive types, runtime lookup or concurrent provisioning. |

The [full receipt](ARCHIVE-ACTION-IDENTITY-01/evidence.json) reports six compiler invocations for six successful requests, eighteen native C returns and one refused request. A returns `[17, 11, 11]`, and B returns `[17, 29, 29]`. The equality controls compare raw ELF and header digests without normalizing outputs. The table and flow diagram convey the exact counts and categorical comparisons without a timing chart.

## Limitations and decision boundary

This is a bounded comparison of two intentionally authorized provider inputs. Both builds satisfy the same ABI declaration. The actual cold or warm action always invokes the compiler. The equal projected action identity establishes a condition that an archive-omitting candidate key would fail to distinguish. The experiment does not observe a production cache hit, result admission, or a skipped compiler invocation. Likewise the unselected library's stability in one case establishes no general dependency discovery guarantee.

Bind actual selected archive bytes and any separately applicable transformation identity when comparing candidates for this action. Keep verification results about the language source and assumed external behavior separate from compiler input identity. A build artifact with verified delivery may still depend on separately established foreign behavioral conformance. A next criterion-level test requires a normal Toolchain or supported result-cache integration with exact action admission and an independently reproduced clean comparison, including authority changes.

## Reproduction and traceability

**Fixture:** The providers and consumer in the runner use the two public sign partitions and pinned canonical body.

**Tool versions:** CPython 3.12.14, Rust 1.85.1, GCC 14.2.0, GNU ar 2.44 and the pinned verifier environment.

**Expected output:** The replay exits zero after seven build requests, followed by the receipt audit.

The archived source tree IDs match the cached Toolchain build for the checked server, library and Cargo lock paths. CPython 3.12.14 orchestrates the replay on Linux x86-64 with Rust 1.85.1, GCC 14.2.0, GNU ar 2.44 and the pinned verifier setup from the [consumed-contract C library study](RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md). The [runner](ARCHIVE-ACTION-IDENTITY-01/check.py) verifies the source pin and runtime input digests, invokes the normal workspace and build calls, and compares complete deliverables. The [compiler observer](ARCHIVE-ACTION-IDENTITY-01/compile_trace.py) saves staged archive bytes by identity before invoking the real compiler.

```sh
study=research/toolchain-and-collaboration/RT-11/ARCHIVE-ACTION-IDENTITY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" > "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$study/evidence.json" --repeat "$out/$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$study/evidence.json" --repeat "$study/repeat.json"
```

The [seed 37 receipt](ARCHIVE-ACTION-IDENTITY-01/evidence.json) and [seed 91 receipt](ARCHIVE-ACTION-IDENTITY-01/repeat.json) retain different concrete provider snapshot IDs from separate publications. Within each run, the clean import preserves that run’s original provider ID. The consumer snapshot, compiler inputs, generated digests and all returned observations match across runs. The audit independently recalculates the output comparisons and action digests, then compares both receipts except the run-specific provider snapshot ID. Hosted Mermaid rendering remains untested. The scoped result supplements the [build action authority registry](../../research-management/registry/stage-3.json) and [PLAN §3.3](../../../PLAN.md#33-semantic-build-and-cache-graph), with no accepted decision or criterion status change.
