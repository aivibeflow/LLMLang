# T15 threads release evidence

Baseline [`6fcb62d0af1562e3f782691b01409be0e8506ded`](https://github.com/aivibeflow/LLMLang/commit/6fcb62d0af1562e3f782691b01409be0e8506ded), tree `ae4c83493e19d50d38761f4df27aa5fa9acea07e`. [Required run 48275305686](https://github.com/aivibeflow/LLMLang/actions/runs/48275305686) tested the identical tree at #1037 head `ae11d336e080a9604595f47d5d09751f2e67bdde`. The [T15 release gate](../../plan-threads.md#t15-integrate-concurrency-evidence-and-define-the-release-gate) remains open.

## Admitted and exercised on Linux x86-64

- **Publication.** The [current 0011 package](../build/server/tests/fixtures/hosted_typed/0011-atomic-publication/)
  exposes `0011-atomic-publication.probe`. The [hosted replay](../build/server/tests/unified_hosted_e2e.py)
  compares the authored SPG with this publication. The production concurrency
  suite authors the same source and contract with the hosted-thread providers
  in a temporary catalog, verifies the imported probe and runs it at O0 and O3.
  The bounded ADR-052 obligations pin the target and primitive identities. The native result domain is `[-1, 0, 1, 3]`, including startup failure, and the relaxed variant refuses commit with witness `2`. Oversized or conditional obligations outside the supported fragment refuse required proof. [Source and borrow refusals](../build/server/tests/host_threads_target.py) · [Required native concurrency job](https://github.com/aivibeflow/LLMLang/actions/runs/48275305686/job/148203478787)
- **T14 handoffs.** Stackless and stackful worker handoffs exercise task-local storage and errno ownership, cancellation and cleanup before readiness. These handoffs stay inside one executor. The separate `cross_executor_completion_case` observes readiness from another executor and takes the cancelled result through a scoped borrow of the original child handle. Transfer of a suspended continuation between executor identities remains unsupported. [Stackless fixture](../build/server/tests/stackless_handoff_target.py) · [Pinned/movable and cross-executor fixtures](../build/server/tests/pinned_fiber_target.py) · [Required MCP scheduling job](https://github.com/aivibeflow/LLMLang/actions/runs/48275305686/job/148204398813)
- **T16b hosted experiment.** The current `build_package` opt-in admits one checked pinned heavy provider and a stackless peer, with one worker and one heavy permit. At O0/O3, `cancel_parked_loop` verifies that an independently authored peer sees an unsettled task, accepts the first request and refuses the duplicate, and that the resumed task can legally return `19`. The ordinary build emits no heavy checkpoint. The authored case leaves unwind, cleanup count and FLS retention unobserved. General loop eligibility and production multi-worker activation remain outside this profile. [Fixture](../build/server/tests/pinned_heavy_loop_target.py) · [Required MCP scheduling job](https://github.com/aivibeflow/LLMLang/actions/runs/48275305686/job/148204398813)
- **External C ABI.** Required MCP I/O builds and runs O0/O3 consumers covering host and LLMLang-created threads, TLS and errno address behavior, callback/handoff paths, and the POSIX deferred cancellation control with joining, one cleanup and byte-delivery observations. [I/O entry](../build/server/tests/libc_io_target.py) · [errno fixtures](../build/server/tests/shared_errno_target.py) · [POSIX control](../build/server/tests/fixtures/posix_cancel_io.c) · [Required MCP I/O job](https://github.com/aivibeflow/LLMLang/actions/runs/48275305686/job/148204398573)

## Private and optional evidence

- Required Rust tests `private_pinned_lifecycle_consumes_emitted_pins_from_a_fresh_import` and `private_pinned_pair_probe_lowers_two_exports_from_a_fresh_import` passed. The private lifecycle test consumes typed emitted pins, checks same-worker FLS through park/resume and one cleanup before readiness, and rejects mismatched pins before artifact publication. The pair test exercises two compiled pinned sources under the private one-permit runtime. The hosted API exposes neither private entry. [Rust tests](../src/server/lib.rs) · [Private lifecycle lowering](../src/server/native/pinned_heavy_loop.rs) · [Required Rust job](https://github.com/aivibeflow/LLMLang/actions/runs/48275305686/job/148204397752)
- The authored process cases are in a separate optional workflow. They check normal `ok\n`/exit 0, cancelled cleanup `cleanup\n`/exit 7, empty stderr and a separate timeout control. The CPU clock probe is a manual measurement, with no required timing assertions. [Process cases](../build/server/tests/task_process_cases_target.py) · [Optional run](https://github.com/aivibeflow/LLMLang/actions/runs/48275305513) · [Clock probe](../build/server/tests/measure_pinned_heavy.py)

## Repeat and remaining adoption evidence

Run at the baseline on Linux x86-64 with Rust 1.85.1, Python 3.12, a C compiler, .NET 8, Boogie 3.5.5 and Z3 4.13.3 on PATH. The ABI evidence assumes the tested Linux ELF/pthread and host libc contracts. Caller assumptions include the pinned primitive and callable-effect identities, scoped ownership through terminal cleanup, and borrow/effect eligibility at a handoff. The finite model gives target-specific allowed outcomes under those assumptions. Liveness, arbitrary foreign callbacks or unbounded schedules are outside that proof. [Required workflow](../../.github/workflows/ci-required.yml) · [Toolchain setup](toolchain-environment.md)

```sh
export RUSTUP_TOOLCHAIN=1.85.1
cargo build --locked --manifest-path draft/build/server/Cargo.toml
cargo test --locked --manifest-path draft/build/server/Cargo.toml
server=draft/build/server/target/debug/llmlang-server
python -B draft/build/server/tests/native_build_e2e.py "$server" --suite concurrency
python -B draft/build/server/tests/mcp_e2e.py "$server" --suite scheduling
python -B draft/build/server/tests/mcp_e2e.py "$server" --suite io
# Optional, outside Required CI
python -B draft/build/server/tests/process_cases_e2e.py "$server"
python -B draft/build/server/tests/measure_pinned_heavy.py --opt 3 --seed 7 --repeat 3
```

First external adoption evidence should replay public publication and ownership from a clean consumer catalog resolving the adopting edition's published providers, with O0/O3 native and C consumers and the existing refusal controls. A claim of cross-executor transfer would need distinct executor identities and ownership through actual transfer. A claim of public heavy lifecycle support would need an authored FLS and cleanup case under the adopting profile, distinguishing a cancellation request from terminal settlement. These claims remain open. [T14–T16 plan](../../plan-threads.md#t14-implement-movable-stackful-fibers-on-the-initial-target) · [Heavy adoption scope](../adr/053-threads-coroutines-and-local-storage.md#cpu-heavy-stackful-tasks)

### T14 cross-executor adoption boundary

At main `bb5be19f5f762e38180dbaeaf12d8d8b0ce4d4e3`, the authored movable profile chooses a worker inside the existing executor. `task_fiber_switch_worker()` takes no destination, and the build configuration exposes no cross-executor profile. The private generated probe on `ccd32c0e6c8b03e8fda11f89f4a8137a6d3c913b` proves a two-queue continuation with the original admission scope. It supplies the destination inside the test. [Hosted wrapper](../src/server/builtin.rs) · [Native scheduler](../src/server/native_local_tasks.rs) · [Build options](../src/server/lib.rs) · [Private proof revision](https://github.com/aivibeflow/LLMLang/commit/ccd32c0e6c8b03e8fda11f89f4a8137a6d3c913b)

The adopting edition still needs a concrete destination contract. An ADR-053 `SwitchTo` can take a typed destination capability with a lifetime covering dispatch, an authenticated executor identity, and defined placement refusal for a stale, closed, or ineligible destination. A narrower opt-in could pre-admit a fixed pair and authorize one destination for the scoped launch. Both would keep the original scope responsible for cancellation, cleanup, and result settlement. The fixed-pair option would establish only that bounded profile. [ADR-053 interface and placement](../adr/053-threads-coroutines-and-local-storage.md#interface-and-ownership)

The private owned-resource test uses the admitted `match stdlib::io::stdin()` shape. Its `stdlib.File` remains in the generated frame through the park and cooperative cancellation. The test observes the duplicate descriptor while the destination is parked and checks its absence while the original admission is still pending. The observation uses a private stdin file and reads descriptor links. General record transfer and a syscall-count claim remain outside this case. [Movable ownership checker](../src/server/native.rs) · [Exact stdio resource profile](../src/server/native_resource.rs) · [Existing same-executor authored ownership case](../build/server/tests/shared_errno_target.py)
