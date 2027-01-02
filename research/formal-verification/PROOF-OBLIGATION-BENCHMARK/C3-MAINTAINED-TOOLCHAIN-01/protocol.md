# C3-MAINTAINED-TOOLCHAIN-01 preregistration

**Study:** `contract-corpus-routing/c3`  
**Criterion:** Compare generated obligations and chosen backend routes with independently specified expectations for the benchmark cases.  
**Baseline:** Maintained `main` at `153976c60f209f761da543f3a8b7e3e3760287f9`.  
**Decision status:** Exploratory under ADR-082 and ADR-083.

Can a clean build of the maintained server generate and actually check the three outstanding assertions through the ordinary Toolchain entry point? The prior archive finding at `21b170c6e80e0a70e34e486adcee0990559fdbc4` is background. This protocol collects only fresh build and exact-profile observations.

## Frozen profiles and independent expectations

The paths below are relative to the benchmark directory at the baseline. Git fixes their complete contents. Reuse the indicated authoring helpers and frozen contract/body inputs. No new body or policy is part of this trial.

| Required obligation | Exact input and control | Independent expectation |
| --- | --- | --- |
| POB-006 O1, multi-owner scoped cleanup | `cases/POB-006.json`, `POB006-NATIVE-OWNERS-01/bodies.json`, and `POB006-ORDERED-PROCESS-01/{bodies.json,check.py,observer.c}`. Author the reference and deferred cases with the same strict reference claim using `author`. Retain the deferred body that moves its newest owner beyond the inner marker. | For each count 0–3 and each failure flag, hand-enumerate the acquired IDs. Each must have one later release before the inner marker. The reference meets this on 8/8 inputs. The deferred body misses the newest release on the three nonempty failures and meets 5/8. Release order between otherwise valid owners is outside O1. |
| POB-025 O1, computed index in bounds | `cases/POB-025.json` and `POB-025-TYPED-INDEX-WITNESSES-01/{bodies.json,check.py}`. Use `author_direct` with the explicit typed contract for the reference, decrement-from-end alternative and guarded shift. | Use position-valued slices of length 0–3 and requests −1 through 3. The six admitted pairs satisfy `0 <= i < n`. Both positive bodies keep the selected index in bounds on all six. The guarded shift chooses `i+1`, out of bounds on the three last positions. The physical load guard cannot discharge this computed-index obligation. |
| POB-025 O2, exact selected element | Same three exact typed candidates and contracts as O1. The return encodes the slot and byte. | Compare with `256*i + bytes[i]` evaluated directly from each of the six admitted slice/request pairs. Both positives match on 6/6. The shift selects the wrong slot and byte on three interior requests and returns −2 on three last positions. The generated result relation must identify the O1 dependency. |

## Procedure and decision rule

1. Confirm this protocol is reachable on the isolated remote research branch before running the build or probes. Build the baseline with the maintained CI recipe, `cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml`, in a fresh target directory. Record compiler, platform, dependencies, lock and binary identity. Repeat in a second fresh target directory at the same absolute target path if the first build succeeds, and compare binary digests.
2. Run the built daemon on loopback with isolated state and the existing MCP client. Read back body and contract identities, call ordinary `verify_workspace`, and record publication disposition via `commit_workspace` where the verification report permits the original gate to be tested. Leave the POB-006 process cases pending when the formal roles are absent. Starting the native process witnesses would answer a separate question already covered by the earlier study.
3. Retain the raw relevant role rows, their subject and contract identities, exact backend requests if emitted, and the returned dispositions. Scope observations to POB-006 reference and deferred and POB-025 reference, alternative and shifted. No scan, substitute contract, detached model, historical evidence replay or neighboring profile is a substitute.
4. The positive bodies must generate and pass role-specific obligations and the matched changed bodies must reach and fail the corresponding check. If no assertion is emitted, report the ordinary availability outcome and identify the first implementation prerequisite in the baseline. Pending process cases or a generic refusal do not count as checked negative controls. Incorrect body/contract identity, an unbound assertion or coincidentally correct results without the required generated roles falsify a claim of support. When unsupported, stop that profile at the gate and leave the criterion open.

**Budget:** Two clean locked builds with up to 15 minutes each, one fresh ordinary authoring/verification pass per exact candidate and, when applicable, one publication probe per candidate. An infrastructure failure before a completed observation can be corrected and retried once with the same input. Record failures. The finite oracle has 8 ownership and 20 typed index inputs per candidate (14 index inputs outside the contract). Compare both verdict direction and subject identity. No production, registry or existing draft edits.
