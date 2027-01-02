# On-demand bound receiver effects after ordinary caller repair

- **Registry study** `verified-caller-migration/c3,c4`
- **Experiment** `ON-DEMAND-EFFECT-RECOVERY-01`
- **Baseline** [Pinned revision](ON-DEMAND-EFFECT-RECOVERY-01/baseline)
- **Outcome** Verified host observations for a finite demand branch and same-workspace repair
- **Status** Bounded evidence; both broader criteria remain open

## Question and method

The [prior bound receiver migration](RT-20-BOUND-RECEIVER-EFFECT-MIGRATION.md) observed an effect-changing provider rebind, refusal of a dependency-only edit and recovery in a separately authored consumer. This follow-up asks whether the **same** opened workspace can be repaired, and whether the new explicit offload exercises the blocking provider on demand only. The [registered tests](ON-DEMAND-EFFECT-RECOVERY-01/protocol.json) freeze Boolean demand, exact package revisions, ordinary rejection points and the independently predicted effect sequence. The [source templates](ON-DEMAND-EFFECT-RECOVERY-01/bodies.json) retain the Boolean wrapper and the ordinary bound expression.

The original published consumer calls the light provider on demand and returns 11 on bypass. A parallel sibling returns 17, which the executable checks for both Boolean inputs. Opening that package and updating only the dependency attempts to use an indirect bound method whose transitive effect now reaches the blocking join operation. The Toolchain refuses the apply operation and the inspected workspace remains unchanged. One typed change set in that same workspace replaces the worker with an on-demand offload, removes its obsolete predecessor, and changes the exact dependency pin. A commit naming the prior revision is then refused. Ordinary verification and commit accept the repaired revision.

```mermaid
flowchart LR
    A["Old selected caller and provider"] --> B["Dependency-only action refused"]
    B --> C["Repair same workspace and preserve entry body"]
    C --> D["Old revision commit refused"]
    C --> E["Publish repaired revision"]
    E --> F["False: bypass value and no delegated marker"]
    E --> G["True: offload, exact bound provider and one completion marker"]
```

The independent [C trace observer](ON-DEMAND-EFFECT-RECOVERY-01/mark.c) emits F and T before the exercise of each branch and P after the new synchronous host worker receives the bound provider result. It has a fixture-specific ABI and is an explicit trust assumption; it observes completion of that worker call, rather than proving the internal scheduler's effect model. Cold processes also check the requested result and the sibling value. The original and changed call obligations are reconciled with the externally selected bound implementations and their identical caller-required contract. The saved entry implementation identity and body remain unchanged.

## Observations

| Publication | Bypass and demanded branch marker sequence | Process exit after both sibling checks |
| --- | --- | ---: |
| Old exact provider | FT | 7 |
| Repaired exact provider | FTP | 23 |

Both O0 and O3 cold builds agree in two replays. Across the eight processes, all eight bypasses have no delegated-completion marker and each of the four repaired demanded branches has exactly one. The original and repaired artifacts use exact reimported dependencies. The paired [seed 37](ON-DEMAND-EFFECT-RECOVERY-01/replay-37.json) and [seed 91](ON-DEMAND-EFFECT-RECOVERY-01/replay-91.json) receipts retain the actual hashes, raw markers, failed-apply path and stale commit diagnostic. The independent [audit](ON-DEMAND-EFFECT-RECOVERY-01/audit.py) recomputes counts and binding correspondence.

The verifier returns `ASSUMPTIONS_RECORDED` and the build returns `unchecked`. A selected call compatibility obligation is present, with no independent checker run attached. These are exact graph/obligation identity and hosted behavior observations. Complete dynamic target discovery, independent behavioral proof at every call site, and a production CIP-to-Git commit under checked action evidence remain open. The trace is categorical and does not require a timing chart.

## Reproduce

Use the prior fixture's prepared server (source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`), normal verifier and Rust environment, Linux x86-64, and a local C compiler. The [runner](ON-DEMAND-EFFECT-RECOVERY-01/check.py) checks the prepared server and relevant source correspondence and identifies the exact linked marker archive.

```sh
study=research/toolchain-and-collaboration/RT-20/ON-DEMAND-EFFECT-RECOVERY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json"
done
python3 -B "$study/audit.py" "$out/37.json" "$out/91.json"
```

Diagram source was reviewed against the sequence. Hosted rendering was unverified.
