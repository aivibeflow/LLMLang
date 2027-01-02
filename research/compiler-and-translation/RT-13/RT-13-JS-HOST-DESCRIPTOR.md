# RT-13 real descriptor effects through explicit JavaScript Wasm imports

- **Study ID** `RT13-JS-HOST-DESCRIPTOR-01`
- **Registry study ID** `backend-effect-portability`
- **Registry criterion** `c2`
- **Status** Completed for the native System V and JS-hosted Wasm pair. The wider target matrix remains open.
- **Outcome** Matching scoped effects and execution rejections
- **Decision status** No change to accepted target or compiler policy
- **Baseline** `ac1434d2406977a774de23f6625cddfa1461dbd8`
- **Evidence type** Executable with binary inspection and independent system-call observation
- **Updated** 2026-12-20
- **Normative boundary** Exploratory target evidence

## Problem and hypotheses

The [real descriptor replay](RT-13-REAL-DESCRIPTOR-LIFECYCLE.md) compares native Linux with WASI. The [target evidence matrix](RT-13-TARGET-SUPPORT-EVIDENCE-MATRIX-2026-11-25.md) also contains a JS-hosted Wasm profile whose earlier effects are scalar callbacks. This study asks whether plain core Wasm with explicit JavaScript resource imports can agree with native Linux for a real file lifecycle. A common source validates the request, takes one authorized host lease, writes a byte prefix, and closes it even after partial or failed progress. A skipped close should be detectable even when the returned status and file bytes remain correct.

The [protocol](JS-HOST-DESCRIPTOR-01/protocol.json) fixes the target lanes, effects, comparisons and rejection criteria before execution. The tested hypothesis is that each admitted case preserves its ordered effects, outcome and file bytes across both lanes. For the skipped-close case the hypothesis predicts a live descriptor despite matching the normal success status and bytes.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| artifact · Bind typed core Wasm imports and native source to real execution. | Wrong signature, unexpected import, implicit WASI or inspection alone falsifies the target claim. | Both Wasm modules have three function imports in `llmlang_lease`. The transfer export accepts `(i64, i32, i32)` and returns `i32`. All four artifacts executed. | [Receipt](JS-HOST-DESCRIPTOR-01/evidence.json). Python decodes binary sections and type indices independently of Node's runtime import and export checks. | Add a second JS engine or deployment host and bind a production frontend. |
| effects · Compare real acquisition, progress, close, liveness and contents. | The exact operation status, effect sequence and file bytes agree with the independent reference. | All 44 ordinary outcomes match. The capped provider writes one byte, reports partial progress and closes. A read-only write fails and still closes. | [Full observations](JS-HOST-DESCRIPTOR-01/evidence.json). The Python harness reads files separately, and strace checks the real descriptor calls. | Natural short progress and delayed close failures remain separate cases. |
| rejection · Distinguish runtime, language and resource errors. | Invalid requests and unknown grants make no file calls. Missing import fails before effects. Omitting close leaves the handle visible. | Signed negative, oversized and high-word arguments are rejected. Unknown grant does not acquire. Missing import raises `LinkError` with zero file calls, and the skipped-close control lives through the probe. | [Negative and traced cases](JS-HOST-DESCRIPTOR-01/evidence.json). The raw kernel-call projections and independently measured file contents agree with the separate reference. | Wider authorization scopes and concurrent handle reuse are outside this serial study. |
| matrix · Identify execution and remaining work for all eleven target rows. | No unexecuted pairing is promoted based on adjacent evidence. | The `wasm32-js-host` resource row now has execution. Native System V is the reference lane. All eleven historical rows keep their prior profile identity. | [Matrix projection](JS-HOST-DESCRIPTOR-01/evidence.json) is tied to the [original matrix](TARGET-SUPPORT-MATRIX-01/matrix.json) and [preceding audit](REAL-DESCRIPTOR-LINUX-USER-01/matrix-audit.json). | Same resource effect trace on Windows, embedded and required atomic profiles remains open. |

## Prior art and alternatives

The [WASI lifecycle](RT-13-REAL-DESCRIPTOR-LIFECYCLE.md), [hosted Linux guest replay](RT-13-REAL-DESCRIPTOR-LINUX-USER.md) and [raw Linux ABI replay](RT-13-REAL-DESCRIPTOR-RAW-LINUX.md) supply different resource-provider boundaries. This study adds a direct JavaScript provider with a named import module and a distinct lease admission event. Both new lanes use one C operation source. Separate real provider code binds that source to native libc or to Node file operations. A JavaScript simulation could check Wasm call ordering but would leave file effects and OS descriptor lifetime unobserved.

## Formal model and assumptions

The input is a signed 64-bit requested count, an integer grant and a control bit for deliberate skipped close. Counts outside 0–3 return status 4 before any resource call. The host retains the pathname of the isolated test file and offers grant 7 only. Successful acquisition yields opaque lease 31. Unknown grant and absent file return status 8 and do not proceed to write or close. A length accepted by the wrapper attempts one write from the prefix of `abc`. Bit 0 of the status identifies failed or incomplete write progress. Bit 1 denotes close failure on the admitted path. The host probes the underlying OS descriptor after the function has returned and only then closes any intentionally retained descriptor.

The bounded partial-progress control gives the provider a one-byte ceiling for a three-byte request. The resulting native kernel operation writes one requested byte. It tests caller handling of provider-reported partial progress. It supplies no evidence that an ordinary three-byte regular-file write naturally returns one byte.

```mermaid
flowchart LR
  A["Same C operation and requested byte prefix"] --> B["GCC native ELF · explicit grant adapter"]
  A --> C["Clang core Wasm · named JS lease imports"]
  B --> D["Real Linux file descriptor"]
  C --> D
  D --> E["Independent file contents and OS liveness probe"]
  D --> F["strace acquisition, write, close and probe"]
  E --> G["Compare against Python effect and byte reference"]
  F --> G
```

The fixture stages one allowed pathname per run. The Wasm module passes only a grant number and a range in its own linear memory. Both providers guard the issued handle. The JavaScript write import checks the range against the memory extent before passing those bytes to Node. These checks do not constitute a general-purpose capability or sandbox proof. The read-only case uses a real read-only descriptor and observes the OS refusal of a write. No unavailable authority is granted to make a negative case succeed.

## Experiments and method

- **Fixture:** [Common C operation](JS-HOST-DESCRIPTOR-01/operation.c), [native provider](JS-HOST-DESCRIPTOR-01/native.c), [JavaScript provider](JS-HOST-DESCRIPTOR-01/host.mjs) and [Python case fixture](JS-HOST-DESCRIPTOR-01/run.py).
- **Tool versions:** GCC 14.2.0, Clang 23.1.1, Wasm LLD 19.1.7, Node v24.22.3, strace 6.13 and CPython 3.12.14 on Linux x86-64. Exact executable hashes are in the receipt.
- **Expected output:** Exit zero with 44 ordinary comparisons, 28 traced counterparts, two direct missing-import controls and two traced missing-import checks.

Native GCC lowers the common C operation and its libc adapter at O0 and O2. Clang builds the same operation for `wasm32-unknown-unknown` at the matched optimization intent. LLD links without WASI or a start entry. The Python binary reader checks the import, type and export sections and rejects a start section independently of Node's WebAssembly reflection. The operating-system tracer filters the exact generated file path, then tracks its acquired descriptor for the liveness probe. The structured receipt keeps selected syscall results in order and removes incidental process and file identifiers. The Python harness independently verifies the file and admitted byte count.

```sh
study=research/compiler-and-translation/RT-13/JS-HOST-DESCRIPTOR-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" "$GCC14" "$CLANG23" "$WASM_LD19" \
    "$NODE24" "$STRACE" "$out" > "$out/receipt-$seed.json"
  cmp "$study/evidence.json" "$out/receipt-$seed.json"
done
```

The source paths and compiler identities are pinned by SHA-256 in the receipt. Resolve the five tool variables to the named executables of those versions before replay. Pass the `wasm-ld` executable or alias so LLD selects its Wasm driver. A denied ptrace route is represented explicitly as unavailable tracing, while the untraced application and missing-import checks still run.

## Results and evidence classification

| Case | Real operation effects | Status / file / post-operation descriptor |
| --- | --- | --- |
| Full request | Acquire, write three, close | 0 / `abc` / closed |
| One-byte or zero request | Acquire, write exactly requested length, close | 0 / `a` or empty / closed |
| Three requested, one admitted by provider | Acquire, write one, close | 1 / `a` / closed |
| Read-only | Acquire, write returns EBADF, close | 1 / `sealed` / closed |
| Absent file | Acquire returns ENOENT | 8 / absent / no descriptor issued |
| Unknown grant | Local provider returns EACCES before open | 8 / `sealed` / no descriptor issued |
| Invalid signed length | No host import calls | 4 / unchanged / no descriptor issued |
| Omitted close | Acquire, write, probe live, then harness close | 0 / `abc` / live at the checked boundary |
| Missing JS close import | Node rejects instantiation, with no file operations | `LinkError` / unchanged / no descriptor issued |

The binary sizes at O0 and O2 were 16,816 and 16,824 bytes for Linux, and 792 and 624 bytes for core Wasm. These artifact observations do not compare deployment footprint because the Wasm host and native libc are separate runtime requirements. Each optimization cell executes one case per row input and one additional traced launch for each of seven discriminator inputs. Four skipped-close controls match the successful status and file bytes and fail the full resource observation. In both Wasm cells the direct and traced missing-import runs reject the missing function. The traced rejections make no calls against the selected file.

### Negative results, rejected options and UNKNOWN

The high-word count `2^40 + 2` rejects before acquire, despite having a small valid low word. The repeated trace orders read-only write failure before cleanup and preserves actual Linux EBADF. The skipped-close trace places the live descriptor probe before harness cleanup, while the real operation closes before probing. The closed descriptor returns EBADF in both providers. A host operation can fail later after successfully acquiring a descriptor; delayed or concurrent close errors are not exercised by this fixture.

## Limitations and threats to validity

Both lanes run on one Linux x86-64 host, including Node's actual file provider. The JS host exercises core Wasm without WASI, and the test makes no browser filesystem or JS portability claim. The current study adds no physical target observation, Cortex-M3 resource trace, Windows native API validation, no-A runtime linkage or exact atomic profile resolution. The native reference uses System V, with the explicit Microsoft x64 hosted bridge still open. The eleven-row audit records remaining tests and separates adjacent execution from exact evidence.

## Decision boundary and recommendation

This is new execution evidence for `wasm32-js-host` under [PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation) and the [stage-6 registry](../../research-management/registry/stage-6.json). The existing WASI and raw Linux profiles retain their earlier evidence. The next comparable hosted test uses the same lease operation through the explicit Microsoft x64 calling convention. A native Windows run requires a handle provider, SDK and runtime. `backend-effect-portability/c2` remains open for those additional pairs.

## Draft impact and traceability

The experiment proposes no draft change. An effect mismatch under either tested optimization would reopen the scoped result.

## Reproduction and quality-gate review

The two seeds produce byte-identical observations, binary hashes and structured receipts. Q1 pass for source, fixture and profile pins. Q2 pass for inspectable target and provider observations. Q3 pass for separating binary structure, execution and independent file/kernel readback. Q4 pass for rejected grants, lengths and imports and the resource-liveness control. Q5 pass for retaining the untested target and source-lowering gates. Hosted Mermaid rendering and independent review remain pending.
