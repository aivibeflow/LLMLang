# POB-006 native owned cleanup at the scope boundary

This experiment contributes the exact POB-006 cleanup family to the [Stage 1 contract corpus and routing study](../../research-management/registry/stage-1.json) and the [verification-gate research criterion](../../../PLAN.md#1323-review-and-verification-gates). It compares the eight [POB-006 revision 1](cases/POB-006.json) inputs with real ordered events from two C exports of one ordinary LLMLang package. The reference meets the bounded O1 observation in all eight cases. The negative control fails the same inner-scope check in three cases and still releases the transferred owner exactly once before the outer export returns. This adds a native runtime observation to the benchmark and records which ordinary verification route actually ran.

## Scope and mechanism

POB-006 crosses an acquisition count from zero to three with a Boolean selecting a normal or failure return. O1 requires equal multisets of acquired and released token identities, with release after acquisition and no duplicated release. The finite reference expects release in reverse acquisition order. The finite mutant omits the release of the newest token on nonempty failure. The inputs, scope boundary, expected outcomes and falsifiers were fixed in the [preregistration](POB006-NATIVE-OWNERS-01/scope.md).

The owner is a noncopyable record holding an inert integer. The reference uses ordinary block exit and the selected record cleanup operation. The control moves the newest owner from the inner scope to the outer caller on nonempty failure. Older owners are cleaned up in the inner scope, and the outer caller marks the end of that scope before its own cleanup runs. On success and empty failure the control follows the reference. Both exports use the same single linked artifact. These actions use the [ownership model](../../../draft/adr/052-ownership-and-memory-model.md) and [structure cleanup](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md) surfaces previously exercised by the [parsed RT-03 study](../../language-design/RT-03/RT-03-PARSED-OWNERSHIP-CLEANUP.md). The exact acquisition-count/failure product and the deferred-owner scope comparison differ from that study's move, cancellation and budget paths.

~~~mermaid
flowchart TD
    A["Acquire zero to three owned tokens"] --> B["Emit exit reason before cleanup"]
    B --> C{"Deferred export with nonempty failure?"}
    C -->|No| D["Inner scope releases every owner in reverse order"]
    C -->|Yes| E["Move newest owner to outer caller and release older owners"]
    D --> F["Mark the end of the tested scope"]
    E --> F
    F --> G{"Outer caller has a transferred owner?"}
    G -->|Yes| H["Outer scope releases that owner once"]
    G -->|No| I["Return result to native caller"]
    H --> I
~~~

The observer writes numeric markers for acquisition, release, exit reason and boundary. It performs no resource operations. The replay independently predicts the marker sequence, folds live ownership through the actual events and checks scoped O1 against the archived [finite oracle](oracles.py). Replacing selected cleanup with scripted release events would test only the trace checker. Leaving a real resource unclosed would conflate scope detection with a physical leak. The ownership-transfer control makes the scope distinction observable without either change.

## Native observations

Each replay makes 16 calls, one fresh process per combination of export and input. All 16 return the expected value and match the independently predicted full event order. The reference meets O1 in 8/8 cases and the control in 5/8 cases. Complete export traces end with an empty live set in 16/16 cases.

| Acquisitions | Exit | Reference O1 inside scope | Deferred O1 inside scope | Deferred live token at boundary |
| ---: | --- | --- | --- | --- |
| 0 | Normal | Meets | Meets | None |
| 0 | Failure | Meets | Meets | None |
| 1 | Normal | Meets | Meets | None |
| 1 | Failure | Meets | Fails | 0 |
| 2 | Normal | Meets | Meets | None |
| 2 | Failure | Meets | Fails | 1 |
| 3 | Normal | Meets | Meets | None |
| 3 | Failure | Meets | Fails | 2 |

For a three-acquisition failure the reference emits acquisitions 0, 1 and 2, the failure reason, then releases 2, 1 and 0 before the scope marker. The control releases 1 and 0 before the marker and 2 afterward. The [machine-readable evidence](POB006-NATIVE-OWNERS-01/evidence.json) retains every marker, O1 classification and live set. The table shows the complete family without a separate chart.

## Verification and evidence boundary

The ordinary Toolchain accepted the change set, re-read and matched all seven authored body rows, verified and committed the package, then imported the exact snapshot in a fresh server and built it as a Linux x86-64 optimized C shared library. Workspace verification reported `ASSUMPTIONS_RECORDED` with one primitive boundary. The published obligation inventory contains one body-conformance row and thirteen call-compatibility rows. Two published run rows reference that body-conformance obligation and have status `ASSUMED`. The report exposed no separate unsupported entry. Fresh import and build both reported `unchecked`.

The observed package route produces no O1 proof obligation or checked solver certificate for this trace. The bounded native comparison supplies evidence of cleanup correspondence for these authored bodies, the finite inputs and this linked artifact. It leaves open formal O1 generation and admission, other benchmark families, and cleanup under process interruption, concurrency or other targets. Existing managed verification gates govern proof admission. See the [benchmark routing report](TOOLCHAIN-ROUTING.md) for other route boundaries.

## Reproduction

Run from the [fixture directory](POB006-NATIVE-OWNERS-01/) in a checkout containing baseline `4e70cf996ef4598521c62f59b98af55f22967a6c` and the Toolchain build source revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The runner checks exact source and helper object identities between these pins and requires server SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. Both executions used Python 3.12.14, Debian GCC 14.2.0 and GNU Binutils 2.44 on Linux x86-64. Use `LLMLANG_RESEARCH_TOOLS` for the prepared tool directory containing the pinned executable and local helper tools from the RT-03 replay.

~~~sh
export DOTNET_ROOT="$LLMLANG_RESEARCH_TOOLS/dotnet-8.0.419"
export RUSTC="$LLMLANG_RESEARCH_TOOLS/rust-1.85.1/bin/rustc"
export BOOGIE="$LLMLANG_RESEARCH_TOOLS/boogie-3.5.5/boogie"
export Z3="$LLMLANG_RESEARCH_TOOLS/z3-debian-pinned/usr/bin/z3"
export LD_LIBRARY_PATH="$LLMLANG_RESEARCH_TOOLS/z3-debian-pinned/usr/lib/x86_64-linux-gnu"
PYTHONHASHSEED=37 python3 -B run.py "$LLMLANG_RESEARCH_TOOLS/cargo-target/debug/llmlang-server" > result-37.json
PYTHONHASHSEED=91 python3 -B run.py "$LLMLANG_RESEARCH_TOOLS/cargo-target/debug/llmlang-server" > result-91.json
cmp evidence.json result-37.json
cmp result-37.json result-91.json
~~~

The two full executions produced byte-identical receipts, including the 3,550,912-byte linked library identity, C header identity and every trace. Fixture inputs are the [seven canonical bodies](POB006-NATIVE-OWNERS-01/bodies.json), [C marker source](POB006-NATIVE-OWNERS-01/observer.c), and [replay](POB006-NATIVE-OWNERS-01/run.py). The temporary native objects are recreated by the replay. The diagram was checked against the captured traces. Live GitHub rendering was outside this local run.
