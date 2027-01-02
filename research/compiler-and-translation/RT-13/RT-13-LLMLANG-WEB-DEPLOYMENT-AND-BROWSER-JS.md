# RT-13: Native web hosting, Wasm handlers and browser JavaScript from LLMLang

**Status:** Research proposal; no implementation or experimental results.  
**Related:** [Target backends](TRANSLATION-AND-TARGET-BACKENDS.md), [target capabilities](../../../draft/adr/076-target-profile-capability-bitset.md), [feature registry](../../../FEATURE-REGISTRY.md).

## Question and hypothesis

Can one LLMLang project deliver an ordinary website without handwritten application JavaScript while keeping deployment as simple as replacing a site package? A native HTTP host and independently deployed site packages can provide that workflow without interpreting source on the request path or building a general-purpose LLMLang VM. Test the separation between portable application semantics and target-specific host APIs.

## Candidate architecture

| Execution boundary | Artifact | Responsibilities |
|---|---|---|
| Server host | Native LLMLang executable via LLVM | HTTP, routing, authentication, authorization, database access, quotas and package activation. |
| Server site logic | Optional Wasm module compiled from LLMLang | Per-site handlers through a versioned typed request/response interface and explicit host imports. Do not expose OS services or the full database API by default. |
| Browser | JavaScript ES modules emitted from LLMLang | Event handlers, browser requests and safe, typed DOM updates through an explicit browser profile. No server-only imports. |
| Presentation | Typed templates and static assets | Server-rendered HTML with context-appropriate escaping. Prefer ordinary links and forms that continue to work without JavaScript. |

A site with only templates does not require the Wasm engine on its critical path. Add Wasm when independent deployment or isolation of executable server logic needs it; compare an existing engine before considering a bespoke VM. [WIT and worlds](https://component-model.bytecodealliance.org/design/worlds.html) are a candidate for the host interface. Browser Wasm for compute-heavy kernels is a separate extension; the browser JavaScript route is the primary interaction layer in this study.

## Shared types and semantic boundaries

- Generate request and response codecs and a typed client from one reviewed schema. Share only portable types and pure functions between native, Wasm and browser JavaScript targets. Retain authorization, validation and secrets on the server. Client checks improve usability but are not evidence of request validity.
- For `I64` and `U64`, prototype JavaScript `BigInt` lowering with explicitly checked or wrapping arithmetic as required by LLMLang. Test conversion, division, overflow and boundaries, including `9007199254740993`. Define a lossless transport encoding, such as schema-typed decimal strings for JSON. Do not lower all 64-bit integers to JavaScript `Number`. Specify string and byte indexing, floating-point behavior and async cancellation before expanding the subset. [ECMAScript safe integer range](https://tc39.es/ecma262/multipage/numbers-and-dates.html#sec-number.max_safe_integer)
- Limit guest CPU, memory, output and concurrent instances. Guest interruption does not interrupt a blocked host call: enforce separate host deadlines, cancellation and nonblocking scheduling. Record granted imports and tested limits independently of the module's language contracts. [Wasmtime interruption limits](https://docs.wasmtime.dev/api/wasmtime/struct.Config.html)
- Start with a small explicit browser capability surface, such as DOM events, text updates and HTTP requests. Check the browser artifact for prohibited server imports and test output escaping separately from type conformance. [DOM Standard](https://dom.spec.whatwg.org/)

## Deployment and versioning

Build and verify in CI. A site release bundles the optional Wasm module, templates, content-addressed browser ES modules, static assets and the versioned API definitions. Validate artifact digests, exact imports and compatibility before activation. As a release-wide operation, switch new requests to the new route binding while in-flight requests stay pinned to their old release. Preserve the previous release for rollback. Keep its browser assets until old pages expire, and either maintain compatible API routes for old tabs or require an explicit reload. Keep the release artifact digest, semantic package identity and interface version separate.

## First experiment: /catalog

1. Serve server-rendered catalog pages with a working next-page link. Generate the JavaScript enhancement from LLMLang: intercept the link, request the next page through a generated client and update the list. Do not handwrite application JavaScript or reconstruct the entire page during initialization. Any small runtime adapter is separately reported.
2. Run the same pure sorting and formatting code on the server and in the browser. Compare observable results across targets, including integer boundaries, invalid request data, escaping, and no-JavaScript navigation. Add a negative control that intentionally lowers a 64-bit ID to `Number` and verify the test catches it.
3. Add a Wasm server handler with one permitted catalog lookup import. Compare it with the native handler; reject an undeclared import and verify that an over-budget guest or a slow host call does not stall unrelated requests.
4. Deploy a second package without a host restart. Check in-flight request consistency, old-tab behavior and rollback. Record exact target/compiler/runtime versions, artifact digests, bundle size, cold activation time and request latency for the baseline and the candidate.

The pilot does not require full-language JavaScript support, production frontend framework integration, a general LLMLang interpreter, or a change to the self-hosting sequence. Report unsupported constructs and missing evidence explicitly.
