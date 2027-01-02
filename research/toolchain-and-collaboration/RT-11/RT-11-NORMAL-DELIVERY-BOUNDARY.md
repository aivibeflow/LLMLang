# Ordinary Toolchain admission and retained native delivery

**Study** `build-action-authority/c2` · **Experiment** `NORMAL-DELIVERY-BOUNDARY-01` · **Baseline** `0bbb18f085bb698f70aa097c48a192b5d7f0ee54` · **Status** Partial · **Decision** No native result admission mechanism selected.

[PLAN §3.3](../../../PLAN.md#33-semantic-build-and-cache-graph) asks which declared inputs and authorizations let an action result be shared. The [maintained Bazel client experiment](RT-11-ACTION-BAZEL-CONSUMER.md) tests actual cache use, changed action identity and revocation in a local deployment of a standard cache. This replay checks which of those comparison boundaries are available at the ordinary Toolchain interface. It binds the unchanged [C shared-library fixture](RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md) to exact Git input and the same stock native toolchain. [Scope](NORMAL-DELIVERY-BOUNDARY-01/scope.md)

## Ordinary admission and build behavior

The existing package tool loads a local SPG package and validates its manifest and snapshot identity. The valid original manifest imports at its expected snapshot. Recomputing the manifest digest after reordering two coordinates, or appending an unrecognized coordinate, causes `ValidationFailed` with the unknown registry digest diagnostic. The catalog remains unchanged by both refused imports. This is evidence of the implemented decoding boundary. It leaves evaluating an alternate registry environment and executable remote-worker closure outside the present Toolchain route. The [logical package-index workflow](../../../.github/workflows/package-index.yml) runs the research prototype. It supplies no maintained Toolchain build-result endpoint.

~~~mermaid
flowchart LR
    P["Exact semantic package"] --> M["Manifest and snapshot validation"]
    M --> B["Ordinary authenticated build_package"]
    B --> C["Stage output and call selected local compiler"]
    C --> R["Return and publish freshly compiled files"]
    H["Existing private artifact path"] -. "no action-result admission" .-> R
~~~

The positive controls independently compile optimized and unoptimized versions of the same genuine snapshot. Both expose the same C symbol and return 41. Both generate the same 162-byte C header. Their ELF identities differ, with sizes 3,550,272 and 3,551,256 bytes respectively. The optimized ELF digest repeats across both runs. The unoptimized ELF digest varies at equal size and matching logged source and logical flags. The cause of that byte variation remains unverified. The negative control compares the exact incumbent bytes within each run. Another catalog imports exactly the same semantic snapshot. Its owner-private expected build paths are populated with the genuine unoptimized pair and later with a freshly produced optimized pair. That setup exercises incidental retained files in the output directory. It does not submit files through a nonexistent artifact attachment tool or introduce a trusted-builder identity.

| Request or control | Observed in both runs |
| --- | --- |
| Request on local endpoint without authentication | HTTP 401, no new compiler work and retained files unchanged |
| Authenticated ordinary build with exact genuine artifact/header digests in a remote result field | `InvalidArguments`, no new compiler work and retained files unchanged |
| Normal optimized build with wrong-profile genuine incumbent and selected compiler unavailable | `BuildFailed`, no returned delivery and incumbent pair unchanged |
| Normal optimized build with exact incumbent and selected compiler unavailable | Same refusal, with exact incumbent pair unchanged |
| Normal optimized build after allowing the selected compiler | Real compiler invocation, matching the independent optimized output and native oracle |
| Normal repeat on exact optimized incumbent with compiler available | Real compiler invocation and replacement of both incumbent files |

The deliberately disabled local launcher only returns a controlled failure. It never executes the wrong-profile incumbent. Both genuine control artifacts are tested independently with the existing C symbol oracle. The second run verifies the actual ordinary build input schema. It closes additional fields and has no result-offer field. The source always stages native output and calls the compiler before publishing the successful pair. [Tool schema](../../../draft/src/server/main.rs#L948) · [Ordinary build](../../../draft/src/server/lib.rs#L2604) · [Seed 37](NORMAL-DELIVERY-BOUNDARY-01/replay-37.json) · [seed 91](NORMAL-DELIVERY-BOUNDARY-01/replay-91.json) · [comparison](NORMAL-DELIVERY-BOUNDARY-01/compare.py)

## Remaining requirement

The registered comparison has genuine evidence for ordinary package decoding, runtime bearer authentication and actual compile/delivery behavior, plus previous REAPI action identity, local remote-cache transfers and revocation. The Toolchain endpoint has no maintained operation to authorize an external builder, admit an authenticated result on an exact native action closure or verify its authority independently of the requester. The successful local build's `unchecked` receipt identifies the result's verification disposition. It need not, and does not, assert a trusted remote producer. The missing test would use a supported ordinary action-result admission operation with an independently checked executable dependency closure and delivery authority, then replay exact reuse, revised input, alternate supported registry/tool scope and revoked authority. Keep `c2` open on that boundary.

Run with the pinned local Toolchain, Boogie, Z3 and Rust environment previously used by the ordinary C fixture. The comparison retains no timing claim or external traffic. No cache policy, registry semantics or production interface changes were made.

```sh
study=research/toolchain-and-collaboration/RT-11/NORMAL-DELIVERY-BOUNDARY-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" \
  --boogie "$BOOGIE" --z3 "$Z3" --rustc "$RUSTC_RESEARCH" > "$out/replay.json"
python3 -B "$study/compare.py" --second "$out/replay.json"
```
