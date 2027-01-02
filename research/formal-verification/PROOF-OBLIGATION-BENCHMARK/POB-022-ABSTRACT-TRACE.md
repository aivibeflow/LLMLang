# POB-022 — Ordinary verification of paired abstract observations

- **Registry study ID** `contract-corpus-routing/c3`
- **Research item** `POB-022-ABSTRACT-TRACE-01`
- **Status** Completed for this finite paired projection. The broader criterion remains open.
- **Decision status** Exploratory
- **Baseline** `f26265f06552d5b84cd64d3db69ffda442ce066d`
- **Evidence** Ordinary Toolchain, exact Boogie procedures, independent finite audit and scalar native observations
- **Updated** 2026-12-20

## Problem and exact observation

[POB-022](cases/POB-022.json) compares two executions with the same public bit `p` and two independent inert labels `x` and `y`. The benchmark calls the labels secret bits. The only observation in this fixture is the explicit pair of integers `(value, steps)`. O1 requires both returned observations to equal `(p, 2)`. The complete domain contains eight ordered input triples. It includes equal labels, which matters because equality of the two observations by itself misses the case where both return the same incorrect step count.

The provider encodes an observation as `4 * p + steps`. The caller invokes the same exact implementation and required contract twice, passing `(p,x)` at the first site and `(p,y)` at the second. It encodes the two returned observations as `16 * left + right`. Within the scoped ranges, the full O1 target is exactly `68 * p + 34`. The reduced claim retains the public value in both positions and accepts step counts two and three. Steps are modeled return values. This experiment has no measurement of elapsed time, machine instructions, memory access or any actual data or target.

```mermaid
flowchart LR
  input["One public bit and two inert labels"] --> left["First exact call with p, x"]
  input --> right["Second exact call with p, y"]
  left --> pack["Compose two returned observation tags"]
  right --> pack
  pack --> exact["Full O1 requires (p, 2) twice"]
  pack --> reduced["Reduced claim checks the public values"]
  left --> pin["The two calls share a required-contract pin"]
  right --> pin
```

The source and emitted procedure preserve both uses of the provider. The package groups their common caller, callee and required-contract identity into one stored call edge and compatibility run.

## Method and independent checks

The [protocol](POB-022-ABSTRACT-TRACE-01/protocol.json) was recorded before executing the [canonical bodies](POB-022-ABSTRACT-TRACE-01/bodies.json). The [runner](POB-022-ABSTRACT-TRACE-01/check.py) uses the ordinary authoring, verification and commit entry points. It reads back selected implementation and contract identities, both call spans, the stored call edge and saved run statuses. It compares an independent reconstruction of each observation with the [archived finite oracle](extended_oracles.py), which supplies the three corpus candidates. The developer-facing reference returns two steps directly. The alternative selects two different sums with the same result. The extra-step control uses the unchanged benchmark equation `2 + s` as its truthful provider guarantee.

The [separate audit](POB-022-ABSTRACT-TRACE-01/audit.py) identifies the actual submitted call declaration, checks both negation-free preconditions and the exact lowered argument positions, and evaluates the provider procedure. It reconstructs the provider's allowable finite outputs under each exact required contract. For each admissible call outcome pair, it substitutes those outputs at the two actual calls and evaluates the submitted caller's remaining statements and goal. It also checks the entire packed result range zero through 127 under each admitted input and two explicit error values. This finite interpretation is independent of the ordinary Boogie verdict. It uses a restricted parser from the earlier arithmetic studies. Neither control changes ordinary verification policy.

The pinned server was built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The selected server and library sources and lockfile agree with the baseline. The [first](POB-022-ABSTRACT-TRACE-01/evidence-37.json.gz) and [second](POB-022-ABSTRACT-TRACE-01/evidence-91.json.gz) ledgers pin the exact binary and source hashes. Tools were CPython 3.12.14, Boogie 3.5.5, Z3 4.13.3 and rustc 1.85.1 on Linux x86-64. Both seeds use the ordinary language profile `2.5.8.1.1`.

## Results

| Ordinary profile | Gate and evidence | Independent scope |
| --- | --- | --- |
| Reference, full claim | Verified and published. | All eight pairs satisfy exact O1. |
| Alternative, full claim | Verified and published. | All eight pairs satisfy exact O1 despite the split sums. |
| Extra step, full claim | Rejected and refused. Source replay confirms `(p,x,y)=(0,0,1)` returns packed 35 when O1 requires 34. | Six of eight pairs violate exact O1. Four of eight pairs have unequal observations. The other two failing pairs both select the extra step. |
| Same extra-step body and call pins, reduced claim | Verified and published on the reduced public-value guarantee. | All eight have the correct public value on both sides. Six still violate exact O1. |
| Reference with broader required provider guarantee | Unknown and refused. The unconfirmed abstract witness replays to the reference's actual packed value 34. | The broader declaration allows four call outcome pairs per input. Of 32 such pairs, 24 violate exact O1. All eight concrete reference observations still satisfy O1. |

The ordinary report records one shared call compatibility run per profile. It is verified for the three published profiles and reports `UNKNOWN` for the two refused profiles. The reports preserve body rejection and unconfirmed abstract replay separately. The ordinary call run uses a verified body as precondition evidence when no separate check is present. An unknown call run therefore cannot serve as evidence of an independently failed precondition. The [exact Boogie archive](POB-022-ABSTRACT-TRACE-01/wires.json.gz) contains both call instructions and guard assertions in every profile.

Each full replay makes 48 native calls across O0 and O3, eight pairs per accepted subject per mode. The accepted subjects are reference, alternative and the reduced-claim extra-step body. All observed packed values match the independent oracle. All six build observations are `unchecked` at the artifact boundary. Exact wires and non-ELF observations agree between seeds. The O3 image hashes agree. The O0 images are the same size with different whole-image hashes, whose cause remains unmeasured. The [audit totals](POB-022-ABSTRACT-TRACE-01/summary.json) expose per-profile denominators and both notions of a pair failure. Discrete outcomes are shown in the table.

## Related evidence and remaining scope

The [two-call study](../RT-33/RT-33-VCG-TWO-CALL-SITES.md) exercises dependent value flow with distinct required contracts. This experiment exercises two call occurrences sharing one exact pin and independent inert labels. The [transition generator](TRANSITION-GENERATOR.md) covers a different abstract trace family. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) separate ordinary solver-backed, finite semantic and independently checked proof evidence.

This is a fixed synthetic observation function and a finite ordinary composition under its exact contracts. The shared trust base includes the selected package interpreter, verifier lowering, actual external Boogie and Z3 execution, restricted interpretation of the captured grammar, and the Rust scalar ABI for the native observations. Extending the claim to operational traces requires a selected operational observation definition and separate correspondence from implementation events. The [corpus routing criterion](../../research-management/registry/stage-1.json) remains open. No cryptographic, wall-clock or product security claim is established.

## Reproduction and review

Use the pinned baseline checkout and the prepared server, libraries, Boogie, Z3 and rustc on `PATH`. The runner can be located in a different worktree. Both raw ledgers preserve exact identities even where O0 image hashes differ. The audit expects equal semantic ledgers and checks both selected source-to-query data and reproducibility.

```sh
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" \
    "$BOOGIE" "$Z3" "$out/wire-$seed" > "$out/$seed.json" || exit 1
done
diff -qr "$out/wire-37" "$out/wire-91"
python3 -B "$study/audit.py" "$PWD" "$out/37.json" "$out/91.json" "$study/wires.json.gz" | cmp - "$study/summary.json"
```

The fixture's initial validation caught a malformed JSON template serialization and an overstrict assumption that a rejected overall report would still mark its compatibility run verified. These fixture checks were corrected before the two retained replays. The report and diagram were self-reviewed against Q1–Q5. Hosted Mermaid rendering and separate researcher review remain pending.
