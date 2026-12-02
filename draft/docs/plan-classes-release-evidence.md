# plan-classes release evidence

This document records the release evidence for the [plan-classes
implementation](../../plan-classes.md) — the C11 stage: production examples,
structure ABI checks, CI, and the proof-coverage summary. It distinguishes
measured results (gate runs on named revisions and toolchains) from proposed
or documented behavior. ADR-054 remains Proposed; nothing here changes a
decision's status.

## Scope

The evidence covers the artifact program of the plan: an independently
authored package that follows the normal server path with structures,
explicit receivers, observed invariant boundaries, ordered parent subobjects,
and conforming dynamic calls — plus the ported
[0010-balance-transfer](../examples/0010-balance-transfer/README.md) example
and the release checks that gate publication, import, and build.

## Target, edition, toolchain

| Item | Value |
| --- | --- |
| Build target | `linux-x86_64` (`arch = "x86_64", os = "linux"`), the only supported native target |
| Language edition | `1.5.8.0.0` (structure edition, SPG tables `llmlang.spg.tables.v11`); scalar packages stay on `1.5.7.0.0` / v10 |
| Rust (server, package compiler) | rustc 1.95.0 for development; CI pins 1.85.1 (`rust-version = "1.85"`) |
| Verifier | Boogie 3.5.8.0 with the Z3 4.8.12 CLI (development and CI; the workflows install the Ubuntu `z3` package). Boogie 3.5.5 rejects the U64 input-domain probe of the ported package, and Z3 CLIs newer than 4.8.12 return spurious write-boundary transition models under Boogie 3.5.8, so both pins are load-bearing |
| Floating-point prover | `z3-solver` (Python) 5.4.1.0 — the same version in development and CI |
| C compiler for ABI checks | gcc 13.3.0 (Ubuntu 24.04) |
| Process-case runner | Python 3.12 with the hex-argument case runner |
| Exact gates | `cargo test --locked --manifest-path draft/build/library/Cargo.toml`; `cargo test --locked --manifest-path draft/build/server/Cargo.toml`; `cargo build --locked --manifest-path draft/build/server/Cargo.toml`; `python3 -B draft/build/server/tests/mcp_e2e.py draft/build/server/target/debug/llmlang-server`; the same for `native_build_e2e.py` and `mcp_daemon_e2e.py` |

The end-to-end gates run the bundled Python MCP client against the server
built from the same checkout, with `BOOGIE`, `Z3`, and `RUSTC` on `PATH` and
`DOTNET_ROOT` set for Boogie.

## Evidence flow

```mermaid
flowchart LR
    A["Author: release package + ported 0010 through MCP"] --> V["Verify: scalar, state, floating contours"]
    V -->|counterexample| X["REJECTED: resolved state evidence"]
    V -->|unsupported| U["Commit blocked, report names the proof"]
    V -->|verified| C["Commit: package + proof cache"]
    C --> I["Fresh import: identities recomputed, cache reused"]
    I --> B["Build linux-x86_64: package contents intact"]
    B --> E["Execute: process cases + task scenarios"]
    B --> K["C client: independent gcc layout check"]
```

Caption: every release claim in this document is fixated by one of the six
gates; the release-evidence block
([mcp_e2e.py](../build/server/tests/mcp_e2e.py), `check_release_evidence`)
drives the left-to-right path on the consolidated example, and the native
gate replays the build and execution columns for the ported 0010 package.

## Proof coverage

The verifier records one run per discharged obligation in the workspace and
the committed package ([verification_runs.json]). Each report entry carries
an evidence marker: `fresh` (the verifier discharged it in this run) or
`cached:<run reference>` (a prior positive run served it). The evidence
policy is fail-closed: only positive outcomes are cached, invalidation
follows obligation identities (a changed footprint, provider, or rule makes
the stale evidence ineligible), and an unknown proof, a timeout, or an
unsupported required obligation blocks publication.

### Ported 0010-balance-transfer

| Contour | Obligations | Evidence at import |
| --- | --- | --- |
| Scalar (function contracts) | 4 body-conformance rows over `classify`, `apply`, `step`, `reconcile` | 8 report checks, all `verified`; the committed runs serve `cached:` markers on re-verify |
| State (structure contract) | 1 `state_contract` row for `Account.publish` (invariant at the operation exit) | 1 state check, `verified`; the compatibility probe reports `compatible` with a model |
| Floating | none (no floating-point surface) | — |
| Process cases | 14 cases (all task scenarios) | `PASSED` under `run_process_cases: true`; overall `PARTIALLY_VERIFIED_AND_TESTED` |

Conservation is stated over mathematical integers in the scalar contour
(`result + (source - amount) == source + destination` and the reconciliation
equalities); the state contour proves the structure invariant for every write
that reaches `Account.publish`. The committed package ships the proof cache:
a fresh import re-verifies with `cached:` markers instead of re-running
Boogie.

### Consolidated release example

The release-evidence block authors a package combining all five behaviors.
Its first verify runs every contour fresh: 4 `public_refinement` checks (one
per protocol provider, each proving its provided contract refines the slot
contract under its own implementation identity), the state checks of the two
mutators (`Pair.stage_upper_first`, `Node.bump_base`) and the factory, and
the static compatibility probe of the two structure contracts. The per-provider
dispatch evidence follows the C10 rule: each reachable exact provider carries
its own call-compatibility obligation scoped by the protocol, slot,
implementation identity, and required slot contract; a provider rebind
invalidates exactly that provider's evidence and leaves the untouched
providers cached (fixated in `check_dynamic_dispatch` and re-checked in the
release block's fresh/cached split).

### Daemon session

The daemon release session
([mcp_daemon_e2e.py](../build/server/tests/mcp_daemon_e2e.py),
`check_release_session`) authors the structure workspace in one client
session, verifies and commits from a second session against the same
in-memory daemon state, and asserts the committed package carries its proof
cache — the long-running-server evidence path for release.

## Structure ABI coverage

| Coverage | Mechanism | Gate |
| --- | --- | --- |
| Simulated | The server derives C-layout records (`representation: "c"`) and reports size, alignment, stride, and field offsets; the comparison against `sizeof`/`_Alignof`/`offsetof` of a separately compiled C fixture fixes the layout rules (internal and trailing padding, nested records). | `check_structure_records` (C03, retained) |
| Actual, layout+values | The release ABI block commits a C-layout package, builds it, and an independently compiled C client — a separate gcc invocation sharing no generated code — re-derives size, alignment, and offsets from its own struct definitions and consumes the field values the LLMLang artifact publishes. | `check_c_abi_client` (C11) |
| Byte-level interchange | Not covered in this slice. The structure edition exposes no raw-byte view of a record, and the structure-edition builtin subset has no raw-byte channel (`builtin.write` takes UTF-8 text; the syscall wrappers live on the scalar edition). Documented as a gap; an ABI adapter design (ADR-054 scope note: opaque handles and adapters) is future work. | — |

Reported separately as required by the plan: simulated and actual coverage
are the first two rows above; the third row is the honest boundary.

## Demonstrations

1. **Verified passing structure contract.** The ported 0010 package's
   `Account` invariant verifies for every writer, and the release example's
   two structure contracts verify with fresh evidence (state contour,
   Boogie/Z3). Gate: `check_release_evidence`, `check_valid_account`.
2. **Rejected violation with resolved state evidence.** Writing the lower
   bound first makes the intermediate reader observe `[3, 0]`; the verifier
   rejects the path with a confirmed witness at the `observation` boundary
   (affected paths, old and new state), and commit returns
   `VerificationFailed`. Gate: `check_release_evidence` (and the C05/C07
   negatives for constructors, mutators, and publications).
3. **Identified unsupported required proof blocking commit.** A contracted
   `&Pair -> Bool` callable whose body carries a form the state contour
   cannot model produces a `state_program` unsupported entry naming the exact
   implementation; commit returns `VerificationFailed` until the callable is
   removed. Gate: `check_release_evidence`.

## Import, build, and artifact guarantees

- **Forged references.** The dump storage is compressed and digest-indexed: a
  tampered structure declaration fails import (dump frame integrity), a
  tampered `package.json` snapshot identity fails the recomputed-identity
  check, and protocol rows are recomputed at import (`protocol_identity` and
  `protocol_implementation_identity` must match the stored keys — fixated by
  the `import_rejects_a_forged_protocol_identity` unit test; a dump-level
  protocol forgery is caught by the same recompute once the frame is rebuilt
  consistently).
- **Package contents intact.** Every native gate build re-reads the package
  directory before and after `build_package` and requires byte equality;
  the release block does the same for the MCP-committed package.
- **Unreachable provider code.** Artifacts retain only the protocol
  implementations the handles can reach and omit the rest
  (`check_dynamic_dispatch`, re-checked in the release block: the built
  artifact's provider set is exactly the four reachable providers).

## CI

[llmlang-structure-classes.yml](../../.github/workflows/llmlang-structure-classes.yml)
runs all six gates on the initial configuration: the library and server test
suites, the server build, and the three end-to-end suites (including the
daemon transport), with Boogie, Z3, and `z3-solver` installed like the
existing scalar and syscalls workflows. The scalar and native package suites
stay green under the same configuration; the syscalls workflow continues to
cover the scalar examples and the upgrade baselines.

## Honest gaps

1. **Optimized package builds.** `build_package` takes only a snapshot and a
   target; the package toolchain has no debug/release switch. The gates
   exercise the single supported build configuration, and the executable
   checks (stripped ELF plus an adjacent debug artifact) are the shipped
   build modes. A release-profile knob is toolchain work outside C11.
2. **Byte-level C interchange.** As reported above: no raw-byte channel on
   the structure edition in this slice; the C client covers layout and
   values, not memory interchange.
3. **Managed-region port of 0010.** The task's full unsigned 64-bit range is
   beyond the managed fixture's bounded domain (the verification arithmetic
   of the C07 slice caps balances well below `2^64`); the atomic
   all-or-nothing variant of the scenario therefore stays demonstrated by the
   C07 managed fixture, while the ported package realizes the task's
   reconcile-then-publish discipline on unbounded-type balances.
4. **Single-native-target evidence.** All execution evidence is
   `linux-x86_64`; no other target is supported by the build backend.
