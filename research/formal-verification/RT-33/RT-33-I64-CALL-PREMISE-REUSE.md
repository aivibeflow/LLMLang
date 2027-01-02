# RT-33 — Rechecking an I64 caller when its required contract changes

The [pinned call comparison](RT-33-I64-CALL-ERROR.md) finds an abstract caller failure when the required callee contract admits overflow that the actual callee never produces at that input. The [workspace binding comparison](RT-33-I64-BINDING-REUSE.md) establishes which results can be reused across associated body and provider-contract changes. Here the called implementation and its provided contract stay fixed while its required contract changes in the caller's pin. The experiment measures whether the Toolchain can reuse the earlier caller proof after a change to this consumed assumption. This is one scoped production applicability control for [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates).

## Method

The callee increments an I64 argument, admitting `ArithmeticOverflow` at $M=2^{63}-1$. The caller forwards the result or error under a contract that allows overflow at $M$. The original required declaration promises the same behavior to the caller. The weaker declaration additionally permits overflow at $M-1$. It enters first as a stored contract with no consumers, then as a replacement for the exact required pin in the public caller. The public interface, caller's provided contract, called implementation, and its provided contract retain their original identities. The call expression changes only at the required contract hash. Restoring the old call expression rebuilds the exact original caller identity.

```mermaid
flowchart LR
    B["Revision 2: verify exact required contract"] --> D["Revision 3: add a weaker unused declaration"]
    D --> U["Revision 4: pin the weaker contract in the caller"]
    U --> W["Recheck caller and obtain unconfirmed witness"]
    W --> R["Revision 5: restore original required pin"]
    R --> A["Reuse original checked procedures and publish"]
```

The two named report checks, caller and required callee, are resolved by the implementation and contract hashes. Timing-journal event counts independently record whether the Toolchain regenerates obligations or runs Boogie during a preview. The diagram follows workspace mutations and their observed outcomes. It leaves repeated previews implicit. For each of the selected checks, both the public and provided input-domain probes have witnesses near the I64 maximum. The receipt records their reuse alongside body and refinement. This allows comparison with an implementation-only cache, which could reuse the caller verdict after its consumed declaration changes, and a workspace-revision cache, which would miss when a new declaration remains unused.

## Results

| Preview | Generated function chunks | Solver runs | Selected caller reuse | Workspace status |
| --- | ---: | ---: | --- | --- |
| Initial caller | 3 | 1 | None | `VERIFIED` |
| Initial caller repeated | 0 | 0 | Body, refinement and both domain probes | `VERIFIED` |
| Weaker declaration present without a consumer | 0 | 0 | Body, refinement and both domain probes | `VERIFIED` |
| Weaker declaration pinned by the caller | 2 | 1 | None | `UNKNOWN` |
| Weaker pin repeated | 0 | 1 | Refinement and both domain probes | `UNKNOWN` |
| Original required pin restored | 0 | 0 | Body, refinement and both domain probes | `VERIFIED` |

Changing the consumed premise regenerates the caller and required callee obligation chunks. It changes the Boogie source digest and prompts new proof search. The callee still verifies under the weaker declaration. The caller report has a postcondition witness at $M-1$, where concrete replay returns $M$ successfully. The detailed witness remains unconfirmed, the workspace remains `UNKNOWN`, and publication fails with `VerificationFailed`. A publication attempt carrying the revision from before the consumed change returns `StaleRevision`.

Repeated previews of the weaker pin reuse all four successful callee checks and three caller results. The unconfirmed caller body still requires Boogie. The unused declaration and the restored caller both produce the exact original Boogie source digest and reuse every selected result. The restored workspace publishes with the original caller binding. The six previews account for five generated chunks and three solver runs. These are observed action counts on one hosted scalar build. There is no latency estimate.

This demonstrates applicability through one direct pinned call and one weaker outcome premise. It does not establish completeness for deeper transitive dependencies, imported or dynamically selected providers, different backends, or all possible renderer edits. The [direct call study](RT-33-I64-CALL-ERROR.md) gives the independent symbolic and concrete comparisons for this change. Here the journal and publication gates additionally show that the old verdict cannot authorize the changed caller. No draft policy change is proposed.

## Reproduction

Use LLMLang Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14, Boogie 3.5.5 with .NET 8.0.419 and Z3 4.13.3-1 on Linux x86-64. The [runner](I64-CALL-PREMISE-REUSE-01/run.py) checks stable report and journal fields. The [receipt](I64-CALL-PREMISE-REUSE-01/evidence.json) binds the exact subjects, tool images, source digests and publication outcomes. Hash seeds 37 and 91 reproduce the same receipt. The diagram was checked against the workspace mutation order. Hosted rendering was not exercised.

```sh
fixture=research/formal-verification/RT-33/I64-CALL-PREMISE-REUSE-01
out=$(mktemp)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" > "$out"
cmp "$fixture/evidence.json" "$out"
```
