# LLMLang architecture review · 14 December 2026

**Verdict.** Keep the typed Semantic Program Graph (SPG), exact implementation references, contracts and independent admission of changes. Prioritize a reproducible dependency upgrade across the whole Toolchain. Demonstrate which checks a change invalidates, which results remain applicable and why. Start measuring agent performance while changes to the authoring API are still relatively inexpensive.

## 1. Scope and evidence

This review covers [main at `d4eddce2`](https://github.com/aivibeflow/LLMLang/commit/d4eddce2fbf993f24168458ffc39730c911d203b). Historical links below pin that revision so the findings remain interpretable after corrections. The owner responses and follow-up work are recorded separately. This document advises the project. The accepted ADRs govern within their respective scopes.

The review compared all 65 [decision records](https://github.com/aivibeflow/LLMLang/tree/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr) from ADR-014 through ADR-078 with the [architecture RFC](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/RFC.md), the register, implementation plans and selected loader, graph and verifier code. At that revision, 64 records were accepted within their stated boundaries. [ADR-072](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/072-stdlib-aio-async-files.md#L1-L7) on asynchronous file I/O was proposed. [ADR-054](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/054-structure-operations-and-object-behavior.md#L20-L26) covered the synchronous profile and parameter-type discovery. [ADR-065](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/065-affine-resource-contracts.md#L1-L7) explicitly left the general checker open.

The review checked the register, a real index file and two encodings of a string. The compiler build, CI, formal proofs and million-row load test were outside the original review. Cases below labelled as tests describe how to assess the recommendations. They do not report new execution results.

## 2. Decisions worth retaining

| Decisions | Contribution |
|---|---|
| [014](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/014-git-semantic-merge.md#L22-L29), [015](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/015-toolchain-server-semantic-api.md#L24-L34), [031](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/031-llmlang-server-mcp-package-authoring.md#L13-L24) | Git and pinned dependencies support reconstruction. Isolated workspaces, revision checks and atomic Change Sets protect parallel edits. MCP exposes semantic operations through an adapter. |
| [020](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/020-immutable-objects-and-implhash-calls.md#L17-L27), [074](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/074-bodyhash-and-duplicate-discovery.md#L20-L40), [078](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/078-function-descriptions-and-caller-derivations.md#L98-L122) | `ImplHash` pins an exact implementation. An interface supports checked replacement. Body matches and descriptions help discovery without authorizing substitution. |
| [018](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/018-formal-verification-backends.md#L16-L26), [029](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/029-caller-scoped-verification-obligations.md#L30-L46), [039](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/039-unified-compilation-and-contract-verification.md#L56-L76), [069](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/069-package-verification-run-history.md#L98-L144) | Separate caller obligations, provider conformance, refinement, assumptions and run history let the Toolchain explain and limit rechecking. |
| [026](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/026-structure-contracts-and-invariant-verification.md#L17-L21), [052](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/052-ownership-and-memory-model.md#L1-L8), [054](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/054-structure-operations-and-object-behavior.md#L16-L26), [063](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/063-structure-cleanup.md#L91-L100), [065](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/065-affine-resource-contracts.md#L1-L7) | State contracts, ownership, explicit observation boundaries, cleanup and resource authority make changes across related objects reviewable. |
| [038](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/038-composite-language-version.md#L19-L27), [056](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/056-resource-accounting-and-attribution.md#L19-L26), [057](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/057-resource-limits-and-policy.md#L15-L25), [076](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/076-target-profile-capability-bitset.md#L26-L32), [077](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/077-checked-callback-contract-syntax.md#L69-L90) | Language meaning, target capabilities, resource measurement, enforcement and callback guarantees each have their own scope. |

## 3. Findings and owner responses

The numbering follows the original review. Items 3.1–3.4 had priority before freezing the next package format. Items 3.5–3.12 covered scale and language development. Each of the original examples 4.1–4.4 appears with its corresponding finding. The owner clarified the premise of 3.1, requested contract amendments for 3.7 and planning for 3.8, and asked for explanations of the remaining proposals. A recommendation here does not authorize an additional language change.

### 3.1 and 4.1. One active version of each package

**Original concern.** [ADR-075](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/075-content-addressed-binding-versions.md#L40-L46) excludes selected import versions from the importing package's `VersionHash`. In the reviewed text, historical snapshots B₁ and B₂ can share a version V and import C₁ and C₂ respectively. A's request for B at V is identical in both cases. The [RFC](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/RFC.md#L1605) requires a unique applicable snapshot and an exact receipt. The review originally proposed a separate resolution manifest for choosing among competing snapshots.

**Owner clarification.** One `llmlang-server` can have only one active version of a given package at a time. An archived snapshot or a staged change does not compete with the active state for resolution. The proposal for an additional lockfile is withdrawn. The [updated version rules](../draft/adr/075-content-addressed-binding-versions.md) distinguish active resolution from history.

**Acceptance case.** Load a dependency diamond whose two paths require the same package version. Both must observe the same package state, including one initialization of [package statics](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/062-package-private-static-variables.md#L15-L20). If the paths require incompatible versions, report both paths and fail. Never satisfy a missing pin using a different version. Replace a dependency only through a validated transition under the [upgrade rules](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/073-unified-imports-and-foreign-calling-conventions.md#L55-L71). A failed change must leave the preceding state intact. Check exact replay from clean declared inputs, including a change to an [initializer that preserves the reader's implementation hash](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/062-package-private-static-variables.md#L74-L76).

### 3.2. What exactly does a public interface identify?

[ADR-039](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/039-unified-compilation-and-contract-verification.md#L143-L159) hashes a name and a public contract. With the same name and empty contract, `f(I32) → I32` and `f(I64) → I64` can share an interface identity. [ADR-073](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/073-unified-imports-and-foreign-calling-conventions.md#L57-L69) already requires separate signature checks. A client inspecting that interface alone cannot determine which values it may supply.

Adding the current signature hash to the public key creates another problem. [ADR-068](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/068-network-byte-order-in-structure-layouts.md#L129-L143) makes a structure argument's exact type depend on its layout and target binary interface (ABI). [ADR-036](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/036-canonical-platform-identifiers.md#L25-L37) admits one implementation per binding key. [ADR-076](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/076-target-profile-capability-bitset.md#L163-L169) uses one `("", "c-lang")` selector for C emission while the eventual execution ABI is pinned separately. A single slot cannot directly hold two different implementation hashes for two layouts of the same record.

**Options.** Restrict a published binding to one execution ABI, or separate the logical operation from its concrete specialization. Prefer the latter for portable packages. Give the public revision a logical parameter and result shape, passing modes, relevant effects and contract. Resolve concrete types, layout and calling convention when specializing for the target. Preserve exact checks and retain old identities on migration.

**Test.** Publish `read_port(SockaddrIn) → U16` once for C emission. Two ABIs should retain the same logical operation and have distinct physical signatures where required. Changing the result to `U32` should require a new logical revision or an explicit adapter.

### 3.3. When can a caller proof survive provider replacement?

[ADR-039](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/039-unified-compilation-and-contract-verification.md#L60-L75) limits a modular caller proof to public guarantees. [ADR-044](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/044-floating-point-contract-verification.md#L119-L139) also allows a floating-point proof to inspect the exact selected body, even if the contract says nothing about the result. The server already [retries an exact proof](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/server/floating_native.rs#L968-L995) and [tracks exact calls](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/server/floating_native.rs#L311-L327). This review found no demonstrated cache failure.

Suppose two providers promise only to return an `F64`. One always returns `0.0` and the other `1.0`. Both conform. Proving that the caller receives zero by inspecting the first body creates a dependency on that body. A successful provider conformance check for the second cannot preserve that conclusion.

```mermaid
flowchart TD
    A["Provider changes"] --> B{"Which facts supported the caller proof?"}
    B -->|"Required guarantees"| C["Check the same query and all consumed premises"]
    B -->|"Expanded implementation"| D["Check the exact calls and bindings used"]
    C --> E{"Still applicable?"}
    D --> E
    E -->|"Yes"| F["Reuse caller proof"]
    E -->|"No"| G["Recheck caller"]
    F --> H["Require new provider evidence before admission"]
    G -->|"Success"| H
    G -->|"Failure or unknown"| I["Block required claim"]
```

**Recommendation.** Expose the distinction in the result and admission policy. Prefer a caller proof based on its pinned requirement, with separate proof of public refinement and provider conformance. Allow a proof for a concrete graph when the requirement is too weak. Record expanded implementations and binding dependencies. Retain the [exact query and premise checks](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/069-package-verification-run-history.md#L104-L144). Test both paths on the same replacement and require the zero claim to lose applicability.

### 3.4. What makes a hash reproducible?

**Observed divergence.** [ADR-040](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/040-native-primitive-contracts.md#L76-L85) lists seven ordered sources for `llmlang-primitive-runtime/v3`. The [native server](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/server/primitive_contracts.rs#L162-L180) uses sixteen under the same domain. The RFC describes [both lists](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/RFC.md#L2891-L2922) and [a Rust field-order difference](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/RFC.md#L2941-L2945) in the guarded provider digest. Independent readers need the specific historical recipe to reproduce an issued digest. Section 4.4 addresses documenting and checking the current recipes. A future change of domain remains a separate proposal.

**Encoding example.** [ADR-066](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/066-closed-enums.md#L21-L25) and [ADR-067](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/067-utf8-constant-values.md#L83-L100) describe compact sorted-key JSON and exact Unicode values. In an independent encoder, a line feed can be written as `\n` or `\u000a`. Both decode identically. The two byte sequences produce SHA-256 prefixes `b34e301d813b` and `60e1bc20896d` under the constant domain. Section 4 reproduces this illustration. It establishes a need for precise output rules, without establishing a bug in the existing encoder.

**Recommendation.** Define the exact preimage bytes, including escaping, collection order and file membership. Publish object, byte and digest vectors for two independent implementations. Version changes in the recipe and preserve historical readers. Relying on one serializer is simpler but makes independent reimplementation harder.

**Provider models.** [The registry decision](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/040-native-primitive-contracts.md#L99-L109) and [current matching code](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/server/primitive_contracts.rs#L247-L258) compare callee sets. If two replaceable bindings swap providers A and B, the set remains `{A,B}` while `X(x) − Y(x)` may change sign. Before extending the model to such bindings, test that permutation. Record the significant call-to-provider mapping and its transitive inputs or establish that a model is independent of them. This is a risk for broader use, without a reproduced failure on shipped packages.

### 3.5 and 4.2. Index size and the cost of updates

[ADR-030](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/030-per-table-package-dumps.md#L17-L19) specifies one dump and one index per table. In the [reviewed format](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/build/library/README.md#L99-L113), the [reader and writer](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/library/spg.rs#L591-L644) materialize compact JSON under a [16 MiB implementation guard](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/library/spg.rs#L115-L119). Each entry has a quoted 64-character hash, decimal byte offset, colon and separator. For a nonempty index, braces and the final newline, less the last separator, add two bytes. The [8-byte prefix and 40-byte frame header](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/library/spg.rs#L66-L67) make the i-th [offset](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/library/spg.rs#L294-L320) at least `8 + 40 × i`, counting from zero and ignoring all compressed data.

| Entries in one table | JSON index size | Fixed-width entries only, 32-byte digest plus 8-byte offset |
|---:|---:|---:|
| 53 in [stdlib](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/packages/stdlib/functions.index.json#L1) | 3,850 bytes, checked against the actual file | 2,120 bytes |
| 224,067 | At least 16,777,248 bytes | 8,962,680 bytes |
| 1,000,000 | At least 75,722,223 bytes, about 72.2 MiB | 40,000,000 bytes, about 38.1 MiB |

**Owner direction.** Prefer fixed-width binary entries. The old 16 MiB guard is temporary. Even the compact million-entry example exceeds that guard. The binary column excludes the header. The [proposed physical index](../draft/adr/030-per-table-package-dumps.md) adds 16 bytes per table, giving 40,000,016 bytes for a million entries. Direct offset calculation and lookup without parsing a whole JSON object may improve speed. Timing requires measurement.

**Further option.** The original review suggested deterministic sections or pages with relative offsets. They may help when an insertion shifts many subsequent offsets. They also add ordering, recovery and migration rules. Keep this option open pending measurements. Preserve independent record decoding, deterministic export, cache checks before reading payloads and reconstruction from Git.

**Test.** Compare full and partial reads on one million rows, cold and warm caches, peak memory, parallel access, append, insertion and deletion, Git pack growth, index rebuilding and byte-identical export after input permutation. Include [verification history](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/069-package-verification-run-history.md#L40-L57) growth.

### 3.6. Does impact analysis depend on verification records?

[ADR-029](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/029-caller-scoped-verification-obligations.md#L13-L17) derives dependencies from signatures and bodies. For stored native source, [the graph API](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/build/library/README.md#L39-L55) also uses [call compatibility rows](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/library/graph.rs#L815-L854) to expose calls. The [server creates the obligations](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/build/server/README.md#L341-L345) before the verifier produces any verdict. An unchecked call can therefore already appear in the graph.

The question is how a reader handles a missing or stale derived obligation. If A calls B and that row is missing, a reverse lookup for callers of B must either find A or explicitly report incomplete coverage. A silent empty result could let an agent overlook A during an upgrade.

**Recommendation.** Share one resolved typed graph among compilation, impact analysis and obligation generation. A validated derived projection can accelerate access. Rebuild it on mismatch or refuse a complete result. Check identical reachability after regeneration, including callbacks, initialization and implicit cleanup.

### 3.7 and 4.3. Is the contract strong enough to reject an incorrect implementation?

In the old [scalar rules](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/037-scalar-contract-language.md#L62-L76), an error guard permits an error. Success is constrained separately. The [division example](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/037-scalar-contract-language.md#L103-L121) defines predicate `quotient(1, 0)` as zero. Its old postcondition therefore allows both `DivisionByZero` and successful zero. [Calculator](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/examples/0003-calculator/contract_rules.json#L5-L9) already excludes a zero divisor on success.

**Requested amendment.** Under the [revised scalar checks](../draft/adr/037-scalar-contract-language.md), when the requirement mandates an error, strengthen the example to `right != 0 and result == quotient(left, right)`. Check empty input domains, inputs with no permitted outcome and overlapping success and error conditions. Report witnesses where available and distinguish an inconclusive analysis. Deliberate alternatives should remain expressible. A mutant returning zero on division by zero must fail the strict contract.

### 3.8. Which compiler determines builtin semantics?

The MVP delegates some [concrete type and borrowing checks](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/045-generic-builtin-interfaces.md#L85-L96) to Rust and [omits inferred substitutions](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/045-generic-builtin-interfaces.md#L123-L128) from storage. [User-defined generics](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/046-generic-user-functions.md#L79-L92) already have [specialization-aware evidence](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/046-generic-user-functions.md#L101-L126). The [bootstrap profile](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/076-target-profile-capability-bitset.md#L173-L179) needs C11 and Rust to agree.

**Requested planning item.** In the [bootstrap plan](../plan-bootstrap.md), resolve the ordered builtin substitutions, receiver mode, borrow and effect requirements in the typed SPG before emitting either output. Include relevant facts in proof identity. Exercise one `len` interface at different element types and reject an invalid use after a move before emission. Compare both routes on the same inputs. This is a planned extension of the MVP.

### 3.9. How should the canonical tree identify references?

**Local conversions.** [ADR-042](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/042-fixed-width-integer-conversions.md#L37-L46) uses a local binding name in `conversion_check`. [ADR-074](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/074-bodyhash-and-duplicate-discovery.md#L20-L38) normalizes bound names. Renaming `count` to `n` can leave a textual rule pointing at a vanished name. Two branches could also contain distinct conversions with the same spelling. Keeping names in semantic identity is simpler but sacrifices normalization. Prefer an unambiguous canonical operation reference within the checked body. Retain names for diagnostics. Test renaming, shadowing and separate `runtime` and `disable` conversions across export and import.

**Direct recursion.** If A pins B's hash and B pins A's hash, neither body has an independently computable first hash. [ADR-020](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/020-immutable-objects-and-implhash-calls.md#L27) leaves group identity open. [A recursion capability](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/076-target-profile-capability-bitset.md#L37) expresses support for execution. The [initial profile](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/031-llmlang-server-mcp-package-authoring.md#L15) permits acyclic direct calls. Continue rejecting unsupported cycles. To extend it, consider hashing mutually recursive functions as a group with local references inside and exact external pins. [RT-05](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/research/semantic-representation/RT-05/RT-05-TYPED-SEMANTIC-PROGRAM-GRAPH.md#L60-L68) compares explicit member keys with structural ordering. Explicit keys can influence addresses. The structural experiment caps groups at six members and can merge symmetric members. Test permutation, symmetry, one-member edits and clean reimport before selection.

### 3.10. Can cancellation expose an invalid object?

[ADR-053](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/053-threads-coroutines-and-local-storage.md#L202) permits `CancelCurrent` only through frames admitting that exit. [ADR-054](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/054-structure-operations-and-object-behavior.md#L20-L26) leaves coroutine integration open. [Checked callbacks](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/077-checked-callback-contract-syntax.md#L69-L90) already require applicable effects to be checked.

A child exclusively borrows a record with `a + b = total` and an invariant due on exit. It reduces `a` and calls a callback before increasing `b`. Cancellation through the callback could end the operation between writes. Before the parent can regain access, establish the invariant, roll back the temporary state or reject the operation. Explicitly track cancellation exits through callbacks. Keep a request for cancellation distinct from taking the exit. For a narrower initial profile, prohibit cancellation exits while an invariant is outstanding.

**Resource case.** [Failed submission](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/053-threads-coroutines-and-local-storage.md#L84-L89) drops the owned input at the sender. [Cleanup](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/063-structure-cleanup.md#L93-L100) and [scheduling](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/070-scheduling-effect-contracts.md#L118-L127) prohibit a blocking destructor in a coroutine. Handing off a file to a native thread only at close time can leave a coroutine responsible for closing it when submission fails. Consider establishing a native owner and reserving cleanup capacity before lending the resource. Test a full queue, cancellation and close failure with exactly one release attempt.

### 3.11. Does a package version include the wording of requirements?

[ADR-075](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/075-content-addressed-binding-versions.md#L25-L38) includes selected verbatim request text in `VersionHash`. [ADR-078](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/078-function-descriptions-and-caller-derivations.md#L98-L122) excludes descriptive links and derivations. Correcting a typo in a selected request can change the dependency selector while compatible provider upgrades can preserve it. This is a policy choice.

| Interpretation | Benefit | Cost |
|---|---|---|
| Keep the accepted selection, including chosen request texts | A published version commits to the wording under review | Editorial changes can require a new dependency selection |
| Separate the approved requirement revision from the program selector | Preserve software dependency pins across editorial edits | Reviewers must check both identities and their association |

The review favors the second option if the primary purpose is dependency selection. Keep the existing policy pending a separate decision. With either option, preserve exact provenance, restrict private material and recheck alignment when wording changes. An old proof of an unchanged contract cannot establish that the revised business requirement is represented accurately.

### 3.12 and 4.4. Which profile does a tool actually support?

The historical [register](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/ARCHITECTURE-DECISIONS.md#L49-L52) skipped accepted [ADR-062](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/062-package-private-static-variables.md#L1-L7). The [storage ADR](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/030-per-table-package-dumps.md#L80-L83) and [RFC](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/RFC.md#L1666) described v15 as required while the [code](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/library/record.rs#L365-L395) handled v15, v16 and v17 under [specific conditions](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/library/spg.rs#L241-L270). The v17 [imports table](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/src/library/record.rs#L616-L619) has `import_hash, provider`. The [new unified design](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/adr/073-unified-imports-and-foreign-calling-conventions.md#L18-L26) uses `library, type, version`. Checking only for a table named `imports` would misclassify that implementation.

**Requested follow-up.** Align ADRs, RFC and register. Check their consistency in CI, including the [native digest inputs](../draft/adr/040-native-primitive-contracts.md) discussed in 3.4. Keep the v3 identifier for the existing runtime recipes and distinguish their input lists for historical replay. A mechanical comparison can detect missing entries, status mismatches and specified discrepancies. A semantic review remains necessary.

**Further recommendation.** Maintain a matrix by language edition, repository format and target. Record reading, writing, migration, verification and compilation separately, with evidence for each supported combination. A generated register reduces duplicated edits. A checked manual register also works if CI rejects drift.

## 4. Reproducing the two bounded checks

At the reviewed revision, run the following Python 3 snippet (checked with Python 3.12.16) from the repository root. It uses the checked-in stdlib index for the real-file check. The other sizes follow from the encoding formula. The example hashes differ by JSON escaping only. These calculations supply no throughput measurement.

```python
from hashlib import sha256
import json
from pathlib import Path

raw = Path("draft/packages/stdlib/functions.index.json").read_bytes()
index = json.loads(raw)
assert len(index) == 53 and all(len(key) == 64 for key in index)
assert len(raw) == 2 + sum(68 + len(str(v)) for v in index.values()) == 3850
for n, expected in [(224067, 16777248), (1000000, 75722223)]:
    lower = 2 + sum(68 + len(str(8 + 40 * i)) for i in range(n))
    assert lower == expected
    print(n, lower, 40 * n)

a = rb'["example.Greeting",{"kind":"literal","type":"Utf8","value":"A\nB"}]'
b = a.replace(rb'\n', rb'\u000a')
assert json.loads(a) == json.loads(b)
for value in (a, b):
    print(sha256(b"llmlang-constant/v1\0" + value).hexdigest()[:12])
```

## 5. Agent evaluation

The [research plan](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/PLAN.md#L691-L701) identifies a controlled usability study. Begin a small pilot during dependency work so observations can improve tool behavior and instructions. The [agent evaluation protocol and task catalogue](../agent-test-tasks/README.md) develop this recommendation.

Compare semantic MCP operations and text editing under matched models, reasoning settings and budgets. Include Rust, C++ and Go where the task admits comparable solutions. Separate language effects from tool effects. Use common independent acceptance criteria for function reuse, dependency changes and contract repair. Record the actions and diagnostics needed to explain failures and retest proposed improvements on unseen variants.

The primary metric is total cost of all attempts, including failed attempts, divided by independently accepted changes. Report zero successes separately when that denominator is zero. Track success rate, repair iterations, token use, verification time, proof reuse and edits outside the task. Weakening requirements or disabling checks disqualifies a solution.

## 6. Recommended integration sequence

1. Stabilize the relevant identity and encoding rules. Check two independent encoders against the same vectors. Recover from declared inputs with an empty local store under the single active version rule.
2. Exercise an MCP upgrade through verification, acceptance and build on all claimed targets. Use [Calculator](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/examples/0003-calculator/README.md#L29-L44) and the [stdlib manifest](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/draft/packages/stdlib/manifest.json#L1) as migration inputs. Preserve the old-to-new identity map, observable output and failure behavior. Explain each reused or recomputed proof. An incompatible precondition must identify the caller and leave the accepted state intact. Begin the agent pilot in parallel.
3. Use [P01 range copying](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/plan-dafny.md#L218) and [LEAN-00](https://github.com/aivibeflow/LLMLang/blob/d4eddce2fbf993f24168458ffc39730c911d203b/plan-lean.md#L75-L91) to connect source meaning to one artifact. Test zero length, bounds, preservation outside the copied range and an off-by-one write. Report source proof, execution tests and machine-code proof independently.
4. Qualify large indexes, a second ABI and cancellation paths before claiming those capabilities. Expand processor extensions, scheduling and I/O profiles as their shared checks mature.

The next milestone should let an agent change a dependency and independently demonstrate exactly what changed, why it is admissible and which checks had to run again.
