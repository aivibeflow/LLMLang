# Ordinary filter iteration and the callback observation cap

VCG-FILTER-BUDGET-01 tests which obligations the ordinary native verification condition generator emits for a lazy filter. A provider consumes source items and observes a mutable Boolean callback. The reference evaluates the callback once for each visited item. Two matched mutations demand eight or nine nested observations of the same item. The [protocol and exact body records](VCG-FILTER-BUDGET-01/protocol.json) refer to baseline `61966419d6d19a4ebca4a84beba93a5bbebcffd9`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) found the records with the measurements at `880badf2`. The earlier `58511745` is unavailable.

## One loop step and a finite caller

The ordinary generic rule is `filters_in_order(value, predicate)`. When the source yields an item, a conforming iteration invokes the predicate once. It returns the same item if the callback returns true, and continues to the next source item otherwise. The callback can have state, so a second call on the same item can produce a different observation. The generator's exact Boolean wire asserts a disjunction of failing paths. Its `yielded` variable means the source returned an item for this step. Distinct `predicate_0` through `predicate_7` symbols preserve the order of observations. The per-path cap of eight bounds which bodies the analyzer can translate. It does not bound how many source items an actual filter can examine.

A finite caller supplies `1, 2, 3` in that order, then returns `None`. It picks by the low three bits of a U8 mask, folds selected items in base four, and records the callback count in the last decimal digit. Define the loop rank as the number of those source items still unvisited. Each returning callback step consumes precisely one current item. The modeled rank visits `3, 2, 1, 0`; a detached non-consuming miss leaves it at `3` and fails strict decrease. This rank argument assumes the pinned finite source and normally returning callback. The ordinary query handles one filter step and supplies neither a separate rank role nor abstract termination for arbitrary suppliers.

```mermaid
flowchart LR
  A["Stored generic source and exact filter rule"] --> B["Native sequence generator"]
  B --> C["One callback: two Boolean paths"]
  B --> D["Eight callbacks: nine Boolean paths"]
  B --> E["Nine callbacks: unsupported before a filter query"]
  C --> F["Ordinary body and public roles verify"]
  D --> G["SAT witness; ordinary roles unresolved and publication refused"]
  E --> H["Publication refused without a solver verdict"]
  F --> I["Exact U8 caller consumes the verified provider rule"]
  I --> J["Three finite items; eight native outputs"]
```

The [ordinary split loop study](RT-33-VCG-SPLIT-LOOP-RANK.md) compares index progress and a separate modeled measure. The [vector-tail study](RT-33-VCG-VECTOR-TAIL-FRAME.md) binds an exact consuming call to a different generic guarantee. This experiment separates retained callback order, recognizer exhaustion and finite execution for one lazy filter and one exact caller.

## Observations

The [runner](VCG-FILTER-BUDGET-01/check.py) reads the stored scheme, canonical body and exact rule from the ordinary semantic program graph. Its restricted source decoder counts the nested callback occurrences. It reconstructs the order-sensitive counterexample wire, matches the actual observed assertions byte for byte, evaluates the observed Boolean formula separately against a source-step interpreter, and replays it with the same pinned Z3 executable. For each supported formula it enumerates all 512 assignments of the source-item flag and eight potential callback values. Unused values in the reference are still part of this assignment count.

| Body | Exact filter query | Enumerated violations | Ordinary provider and public roles | Required publication |
| --- | --- | ---: | --- | --- |
| One callback | UNSAT, two failing-path disjuncts | 0 of 512 | Both `VERIFIED` | Published |
| Eight nested callbacks | SAT, nine failing-path disjuncts | 128 of 512 | Both `UNKNOWN` with countermodel | `VerificationFailed` |
| Nine nested callbacks | No filter query emitted | No formula to enumerate | `UNSUPPORTED`, no filter roles | `VerificationFailed` |

The eight-observation case has a concrete step witness with an item present, first callback true and second callback false. The attempted filter drops that item after two observations. The ordinary verifier retains an unresolved result when Z3 finds a countermodel to this abstraction. At nine, the ordinary route declines before sending a filter request, consistent with the maintained [filter extractor](../../../draft/src/server/filter_proof.rs). This distinction matters because translation refusal cannot establish or refute the logical rule.

For the positive finite caller, the stored call edge identifies the exact published filter implementation and required contract. The ordinary caller reports the provider's verified body and its verified `call_refinement` without a new filter solver query. The native Linux x86-64 O0 build links the caller to that provider. Running it at masks 0 through 7 produced `[3, 13, 23, 63, 33, 73, 113, 273]`. These eight outputs match independently modeled filtered lists and the count of three predicate calls. The receipt records the build's ordinary `unchecked` artifact status separately from prior verification and the eight runtime observations. The unsupported and faulty provider variants were only submitted to verification and publication.

## Reproduction and open criteria

The [seed 37 receipt](VCG-FILTER-BUDGET-01/evidence.json) and [seed 91 receipt](VCG-FILTER-BUDGET-01/evidence-91.json) preserve exact normal solver requests, rule and binding identities, verdicts, artifact identities and outputs. Both runs agreed after excluding only the temporary forwarding script digests and the per-run archive SHA-256. The comparator retains the observed source, proof roles, exact query text, native symbol and every output. There were no timing measurements. The tools were Python 3.12.14, Z3 4.13.3, Rust 1.85.1, and the server executable from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, checked against the pinned baseline's unchanged source and lock inputs. The protocol pins their executable hashes.

```sh
study=research/formal-verification/RT-33/VCG-FILTER-BUDGET-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER" "$Z3" "$RUSTC" \
        > "$out/filter-$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$study/evidence.json" "$out/filter-37.json"
python3 -B "$study/compare.py" "$study/evidence-91.json" "$out/filter-91.json"
```

The trust boundary includes the Toolchain resolver and verifier, the actual Z3 solver and forwarding observer, and the Rust compiler for the bounded native outcomes. The independent decoder covers this exact body shape and does not establish general LLMLang translation soundness. Mermaid source was checked against the described branches. Hosted rendering was not exercised.

This supplies partial evidence for [VCG-04 c3 and c4](../../research-management/registry/stage-2.json) under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). A separate ordinary rank obligation must still bind the source provider's return premise and its exact residual measure, and refuse a non-decreasing source mutation. General termination and ordinary recursive obligation generation remain open. The experiment changes no verification gate.
