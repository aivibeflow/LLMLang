# RT-13 cooperative cancellation and fallible cleanup on native and hosted Wasm

- **Registry study** `backend-effect-portability`, c2.
- **Experiment** RT13-HOSTED-CANCEL-CLEANUP-PORTABILITY-01.
- **Baseline** `5ea41b84eb935eda46ec55804948314c5e7487cc`.
- **Evidence** Matched Linux x86-64 and Node-hosted wasm32 executions, linked artifact and import inspection.
- **Decision status** Exploratory under [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md), [ADR-063](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md), [ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md) and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md).

## Question and exact workload

The [earlier hosted rollback comparison](RT-13-ORDERED-ROLLBACK-CROSS-BACKEND-2026-11-25.md)
checks independent cleanup outcomes in a one-owner write model. The
[JS-hosted descriptor comparison](RT-13-JS-HOST-DESCRIPTOR.md) observes
actual file and descriptor effects. This experiment asks whether two
locally owned byte objects remain subject to the same cleanup and
result observation when a cancellation request can be recorded during
body work or inside the inner release callback.

The native C++ realization uses noncopyable ownership wrappers and
ordinary C++ destructor calls. The native C provider allocates and
frees actual two-byte buffers. The freestanding wasm32 C realization
makes the equivalent cleanup dispatch explicit. Its Node host creates
actual two-byte `Uint8Array` objects and removes released references
from its resource map. The two host implementations retain the actual
bytes for every remaining object at the end of the core operation.
A separate outer harness then retries the remaining releases. The
measured Node boundary is ownership in the host map. Garbage
collection time is outside that boundary.

The [fixed test domain](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/protocol.json)
crosses five cancellation request positions, four possible subsets
of denied releases, and a reported write status. Cancellation is a
local request observed at explicit checkpoints. No thread, timer or
asynchronous interruption is involved. The providers deliberately
write byte 7 into the inner object even when the write reports failure.
The body reports that failure if the same callback also requests
cancellation. If a request arrives during inner release, the
body's result has already been selected. Cleanup continues in LIFO
order after each reached branch.

```mermaid
flowchart LR
    P["Same request position, write result and release dispositions"] --> N["C++ lexical owner cleanup"]
    P --> W["Wasm explicit cleanup"]
    N --> C["Select primary completion before local cleanup"]
    W --> C
    C --> E["Attempt inner release, then outer release where acquired"]
    E --> A["Observe secondary failures, owner identities, bytes and ordered effects"]
    A --> R["Outer harness retries only the retained objects"]
```

The figure describes both implementations' intended observations.
The experiment checks the actual host effect stream, retained bytes
and outer harness retry stream separately. The provider's refusal is
the explicit fixture disposition. It does not claim an OS-level
release failure.

## Matched execution and controls

| Build profile | Preserving observations | Deliberate control observations | Linked ELF or Wasm bytes | Missing host release control |
| --- | ---: | ---: | ---: | --- |
| Linux x86-64, GCC C++ O0 | 40 | 40 | 17,400 | Static link refuses `fixture_release`. |
| Linux x86-64, GCC C++ O2 | 40 | 40 | 17,384 | Static link refuses `fixture_release`. |
| Node wasm32, Clang C O0 | 40 | 40 | 862 | Instantiation yields `LinkError`, zero callbacks. |
| Node wasm32, Clang C O2 | 40 | 40 | 689 | Instantiation yields `LinkError`, zero callbacks. |

All four profiles agree with the independent ordered oracle on all
320 executed rows per replay, including the specified control
deviations. The preserving 40 cases per profile include 8 successful
body results, 20 accepted cancellation outcomes and 12 reported write
failures. The fixture normalizes neither cleanup errors nor ownership
out of that comparison. The accepted preserving order is no release
without acquisition, one outer release with only that owner acquired,
and inner release before outer release with both owners acquired.
The outer harness observes no live object remaining after retry.

![Affected rows when the outer cleanup is skipped, with the scalar-preserving subset highlighted](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/skipped-cleanup.svg)

The control suppresses the outer local release when the inner release
is refused. It changes 12 of 40 observations per profile. With only
inner release denied, six cases retain both objects instead of one,
even though primary and cleanup scalars agree. With both local
releases denied, six cases retain the same two objects while losing
the outer failure report and its event. For example, a cancellation
requested during the failed inner release cannot change an already
selected successful body result. With the control, the output still
says successful body with inner cleanup failure, but both objects
remain in the host map. The independently observed native buffers
and JS arrays include their actual payload bytes through that
boundary.

The native link refusal is separate from execution. The positive
ELF inspection checks the target and the five linked ABI functions.
The Wasm engine reports four required imports and the expected
function and memory exports. Removing the declared release import
causes instantiation to fail before the guest can make a callback.
Artifact sizes cover the exact recorded files. They omit libc, the
Node host and other deployment dependencies.

## Reproduction and interpretation

Use GCC and G++ 14.2.0, Clang 23.1.1 at
`6dfe1677ab8dffbc6ec13d53a1e0215d75147689`, Debian LLD 19.1.7,
binutils 2.44, Node v24.22.3 and CPython 3.12.14 on Linux x86-64.
The [runner](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/check.py) compares
a separate case oracle with the actual
[native C++](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/native-core.cpp)
and [Wasm C](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/wasm-core.c)
implementations through their respective
[native](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/native-host.c) and
[Node](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/wasm-host.mjs) hosts.
Seeds 37 and 91 produce the same full
[execution rows](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/observations.jsonl)
and [identity ledger](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/evidence.json).
The [independent raw audit](HOSTED-CANCEL-CLEANUP-PORTABILITY-01/audit.py)
reconstructs the actual mismatch fields and chart from those rows.

```sh
study=research/compiler-and-translation/RT-13/HOSTED-CANCEL-CLEANUP-PORTABILITY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --checkout "$PWD" \
    --cc /usr/bin/gcc --cxx /usr/bin/g++ --clang "$CLANG23" \
    --wasm-ld "$WASM_LD19" --node "$NODE24" --readelf /usr/bin/readelf \
    --rows "$out/rows-$seed.jsonl" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
  cmp "$study/observations.jsonl" "$out/rows-$seed.jsonl" || exit 1
done
python3 -B "$study/audit.py" "$study/observations.jsonl" "$study/evidence.json" \
  --chart "$out/skipped-cleanup.svg" > "$out/summary.json"
cmp "$study/skipped-cleanup.svg" "$out/skipped-cleanup.svg"
cmp "$study/summary.json" "$out/summary.json"
```

The experiment supports a common hosted observation profile for
these cooperative checkpoints and explicitly owned byte objects.
Other targets, a real task cancellation runtime, automatic Wasm
cleanup or exception unwinding, and a shared LLMLang source
lowered by two production backends remain outside the measured
scope. [Stage 6 c2](../../research-management/registry/stage-6.json)
therefore stays open. The next receiver could feed the same
observable workload through a maintained typed lowering and a
real cancellation control, then recheck provider outcomes and
interleavings on both supported targets. The diagram and chart
were checked locally. Hosted rendering and independent human
review remain pending.
