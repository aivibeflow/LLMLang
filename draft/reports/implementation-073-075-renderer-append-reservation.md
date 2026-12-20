# Denied reservation in the selected renderer append provider

The guarded renderer comparison exercises successful vector operations.
This experiment asks whether its selected `stdlib.extend_from_slice`
returns when Rust receives a null pointer for a reservation. In a
separate Linux x86-64 child, the test allocator refuses one tiny
allocation request. The experiment uses no host memory pressure.

The existing joint receipt binds owner `cdaa867f…`, stdlib `03601845…`
and append implementation `9293088e…`. The
[probe](../build/server/tests/renderer_append_reservation_e2e.py)
checks the exact identities, transitive package pins, required contract,
and native source digests. The provider is compiled at O0 and O3 from
the checked native source and the separate Rust
[driver](../build/server/tests/fixtures/renderer_append_reservation_driver.rs)
links its exported generic symbol at `u8`. The driver uses a full
32-byte vector. Its allocator delegates to `System` except when the
first reallocation of that exact pointer from a size of 32 bytes and
alignment of one to a size of 64 bytes is armed to fail.

```mermaid
flowchart LR
  Receipt["cdaa and 036 joint receipt"] --> Source["Authenticated ordinary Rust unit"]
  Source --> Native["Rust 1.85.1 library at O0 and O3"]
  Native --> Probe["Child calls selected append at U8"]
  Probe --> Alloc["Watch the 32 to 64-byte vector growth"]
  Alloc --> Returned["Inactive and empty controls return"]
  Alloc --> Aborted["Denied growth ends with SIGABRT"]
```

The receipt binds the whole Rust unit containing the original selected
provider. The separate driver isolates the provider from the renderer
and distinguishes a real request from the empty-source path. The
child does not write a core dump.

| Mode | Source length | Observed at O0 and O3 |
| --- | ---: | --- |
| Inactive hook | 3 bytes | Returns with the original 32-byte prefix and three ordered suffix bytes. One growth request matches the hook. |
| Armed hook with empty source | 0 bytes | Returns with length 32. The hook stays armed and matches zero growth requests. |
| Armed hook with nonempty source | 3 bytes | Terminates with SIGABRT and emits `memory allocation of 64 bytes failed`. |

The [machine-readable observations](implementation-073-075-renderer-append-reservation.json)
record the exact toolchain, source and linked artifacts from the fresh
capture. These six observations cover the tested provider calls on the pinned Rust
runtime and synthetic global allocator. They leave open the behavior of
the full renderer on allocation failure, universal allocator or runtime
behavior, and the contents of the vector after refusal. The experiment
does not establish a language guarantee or change publication policy.
A direct outcome table captures all observed cases without estimating
performance.

## Reproduce

Use the `cdaa867f…` selected first-block package capture and an existing
build of the server test binary for the
[guarded renderer identity fixture](../src/server/startup_frame/renderer_identity.rs).
Set absolute paths for the checkout, package capture, test binary, Z3 and
the Rust 1.85.1 x86-64 GNU Linux executable. The script checks the exact
Rust executable digest. The capture step forwards every compiler
invocation to that executable with its original arguments and records
only the detached renderer Rust source and compiler arguments.

```sh
test_dir="$checkout/draft/build/server/tests"
probe="$test_dir/renderer_append_reservation_e2e.py"
capture="$(mktemp -d)"
(
  cd "$test_dir/.."
  LLMLANG_ACTIVE_RENDERER_PACKAGES="$packages" \
  Z3="$z3" \
  RUSTC="$probe" \
  LLMLANG_RENDERER_APPEND_CAPTURE="$capture" \
  LLMLANG_RENDERER_APPEND_RUSTC="$rustc" \
  "$server_test" --ignored --exact \
    startup_frame::renderer_identity::active_frame_renderer_vector_links_use_verified_current_publications \
    --nocapture
) > "$capture/receipt.log"
python3 -B "$probe" --rustc "$rustc" --receipt-log "$capture/receipt.log" \
  --capture-dir "$capture" --work-dir "$capture/probe" > "$capture/observed.json"
```

The observation also accepts the previously captured ordinary Rlib input
and argv records named `ordinary-o0.rs`, `ordinary-o3.rs`, and
`ordinary-o{0,3}-rustc.json` with the same exact joint receipt. If the
capture contains the renderer corpus executable, the script authenticates
the full Rust input before removing its private entry point. It then
authenticates the remaining source against the separate ordinary
assembly digest. The generated `observed.json` records exact input and
artifact digests, compiler commands, exit statuses, and complete output.
