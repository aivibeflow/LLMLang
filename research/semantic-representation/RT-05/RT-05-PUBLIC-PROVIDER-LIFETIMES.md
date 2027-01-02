# RT-05 public provider progress and resource lifetimes

- **Registry study:** `public-provider-binding`, criterion c3.
- **Experiment:** PUBLIC-PROVIDER-LIFETIMES-01.
- **Baseline:** `392073a00dc38b816ed86e3ba59c2dc0d38447de`.
- **Decision status:** Bounded research under the current foreign boundary contract.

The [public interface study](PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md) separates value and effect guarantees from resource discharge and progress. Its [native protocol replay](RT-05-PUBLIC-BACKEND-CORRESPONDENCE-2026-11-25.md) compares result, effect order and abstract work counts. The Stage 1 registry's [public provider binding criterion](../../research-management/registry/stage-1.json) asks whether an actual provider boundary can preserve the result while missing protocol progress or cleanup. This study extends the [ordinary Toolchain foreign archive route](../RT-06/RT-06-NATIVE-INPUT-RECOMPUTATION.md) with a small synchronous pipe protocol.

## Frozen boundary and oracle

A caller transfers exactly two owned file descriptors for one POSIX pipe to the provider. It keeps a separately owned duplicate of the read end for observation. The fixture contract requires the provider to return 42, append the two marker bytes `R`, `C` in order, and release both original descriptors by return. The marker bytes stand for two protocol completion steps. They do not represent durable reservation or commit primitives. The caller optionally queues an initial prefix. A conforming provider preserves it. Protocol progress here means that both required steps are observed by the synchronous return boundary.

The [preregistration](PUBLIC-PROVIDER-LIFETIMES-01/preregister.json) fixes five provider builds, two optimization levels and four initial queue prefixes. The two conforming providers emit the same sequence using one or two writes. The three controls omit the second marker, retain the read descriptor, or retain the write descriptor. The [C provider](PUBLIC-PROVIDER-LIFETIMES-01/provider.c) uses actual POSIX calls. The independent evaluator reads the stream through its duplicate, checks each original descriptor with `fcntl(F_GETFD)`, and reads once more without blocking to distinguish EOF from an active writer. A fixture-only cleanup outside the observed interval closes any descriptors retained by a control.

```mermaid
flowchart LR
    W["Ordinary LLMLang caller and exact declared import"] --> L["Build linked native export from exact archive"]
    A["Five pinned C provider archives"] --> L
    L --> C["Call with two owned pipe descriptors"]
    C --> V["Observe return value"]
    C --> P["Drain ordered markers through separately owned observer"]
    C --> F["Observe both original descriptors and EOF"]
    V --> O["Check three independent contract dimensions"]
    P --> O
    F --> O
```

The arrows distinguish normal Toolchain authoring and linking from the independent runtime observations. The same selected caller and declared import remain unchanged during the comparison. The runner rechecks the exact installed archive bytes before each build, records the resulting artifact digest and reads a retained profile marker from that linked object. The observer delays opening any new descriptor until after checking closure, so immediate reuse does not hide a defect. No sleeps, experimental timeouts or scheduler assumptions define success. A process timeout exists only as a guard against a broken replay.

## Observations

The normal MCP create/apply/verify/commit route binds the caller to the declared import. Both levels of the `c_shared` builder run the exported LLMLang C ABI function. All 40 calls return 42.

| Provider | Value matches / 8 | Progress matches / 8 | Cleanup matches / 8 | Distinguishing observation |
| --- | ---: | ---: | ---: | --- |
| Two writes | 8 | 8 | 8 | Full sequence, both original ends closed, observer reaches EOF |
| One write | 8 | 8 | 8 | Same public observations using a different C body |
| Missing second marker | 8 | 0 | 8 | Marker `R` remains, both ends closed, observer reaches EOF |
| Retained read end | 8 | 8 | 0 | Observer reaches EOF and the original read end remains open |
| Retained write end | 8 | 8 | 0 | Full progress is observable, the original write end remains open and the observer does not reach EOF |

Each denominator covers four prefixes at each of O0 and O3. The two levels agree on every categorical observation. The result-only projection would admit all 24 nonconforming provider executions. An EOF-only cleanup check would miss the eight retained-read-end defects. Progress markers alone would miss all 16 retained-descriptor defects. Observing both original descriptors is what distinguishes the two separate ownership obligations in the public fixture.

The package declares an empty foreign behavior contract. Its ordinary verification report is `ASSUMPTIONS_RECORDED` and identifies the exact C import as assumed. The public value, progress and cleanup expectations in this study come from outside that conditional report. The results therefore supply bounded executable controls for the [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) provider distinction. They introduce no stronger public semantics or automatic proof of native lifecycle behavior. They do not cover duplicated hidden resources, descriptor reuse by third parties, cancellation races, unbounded progress or general scheduler liveness.

## Reproduction

Use Linux x86-64, CPython 3.12.14, GCC 14.2.0-19, GNU binutils 2.44 and the pinned server/verifier environment from the [native-input study](../RT-06/RT-06-NATIVE-INPUT-RECOMPUTATION.md#reproduce). The [runner](PUBLIC-PROVIDER-LIFETIMES-01/check.py) checks its tracked dependencies against `392073a00dc38b816ed86e3ba59c2dc0d38447de`. The [receipt](PUBLIC-PROVIDER-LIFETIMES-01/evidence.json) preserves all 40 observations, resolved identities, linked archive and executable digests, build levels and tool versions. Hash seeds 37 and 91 produced identical receipts. To limit scratch usage the runner observes one output at a time in a short-lived child process and removes that study-owned output. The categorical results collect no timing measurements. The diagram was compared with the runner, with hosted rendering outside local validation.

```sh
study=research/semantic-representation/RT-05/PUBLIC-PROVIDER-LIFETIMES-01
out=$(mktemp -d)
for seed in 37 91; do
  LC_ALL=C PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER" \
    > "$out/public-provider-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/public-provider-$seed.json" || exit 1
done
```

## Quality review

The preregistered five provider changes and four queue prefixes are
bound to exact archive identities. A second reply mechanism via EOF
independently detects an outstanding writer, and direct descriptor
checks observe both released resources. The report preserves the
explicit foreign assumption and leaves general scheduler progress,
arbitrary external resource transitions and formal proof of the C
provider outside the measured scope. Separate technical review and
hosted diagram rendering remain open.
