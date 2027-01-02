# RT-20 — Exact native caller split across a runtime guard

**Study** `verified-caller-migration`, criterion `c3`. **LLMLang baseline** `b0ae39a1fa128ba60835521341728a0e5a5d2086`. **Disposition** Exact native evidence for one exhaustible guarded-caller split. General dynamic targets and production Change Impact Plan enforcement remain open.

[PLAN §7.7](../../../PLAN.md#77-llm-patch-planning-caller-migration-hash-propagation-and-verified-commit-rt-20) asks how a caller migration propagates contract and implementation identities and which observed outputs require new execution evidence. Earlier research exercises a native C caller split and a separate Toolchain exact call graph. This experiment changes one guarded source call through the ordinary Toolchain while retaining another public export on the earlier exact implementation. It independently reconstructs the identities and verifies the accepted behavior after clean normal import. [Preregistered scope](GUARDED-CALLER-SPLIT-01/scope.md) · [Earlier caller propagation](RT-20-NATIVE-CALLER-PROPAGATION-2026-11-25.md) · [Guarded source routes](../../semantic-representation/RT-06/RT-06-SERVER-CALL-REPLAY.md)

## Fixture and exact obligations

The baseline package has two C exports, `migrate` and `preserve`, sharing one exact caller. Its Boolean input chooses a literal provider returning 3 when true and a provider returning 7 when false. The edited workspace adds a provider returning 4 with its own exact provided Contract and adds the distinct required interval [3, 4]. It adds a new caller version that changes only the true branch to the exact new provider and required Contract. Only the `migrate` binding selects this caller. The `preserve` binding and both prior provider records remain exact. Both callers retain the same provided result interval [0, 10].

~~~mermaid
flowchart LR
    M1["Baseline migrate and preserve exports"] --> C1["Original exact caller"]
    P2["Edited preserve export"] --> C1
    M2["Edited migrate export"] --> C2["New exact caller"]
    C1 -->|True, requires result 3| L1["Old provider returns 3"]
    C2 -->|True, requires range 3 to 4| L2["New provider returns 4"]
    C1 -->|False, exact right contract| R["Unchanged provider returns 7"]
    C2 -->|False, exact right contract| R
~~~

These are two runtime guard outcomes over exact direct call sites. Each caller, callee and required-Contract tuple corresponds to a distinct parsed source site in this fixture. The checker independently encodes the original and edited signatures, rule content, contract envelopes and implementation inputs. It reconstructs each native compatibility context from the exact caller and callee provided Contracts, package language, registry identity and declared dependencies, then checks the ordinary obligation digest. It reads the actual run records and verifies exact obligation correspondence, the recorded `VERIFIED` status, and the run identity. These are evidence bindings to the maintained verifier. Independent functional observation calls both exports for both inputs after fresh import. [Exact pin rules](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) · [Implementation identity](../../../draft/src/server/changes.rs#L401)

| View | Implementation rows | Contract identities | Exact call obligations | C return on true / false |
| --- | ---: | ---: | ---: | --- |
| Baseline | 3 | 3 | 2 | migrate 3 / 7, preserve 3 / 7 |
| Edited | 5 | 5 | 4 | migrate 4 / 7, preserve 3 / 7 |

The edited package retains both old obligation subjects and adds the two for the new caller. The unchanged right callee and required Contract still produce a new obligation subject for its occurrence in the new caller. Conversely, the preserved caller's exact obligation subjects can remain addressable with the old left and right providers. The runner finds a verified record for all two baseline and all four edited subjects. A deliberately stale expected binding returns a conflict and the workspace view remains identical. The two freshly imported packages report the exact original snapshot and their independent direct-edge inventories. Each build produces an actual C shared library and header. All eight calls from separate observer processes agree with the declared arithmetic.

## Observed workflow and remaining criterion

The [ledger](GUARDED-CALLER-SPLIT-01/evidence.json) ties each controlled output to its observed ordinary action and prerequisite. The provider change introduces the one new implementation and the two Contract rows. The caller edit introduces the one new implementation and selects it only for the chosen export. The verification action records the two new compatibility subjects, and the exact published package contains them. Clean catalog import reconstructs the recorded identities before native build and execution. The stale request is recorded as a refused action with an unchanged revision. The phase order is an independent research observation. This is not a Toolchain-issued complete Change Impact Plan or execution authority record.

This advances criterion `c3` for closed runtime branch selection of exact direct callees. It leaves arbitrary indirect targets, separately authorized execution receipts and production enforcement of complete action and dependency prerequisites open. The accepted checked callback source form is still unimplemented at the pinned baseline. The complete CIP-to-Git workflow belongs to criterion `c4`, which this ordinary package commit does not exercise. [Checked callback form](../../../draft/adr/077-checked-callback-contract-syntax.md) · [Current publication boundary](RT-20-CIP-ACTION-REVIEW-AND-PUBLICATION-BOUNDARY.md)

## Reproduce

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5, .NET 8.0.419 and Z3 4.13.3. The runner checks the exact prepared server image from `fdf47ad8a698af20c11f6d75985d2b29e3d74c6a` and checks that its server, library and Cargo lock Git identities match this baseline. Use the same verifier environment as the [ordinary clean workflow](../../language-design/RT-01/RT-01-CLEAN-WORKFLOW-AND-ROLLBACK.md). Exact time-dependent verification-run digests are recomputed against live publication. They are excluded from the stable summary after checking. Hash seeds 37 and 91 reproduce the summary byte for byte. The diagram was checked against the actual graph and runtime observations. Hosted rendering was unverified. [Runner](GUARDED-CALLER-SPLIT-01/run.py)

~~~sh
study=research/toolchain-and-collaboration/RT-20/GUARDED-CALLER-SPLIT-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" "$LLMLANG_SERVER" > /tmp/rt20-guarded-split.json
cmp "$study/evidence.json" /tmp/rt20-guarded-split.json
~~~
