# ADR-073/074/075 implementation design — canonical semantic AST

Status: implementation working specification, not a new accepted ADR. Baseline: 094c1791e5078e0f86a51a10e811601ff24a96e0. Normative decisions: [073](073-unified-imports-and-foreign-calling-conventions.md), [074](074-bodyhash-and-duplicate-discovery.md), [075](075-content-addressed-binding-versions.md), [020](020-immutable-objects-and-implhash-calls.md), [050](050-function-target-scopes.md), [061](061-exact-package-dependency-versions.md). Historical profiles are unchanged.

## Frontend inventory and reuse (004)

| Component | Existing responsibility | Canonicalization seam |
|---|---|---|
| server/scalar_source.rs | syn braced blocks; lower, proof_body, compile; scalar IR and direct call pins | project resolved scalar statements/expressions; remove names only after lexical resolution |
| server/native.rs | prepared_body, source_calls, interface_call, direct_pin, native target checks, lowering | reuse resolved call sites, not flattened textual names as identity |
| server/native_methods.rs | receiver/type resolution, lexical scopes, method lowering | preserve resolved receiver and evaluation order; reuse scope information |
| server/native_record.rs, native_constant.rs | exact record and constant resolution | preserve exact semantic hashes and field identity |
| library/signature.rs | parsed typed signatures, authored named type resolution | reuse validated exact type representation; parameter position is binding identity |
| server/changes.rs | authoring, identity computation, selection, local references | construct candidate semantic body after resolution and before new identity |
| library/graph.rs | typed rows, exact pins, admission | extract semantic references and validate membership |
| server/contract_frontend.rs, boogie_lower.rs, state_verification.rs | separate contract parsing and proof lowering | consume canonical program semantics, do not treat contract parser as body parser |

The production native path uses syn::Block and visitors; the scalar path uses structured JSON IR. Neither is already a complete canonical semantic AST. No second source parser is required. Existing native interface_call allows unqualified matches and flattens dots; preserve historical behavior, use explicit import-slot resolution in the new profile.

## Canonical representation (005, 008–010)

A closed versioned AST must distinguish ordered statements/expressions, exact types and binding references from source syntax. Initial executable subset is deliberately limited; no opaque JSON fallback. A node not represented and admitted by the new schema is unsupported, not silently erased. The following is the coverage contract for the complete implementation, not a claim that all nodes are implemented.

| Family | Required preserved information |
|---|---|
| literals and constants | exact type, canonical integer/float bits or other language-defined value, exact constant identity |
| local and parameter | lexical binding identity, declared/resolved type, mutability, pattern, lifetime and capture mode |
| arithmetic/conversion | exact operator, operand/result types, overflow and rounding semantics, evaluation order |
| aggregate/field/index | exact type and field identity, bounds, ordered initialization, layout-sensitive semantics |
| control | block scope, branch ordering, short circuit, loop, break/continue target, match patterns, return, error propagation |
| calls | exact direct ImplHash or required external interface/contract/signature, ordered arguments, callable kind, indirect targets |
| ownership | move, copy, shared/exclusive borrow, reborrow, drop, cleanup, resource transfer |
| effects | state access, unsafe and intrinsic operations, atomic ordering, concurrency, suspension, callbacks |
| foreign | exact library/type, symbol, callingConvention; not artifact or selected ABI |
| proof/lifecycle | semantically significant proof references, initialization/destruction and cleanup edges |

Parameter bindings use ordered signature positions. Local IDs are monotonically assigned in deterministic lexical traversal, initializer before declaration. A lexical environment stack maps source names to IDs; innermost matching binding wins. Exiting scope removes its bindings; never recycle IDs within a function. Captures must preserve the identity of the outer binding and mode; closures and pattern binding need their own validated traversal before admission. Source spelling and spans are diagnostic metadata only. Branch bodies are ordered, not sets. Never reorder operands or infer equivalence. Types are validated using the existing edition registry and exact type pins. Do not equate name normalization with changing historical FunctionSignatureHash rules.

## External references (006–007)

Canonical package call record: exact package slot, stable qualified interface name, required InterfaceHash, RequiredContractHash and FunctionSignatureHash. These are semantic inputs. Provider VersionHash, Snapshot ID, candidate interface revision and selected ImplHash are resolved separately in receipts; they are not fields in the canonical package call. Exact direct calls retain ImplHash and required contract hash and never resolve by name. Internal and intrinsic references are distinct.

For authored paths, split both dot and double-colon separators into nonempty segments (single colon invalid); compare segments with explicit candidate package names and exact qualified interface names supplied by the caller's authorized catalog. A candidate is valid only when the package name is a declared exact native_package slot and a proper segment prefix of the full qualified interface name. Require one unique (slot, interface name) pair, not longest-prefix guessing; zero and multiple matches are errors. No aliases, no implicit latest selection. The helper is a name-resolution primitive, not a replacement for catalog authorization, edition validation or exact snapshot resolution. Existing source dialect may need an adapter for dotted authored names; do not extend historical grammar implicitly.

## SIMD and register assembly family (005)

The fixed-width SIMD and register assembly surface of [ADR-049](049-simd-through-builtin.md) projects into the canonical AST as one closed family. The vector type surface admits exactly `Vector<U8,16>`, `Vector<I16,8>` and `Vector<I32,4>` (wire spelling without spaces between the type arguments; the single-payload `Vector<U8>` owner spelling stays a distinct surface), and the `ReadBlock<T,N>`/`WriteBlock<T,N>` parameter surfaces are the shared and exclusive borrow roles over the matching `[T; N]` array — the roles ride the operation nodes, not the type. The expression nodes are: the block operations `simd_load` (copies one shared array block into a vector), `simd_add_sat` (byte and word shapes only), `simd_store` (writes one whole block through its exclusive destination and returns no data), the conversions `vector_from_array`/`vector_to_array`, the `cpu_supports` query over the seven case-sensitive feature literals, and the register insertions `asm_xmm_u64` (`pxor`, `extrq`), `asm_xmm_v128` (`paddb`, `paddusb`, `pshufb`, `paddw`, `paddsw`, `paddd`, `pmulld`, `unpcklpd`, `unpckhpd`, `addpd`, `haddpd` — the template selects the vector shape) and `asm_reg_u32` (`crc32`). Every node keeps its literal template or feature in identity; operand order is identity; typed operands must match the template's or surface's shape and everything outside the closed lists — instructions, shapes, lengths, generic vectors, non-literal arguments — fails closed. Platform premises (the SSE2 baseline, the feature guards for `EXTRQ`, `PSHUFB`, `PMULLD`, `CRC32` and `HADDPD`) stay in the verification context exactly like the primitive-call precedent and never enter the node.

```mermaid
flowchart LR
    subgraph source["Source dialect (SIMD edition)"]
        B["libm::simd_load / simd_add_sat / simd_store<br/>(closed spelling list)"]
        A["asm_xmm_u64 / asm_xmm_v128 / asm_reg_u32<br/>cpu_supports / vector_from_array / vector_to_array"]
    end
    subgraph ast["Canonical AST nodes (typed, closed lists)"]
        V["BodyType::Vector<br/>U8,16 | I16,8 | I32,4"]
        S["simd_load / simd_add_sat / simd_store<br/>borrow role rides the node kind"]
        C["vector_from_array / vector_to_array<br/>cpu_supports (literal feature)"]
        R["asm_xmm_u64 / asm_xmm_v128 / asm_reg_u32<br/>(literal template in identity)"]
    end
    P["Platform premises:<br/>feature guards, SSE2 baseline<br/>stays in the verification context"]
    B --> S
    A --> C
    A --> R
    V --> S
    V --> R
    S -.->|outside identity| P
    R -.->|outside identity| P
```

The callable-source adapter (server/callable_source.rs) admits the SIMD edition beside the callable-effects one, projects the closed call forms above, and keeps the callable-boundary forms (awaits, callback calls, closures, direct pins, the trap boundary) callable-effects-only. The independent float oracle has no SIMD models in this increment: the nodes fail closed under their wire spellings, and SIMD verification stays outside the 018 fragment.


## Audit of existing primitives (003)

- unified_imports.rs: exact composite keys, published pins, strict round-trip and linkage matrix implemented; reachability is caller-supplied; migration takes caller-supplied evidence. No production authorization or resolution.
- record.rs/spg.proto: separate canonical flat codec; re-encoding rejects unknown/duplicate fields. Historical wire unchanged.
- semantic_identity.rs: domain separated hashes and collision checks exist, but body_hash accepts arbitrary JSON objects/arrays and FunctionIndex assumes admitted visible rows. Do not use for production admission before strict AST validation.
- selected_manifest.rs: deterministic collections and pin exclusion exist; Value fields allow arbitrary nested payloads, and membership is not verified. pinned_selection_hash is not Snapshot ID.
- Tests must run on actual HEAD; existing source tests are not proof of success. Full production coverage, type admission, strict codec and historical regression are outstanding.

## Implementation ordering and gates

001–003 baseline/audit and CI; 004–006 specification and frontend/reference mapping; 007 path resolution; 008 typed AST; 009 conversion using existing frontend; 010 lexical binding normalization. Later 011–018 complete semantic coverage and vectors, 019–039 publication/profile and graph integration, 040–055 dependency/ABI resolution, 056–090 publication and verification gate, 091–106 index/MCP, 107–128 migration/bootstrap, 129–147 integration, audit and review. A partial subset must not be enabled as a production wire profile. Completion requires each original acceptance criterion in the root plan; no new accepted language semantics are introduced here.
