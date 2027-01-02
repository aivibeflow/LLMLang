# Explicit caller revisions on recovered split and merge histories

**Study** `snapshot-mapping-recovery/c2` · **Experiment** `AUTHORED-STRUCTURAL-CALLERS-01`

**Baseline** `3d06989f8f86a5c6d9a2451547894b5357827a27`

**Status** Partial

**Evidence** Ordinary executable workflow · **Outcome** Bounded positive result with unavailable native observation · **Updated** 2026-12-20.

## Problem, prior art and alternatives

The prior ordinary structural replay kept caller pins when selected providers split or merged. Changing the target while keeping an incompatible required contract failed verification. This study asks whether the ordinary APIs can publish separately authored caller revisions with explicit new required and public contracts, and recover those exact decisions from Git with the old callers still available. A caller pin is the tuple of caller implementation, selected callee implementation and caller-required contract. The prior replay tested retention and the failed automatic pin replacement. This follow-up tests explicit authoring. [Prior ordinary structural histories](RT-24-ORDINARY-STRUCTURAL-HISTORIES.md) · [Original preregistration](AUTHORED-STRUCTURAL-CALLERS-01/protocol.json)

## Scope and method

For each of the two same structural histories, start from the pinned ordinary producer's exact newly authored endpoints and append one verified publication. The split retains the old caller of the provider returning 42 and adds two public callers requiring 43 and 44 respectively. The merge retains the two callers of the providers returning 43 and 44 and adds two independently authored callers requiring 45 from the joined provider. The two new merge bodies use a direct return and a local binding before return to produce distinct caller identities. Each new public interface advertises the exact result contract required by that caller. The structural provider selections remain the same through the appended publication.

~~~mermaid
flowchart LR
    A["Ordinary structural parent"] --> B["Ordinary split or merge"]
    B --> C["Add explicit caller bindings and result contracts"]
    C --> D["Verify and publish package"]
    B --> E["Try old required contract with new target"]
    E --> F["Provider guarantee refused"]
    D --> G["Commit package bytes and external mapping to Git"]
    G --> H["Retire producer catalog"]
    H --> I["Import exact tree into fresh catalog"]
    I --> J["Compare old and new pins with stored obligations"]
~~~

Git stores the selected package and a fixture decision record. The ordinary verifier authorizes the package at publication within this fixture's scope. Recovery imports each selected package from its actual Git blobs and independently joins the returned SPG with the external decision record.

## Completion criteria and observed results

| Check in the registered scope | Observed result per seed | Independent check or residual |
| --- | --- | --- |
| Publish explicit revisions with matching caller, callee, required contract and public binding | Four new callers and three retained caller pins across the two appended packages | Exact canonical caller body, callee literal, public contract and stored `VERIFIED` call-compatibility obligation agree in each case. |
| Refuse old incompatible requirements and separately refuse weakening the unchanged strict public interface | Four provider-guarantee refusals while keeping the old required contracts. A separate attempt with the revised internal requirement for 43 remained incompatible with the old public promise of 42. | Record exact contract and implementation hashes from normal verification diagnostics. The ordinary boundary remains strict even when the revised call requirement is satisfied by its own selected callee. |
| Recover both original endpoint pairs and their appended state with exact Git and ordinary SPG joins | Six independent imports and 282 payload blob comparisons. Six exact mapping joins agree and all 30 crossed pairs differ. | Git object, checkout bytes, exported SPG, ordinary inspection and sidecar identity are joined. The crossed disagreements are an independent external oracle result. |
| Execute all seven pinned callers through normal C exports at O0 and O3 | No native execution. Both exact legacy parent packages refuse an authored C declaration. Both selected successor packages refuse both ordinary build kinds at both optimization settings, eight build refusals total. | The declaration fails without advancing its workspace revision. The hosted default path requires an ADR-032 `main` signature. The shared path finds no selected C exports. |

### Negative results and unavailable observation

The revised caller requirement and exported provided contract independently reduce to the same bounded scalar literal. The alternative check reads both bodies and the public and required contracts directly from the exact exported SPG. It compares the result against the ordinary call graph and stored call-check data. These are seven observations of scalar source, pinned contracts and retained checks. Native execution was unavailable. The amendment was recorded after the first unsupported C declaration and before the completed publication and cold-import matrix, preserving the original native check. [Observer amendment](AUTHORED-STRUCTURAL-CALLERS-01/observer-amendment.json)

The producer publishes `VERIFIED` before Git recording. Each fresh `import_package` reports `unchecked`. Cold inspection recovers the retained checked records from the selected snapshot, so the import status describes the current operation. The experiment uses the same historical edition, `0.1.0.0.0`. Ordinary cross-edition dependencies additionally require a matching edition apart from the registered archived system-package route in the reviewed implementation. A modern C adapter would require a different admitted route. [Producer edition](../../../draft/build/server/tests/mcp_e2e.py#L232) · [C export edition check](../../../draft/src/library/c_abi.rs#L517) · [Dependency edition check](../../../draft/src/server/lib.rs#L628) · [Hosted main check](../../../draft/src/server/native/hosted_main.rs#L14)

## Evidence classification and limitation

The new caller admissions, strict public refusal and local recovery checks are observations from ordinary tooling. The independent scalar oracle covers only no-argument integer functions with a single pinned call and an equality result requirement. Each cross-seed run uses separately published physical snapshots. Their Git IDs and four per-generation payload digests differ. The comparator reports the exact differences for `package.json` and the three `verification_runs` representations, and separately requires equality of all seven semantic call/contract outcomes. Within each run every selected commit, payload, snapshot and caller identity joins exactly. [Seed 37](AUTHORED-STRUCTURAL-CALLERS-01/replay-37.json) · [Seed 91](AUTHORED-STRUCTURAL-CALLERS-01/replay-91.json) · [Evidence summary](AUTHORED-STRUCTURAL-CALLERS-01/evidence.json)

## Decision boundary and traceability

The results let a lineage policy distinguish retained callers from authored new callers after these particular structural transitions. The sidecar and per-package verification provide a bounded discriminator for such a policy. Criterion `c2` still requires an ordinary supported route that binds the authorized caller change, mapping, expected Git parent, workspace revision and synchronized publication receipt, then runs the missing interrupted updates over the common histories. The result also leaves runtime dispatch for this legacy edition unavailable and leaves structural conflicts unresolved. The separate C/native question would need a supported same-edition execution boundary or a separately preregistered adopting-edition history. [Stage 4 criterion](../../research-management/registry/stage-4.json) · [ADR-014 deferral](../../../draft/adr/014-git-semantic-merge.md)

## Reproduction and review

Use Linux x86-64, CPython 3.12.14, Git 2.56.1, Boogie 3.5.5.0, Z3 4.13.3 and .NET 8.0.419. The resolved server executable has SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The runner checks the binary, source correspondence and prior fixture bytes before authoring. Set `BOOGIE`, `Z3`, `DOTNET_ROOT` and the normal tool `PATH` for the prepared verifier. Both seed replays and the independent comparator exited successfully.

```sh
study=research/toolchain-and-collaboration/RT-24/AUTHORED-STRUCTURAL-CALLERS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" > "$out/summary.json"
python3 -B "$study/compare.py" "$study/replay-37.json" "$study/replay-91.json" | cmp "$study/evidence.json" -
```

Q1 traceability, Q2 method and reproduction, Q3 evidence classification, Q4 falsifiers and Q5 decision boundary pass for this bounded report. The comparator independently derives provider roles and counts from the raw captures and checks exact joins and adverse outcomes. It shares the same source fixture and server observations as the runner. The diagram was checked against the operation sequence. Rendered review and external review are pending. There is no proposed specification change.
