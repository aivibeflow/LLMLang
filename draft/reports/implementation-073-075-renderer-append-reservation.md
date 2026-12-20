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

## Denied reservation inside the complete guarded renderer

The [whole-renderer runner](../build/server/tests/renderer_whole_reservation_e2e.py)
uses the same exact `cdaa867f…` and `03601845…` capture and joint query
`0857dcb3c54e1e7c821e351d8c139ff2127dfe4942f84c61da2f0754646b970a`.
It authenticates both ordinary Rust inputs, compiler settings and the
assembled prefix. The [private observer](../build/server/tests/fixtures/renderer_whole_reservation_driver.rs)
replaces the corpus entry point and adds a synthetic global allocator.
The assembled renderer, clone, append and trap bytes stay identical.

The complete one-record frame `4c5357026300000000` takes the ordinary
two-argument header and the constant expression branch. The observer
captures the 49-byte alignment-one allocation inside the renderer and
matches exactly one 49-to-98-byte growth of that pointer. In a
[separate calibration executable](../build/server/tests/fixtures/renderer_whole_reservation_calibration.rs),
one marker before the unique `b"    let "` append checks the pointer,
49-byte length and capacity, and ordered eight-byte source. The traced
site immediately precedes the allocator event at O0 and O3. Only the
calibration executable has that additional call in the renderer.

```mermaid
flowchart LR
  H["Full 49-byte header clone"] --> A["Append eight bytes to the same vector"]
  A --> G["Request 98 bytes for the captured pointer"]
  G --> S["Delegated growth: compare the complete result"]
  G --> D["One denied growth: observe child exit"]
```

| Complete renderer probe | Observed at O0 and O3 |
| --- | --- |
| Matching reservation delegated | Returns all 107 independently expected output bytes |
| Armed allocator, truncated frame | Returns an empty vector before capturing a header |
| Armed allocator, alternate helper header | Returns all 103 independently expected output bytes with zero matching growth requests |
| Matching reservation denied once | Ends with SIGABRT and the 98-byte allocator diagnostic after the refusal marker |

The eight primary child executions and four site calibrations are recorded
in the [compact evidence](implementation-073-075-renderer-whole-reservation.json).
Both original corpus executables also replay all 66,180 cases and 805,504
expected bytes per optimization. The runner retains the source and
artifact digests, target, compiler, actual stderr/stdout and exit statuses.
The synthetic allocator returns null only for the watched request and
uses no host memory pressure. The denial observation covers this selected
input and Rust runtime. Post-failure buffer contents, general allocator
behavior and the language policy for reservation failure remain open.
The categorical table displays all observations.

To reproduce, reuse the compiler wrapper capture above. The
`--capture-dir` must carry the original detached executable inputs
`ordinary-o{0,3}.rs` and their wrapper-recorded Rust invocations. The
runner uses retained `renderer0` and `renderer3` binaries when available
or rebuilds them from the authenticated source.

```sh
python3 -B "$test_dir/bootstrap_guarded_renderer_cases.py" --encoded-corpus \
  > "$capture/corpus.bin"
python3 -B "$test_dir/renderer_whole_reservation_e2e.py" \
  --rustc "$rustc" --receipt-log "$capture/receipt.log" \
  --capture-dir "$capture" --corpus "$capture/corpus.bin" \
  --work-dir "$capture/whole-renderer" > "$capture/whole-observed.json"
```
