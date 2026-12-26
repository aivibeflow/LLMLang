# RT-11 — Current ordinary native build authority boundary

**Study:** `build-action-authority/c2`. **Experiment:** CURRENT-BUILD-ROUTE-BOUNDARY-01.
**Outcome:** Source applicability confirmed for this route at the named revisions; maintained remote reuse remains unexercised. **Status:** Partial. No architecture decision.

## Question and method

Does the current MCP `build_package` expose a maintained action encoding and a distinct authority for admitting remote native results, or does [the ordinary delivery result](RT-11-NORMAL-DELIVERY-BOUNDARY.md) still apply? This source study is a separate comparison from [the authorized Bazel/cache replay](RT-11-ACTION-BAZEL-CONSUMER.md). Repeating that external cache workload cannot settle the ordinary Toolchain integration question.

The [protocol](CURRENT-BUILD-ROUTE-BOUNDARY-01/protocol.json) was published at `1ec1a49dc277aed1a0eea6d0f245ceaac52b056f` and the [line-oriented checker](CURRENT-BUILD-ROUTE-BOUNDARY-01/audit.js) was frozen at `dc1b0d0fd07c983367e4b317313f0e8f884ba279` before collecting this comparison. The review fetched pinned Git blobs for the five prespecified source files at the historical r9 baseline, exact current main and the exact #1098 candidate. Manual reading followed dispatch, authorization, lowering, native C imports, and publication. A separate source extraction recorded strict request fields and line locations. It is not a complete Rust call-graph checker; keyword absence alone is not evidence of absence.

## Observations

**All five named blobs are byte-identical across the three revisions** in the [source observations](CURRENT-BUILD-ROUTE-BOUNDARY-01/source-observations.json). There is therefore no code delta to those files that would invalidate the earlier source-bound finding. This result does not transfer historical run observations to any new binary or dependency closure.

~~~mermaid
flowchart LR
    A["MCP request principal"] --> B["Strict build_package arguments"]
    B --> C["Selected committed snapshot and target"]
    C --> D["Local lowering and selected C archives"]
    D --> E["Invoke selected local compiler"]
    E --> F["Publish local ELF or archive and optional companions"]
~~~

The arrows summarize the ordinary request route for an admitted target. The scoped evidence for each arrow is:

| Boundary | Current source observation | Unsupported interpretation |
| --- | --- | --- |
| Request principal | [HTTP](../../../draft/src/server/http.rs#L305-L376) checks the endpoint bearer token before dispatch. [Public schema](../../../draft/src/server/main.rs#L948-L975) and [strict Build struct](../../../draft/src/server/lib.rs#L3215-L3233) admit snapshot, target, artifact and runtime profiles, optimization and explicit heavy-loop options. | Permission to call the local Toolchain is not independent authority to supply trusted compiled results. There is no result offer, transport, key, or builder field on this path. |
| Build inputs | [Build](../../../draft/src/server/lib.rs#L2604-L2657) selects a committed snapshot, admits a target/profile, validates and lowers, and calls [native compile](../../../draft/src/server/native.rs#L4604-L4655). That function stages Rust, and resolves `RUSTC` from the host or uses the default. | The public argument tuple is not an encoding of the full action, since it does not bind tool identity, environment, host tool libraries or link closure. |
| Native dependency discovery | [C archive staging](../../../draft/src/server/c_abi.rs#L573-L721) gathers requested symbols and resolves regular archives through its state root, configured paths or native compiler discovery; on Linux it stages selected archive members with readelf, objcopy, ld and ar. These steps precede the final local compiler invocation. | Source confirms some logical inputs and selects concrete local dependencies, not a recorded hermetic whole-action dependency digest, remote worker environment or digest-pinned identities for all helper tools. |
| Result and delivery | [Native compilation](../../../draft/src/server/native.rs#L4668-L4697) can build an additional local runtime provider and invokes the selected compiler; the local artifact is staged before [publication](../../../draft/src/server/lib.rs#L2681-L2709). Linux executable debug companions use a [digest-named debug file plus debug link](../../../draft/src/server/native.rs#L4760-L4780). | Output naming and companion content identity do not bind the entire output set to an independently authorized build action. The returned build status is `unchecked`. |

The current public Build request offers no documented remote result admission. The traced entry point lowers and invokes the compiler before publishing; no supported substitution route was found **in this entry point**. Previously reported authorized external cache activity, candidate REAPI encodings, package registry validation, and proof cache hits remain separate observations. In particular:
- Changing an input can affect selected bindings or staged archive bytes locally. No ordinary remote key/hit exists here to measure.
- Changing the selected compiler can change the actual invoked tool locally. This is not a remote tool-equivalence decision.
- A registry change belongs first to package import/edition validation; external candidate action key sensitivity has been tested separately. It is not ordinary remote action invalidation.
- The endpoint authorization check gates the request, not remote result provenance or revocation of a cache producer.

## Reproduction and next discriminator

Use a complete repository clone with these three pinned commits reachable and Node.js; the structured receipt comes from independent extraction over the exact source inputs. No compile, remote call, clean rebuild, or timing measurements were taken in this source audit. The [r8](RT-11-ACTION-BAZEL-CONSUMER.md) and [r9](RT-11-NORMAL-DELIVERY-BOUNDARY.md) command recipes remain the separate executable evidence.

```sh
study=research/toolchain-and-collaboration/RT-11/CURRENT-BUILD-ROUTE-BOUNDARY-01
tmp=$(mktemp -d)
node - "$study/protocol.json" > "$tmp/pinned.json" <<'JS'
const fs = require("node:fs");
const {execFileSync} = require("node:child_process");
const p = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const git = (...args) => execFileSync("git", args, {encoding:"utf8"});
const b = Object.fromEntries(Object.entries(p.subjects).map(([name,commit]) => [name,{
  commit, files:Object.fromEntries(p.roster.map(path=>{
    const id=commit+":"+path;
    return [path,{sha:git("rev-parse",id).trim(),content:git("show",id)}];
  }))
}]));
process.stdout.write(JSON.stringify(b));
JS
node "$study/audit.js" "$tmp/pinned.json" | cmp "$study/source-observations.json" -
```

Criterion `c2` stays open. The smallest new discriminator is an explicitly maintained isolated route, if introduced, that can admit and reuse a real native result from an independently authorized builder. Then freeze a baseline, compare original outputs against an independent clean build and record stable/mutated input closure, authority, misses, refusals and delivered bytes. Do not use an external adapter alone to claim this route exists now.
