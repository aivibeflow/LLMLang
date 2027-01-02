# RT-32 — live maintained proof-issuer surface across storage modes

- **Registry:** `spg-lean-translation/c3`. Remains **open**.
- **Baseline:** `90f937cdae2adfe0459ae59a4dedc8f428e28e8d`.
- **Evidence:** New read-only authenticated ordinary server capability observations over all three shipped storage modes, with bound source inspection. No issuer-state trial.

## Question

Does the current maintained ordinary service expose the capability needed to replay stale, rotated or revoked issuer evidence for the same scalar caller used in the [stored issuer](../RT-32-STORED-CALLEE-ISSUER-BOUNDARY.md) and [checker replay](../RT-32-STORED-CALLEE-CHECKER-REPLAY.md) reports? The held subject is the exact call compatibility obligation `d788bb5d7c6c63ffd447b582a0b2dfcdd82e75d0327c96679cc11d97487a12dd`: a no-argument I64 caller with a pinned scalar callee returning 42. Those reports already replay genuine stored run rows while changing checker availability or compare authority states in an offline model. This probe does neither. It asks whether any stock backend configuration actually exposes issuer admission or lifecycle, as a prerequisite to using the same caller.

## Method and results

The [protocol](protocol.json), [source pins](exact-sources.json), and [probe](probe.py) were read back at [90ade2e0](https://github.com/aivibeflow/LLMLang/commit/90ade2e0a066cb57f807665e796798f370d2e2ff) before executing. The build inputs below `draft/` are identical as a Git tree at the exact baseline and the [recent exact offline stock build](../../PROOF-OBLIGATION-BENCHMARK/POB028-DETACHED-FRAME-01/build-inputs.txt): tree `42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea` and binary SHA-256 `9d43db56c7d7cab26b16f5c63183799f74292b3e02b3c7014c6de099c548bc13`. The probe verifies both tree IDs plus the exact blob pairs for the dispatcher, read-only client, history projection, certificate envelope, backend and lockfile.

For each supported store, the harness started a fresh ordinary authenticated loopback service, enumerated the full tool and resource template declarations, and invoked the ordinary read-only `inspect_spg` against the empty catalog. It submitted no proof, issuer operation, package, scalar caller or private input. Python seeds 37 and 91 were separate actual replays, six server sessions in total. Their [complete serialized observation](observation.json), retaining one full schema and three per-mode matching digests, is byte-identical across seed runs, with SHA-256 `63d5bd363d1bbcc7f5ee2b305cd7dd569e94fdcf149fc41b93596e3842965299`.

| Ordinary mode | Tools / resource templates | Valid empty-catalog read | Issuer or Lean receipt admission |
| --- | ---: | --- | --- |
| Memory | 10 / 4 | Yes | No such exposed operation |
| JSON | 10 / 4 | Yes | No such exposed operation |
| SQLite | 10 / 4 | Yes | No such exposed operation |

There is no pagination on the observed tool or template response. `verify_workspace` and `commit_workspace` accept only the two mandatory workspace and expected revision fields plus optional `run_process_cases`. `import_package` accepts only the artifact path. The template for a revision's verification record is an observation resource, not an authority command. The [stock dispatcher](../../../../draft/src/server/main.rs#L248-L266) only dispatches tools in the advertised collection. These observations constrain this maintained service; they do not infer closure from absence, external deployment behavior, or a successful refusal of retired issuer evidence.

## Why existing proof artifacts do not complete c3

- The [call compatibility history projection](../../../../draft/src/server/verification_runs.rs#L510-L561) combines the current precondition and refinement dispositions and records no certificate for that role. Historical scalar run rows remain useful provenance, but do not supply a Lean issuer identity or status transition.
- The [generic certificate envelope](../../../../draft/src/library/verification_certificate.rs#L6-L13) contains a format tag and a payload. Compatibility with that representation is not authority admission. The [ordinary optional checked Alethe route](../../../../draft/src/server/proof_certificates.rs#L15) is selected for [eligible state-construction jobs](../../../../draft/src/server/state_solver.rs#L1273-L1277), not the held scalar caller's Lean proof closure.
- No stale, rotated or revoked issuer evidence was accepted or refused during this experiment and no caller closure was attempted. The missing precondition for a genuine replay is an operative, maintained authority/admission route for the exact role, with authoritative active/stale/rotated/revoked states and a current-evidence check for every exact callee obligation. Only then can the original caller be held fixed while a positive closure and incomplete/retired-evidence conditional states are independently checked. Repeating historical run readback or changing solver availability again would not test it.

## Reproduce

Use the [exact built server](../../PROOF-OBLIGATION-BENCHMARK/POB028-DETACHED-FRAME-01/REPORT.md), CPython 3.12.16 on Linux x86-64, and a checkout where both exact source revisions are available. Carry out this read-only replay without adding issuer or proof settings.

~~~sh
study=research/formal-verification/RT-32/MAINTAINED-ISSUER-SURFACE-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/probe.py" "$PWD" "$LLMLANG_SERVER" \
    | cmp "$study/observation.json" - || exit 1
done
~~~

No implementation, policy, shared registry or other workstream changes are proposed.
