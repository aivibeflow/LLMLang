# ADR-017 — Default object format for agent interaction through MCP

- **Status** — Accepted
- **Accepted** — 2026-11-23
- **Date** — 2026-11-23
- **Decision owners** — LLMLang project
- **Related research** — [RT-19 — Toolchain Server and Semantic Development API](../../research/toolchain-and-collaboration/RT-19/RT-19-TOOLCHAIN-SERVER-AND-SEMANTIC-DEVELOPMENT-API.md)
- **Scope** — The representation of semantic objects exchanged with agents over MCP.

## Context

LLMLang agents interact with the Semantic Program Graph (SPG) through the Toolchain API exposed by MCP. The API must provide a predictable textual representation that agents can generate, inspect, and modify, and that Toolchain implementations can parse consistently.

## Decision

**JSON is the default format for representing SPG objects exchanged with agents through MCP.**

The following rules apply:

1. Each independently addressable SPG graph object is represented as one JSON value/serialization element. Nested structures belonging to that object remain nested within that value.
2. References between independently addressable graph objects are represented using their SPG IDs, not by embedding duplicate object definitions or introducing a second in-document graph-reference mechanism.
3. MCP-facing Tools and Resources that expose or accept SPG object representations use JSON by default.
4. Support for other textual formats is permitted when justified by a concrete interoperability or implementation need, but such support is not a priority and must not fragment the default agent workflow.
5. An alternative format must preserve the same SPG semantics and must not create a separate semantic model.

## Consequences

- Agents can use the widely supported JSON ecosystem as the default representation for SPG objects.
- Rust, Go, and C++ clients can use mature JSON libraries without requiring Ion-specific support.
- The Toolchain must define and validate the JSON schemas for each exposed object/operation.
- The project should avoid introducing alternative formats without a demonstrated need and cross-language conformance tests.
