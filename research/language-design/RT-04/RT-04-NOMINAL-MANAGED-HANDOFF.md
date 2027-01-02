# RT-04 nominal managed receiver handoff and caller re-admission

- **Registry study** `type-provider-composition`, c2.
- **Experiment** NOMINAL-MANAGED-HANDOFF-01.
- **Baseline** `bd87b16ad9690f912fdb02d22f63f78a082d2fdb`.
- **Evidence** Ordinary authoring decisions, stored receiver and call identities, and bounded native observations.
- **Decision status** Exploratory under [ADR-026](../../../draft/adr/026-structure-contracts-and-invariant-verification.md) and [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md).

## Question and comparison

The [previous handoff](RT-04-MANAGED-RECEIVER-HANDOFF.md) forwarded
a managed owner with exactly the same descriptor across a provider
call. The source and result referred to the same record, role
map and domain contract. This study asks what the maintained
Toolchain allows when the post-state has a different nominal
type. A nominal type carries its declared identity as well as
its field structure. Keeping both identities explicit matters
when a provider advertises a stronger invariant for its result.

The [preregistered protocol](NOMINAL-MANAGED-HANDOFF-01/protocol.json)
fixes four inputs. The `Open` owner admits balances whose sum is
13. Its left and right members use the payer and payee roles.
The `Settled` owner uses debit and credit roles on different
members, a padded record, and its own domain identity. It
requires both sum 13 and a credit of at least 7. Both retain
the same copyable backing account representation. Their
opaque managed owners are distinct.

## Observable tests and results

| Check | Expected distinction or falsifier | Observed evidence | Remaining scope |
| --- | --- | --- | --- |
| Exact managed result | A provider signature returning `Settled` from an `Open` owner would establish authoring support for a distinct result. The body is the ordinary direct return of the supplied owner. | The authoring gate returns `InvalidArguments` with `a managed result requires an identical owned region parameter`. | The test isolates the result descriptor rule. It supplies no implementation of a cross-owner transaction. |
| Parameterized factory | An ordinary exact optional result could otherwise construct the new owner. The candidate uses a complete literal to isolate the effect of adding one parameter. | The same gate returns `InvalidArguments` with `a managed region factory takes no parameters`. | The historical nullary literal factory remains a separate supported surface. Computed factory bodies were outside this fixture. |
| Caller re-admission | On passing inputs, observe the correct new pair through both shared projections and the consuming receiver. Reject a wrong result, absent provider edge or accepted invariant violation. | Two candidates publish into the new local owner and return the predicted new balances and final consumed scalar. The two other candidates are refused by separate predicates. The stored caller resolves exactly the six declared receiver implementations. | The caller first consumes the old owner and then attempts a fresh admission. No atomic transition or recovery of the old owner is measured. |

```mermaid
flowchart LR
    A["Admit Open · sum 13"] --> B["Observe and consume Open"]
    B --> C["Compute candidate Settled values"]
    C --> D{"Sum 13 and credit at least 7?"}
    D -->|yes| E["Admit distinct Settled owner"]
    E --> F["Read both fields and consume Settled"]
    D -->|no| G["Report refused admission"]
```

The emitted C ABI returns a packed witness. The caller records
initial source, initial destination and the result of consuming
`Open`. It records the proposed new pair even when admission
fails. A success marker distinguishes that branch from the
failure branch, whose remaining fields are zero. Both shared
reads and the consuming projection of the new owner contribute
results in the successful branch.

| Requested transfer | Credit-only drift | Proposed pair | Total | Credit floor | New output pair | New consumed value |
| ---: | ---: | --- | ---: | --- | --- | ---: |
| 3 | 0 | (6, 7) | 13 | Pass | (6, 7) | 6 |
| 4 | 0 | (5, 8) | 13 | Pass | (5, 8) | 5 |
| 2 | 0 | (7, 6) | 13 | Fail | Refused | — |
| 3 | 1 | (6, 8) | 14 | Pass | Refused | — |

All four inputs start from `(9, 4)` and observe an old
consuming result of 9. The reference oracle uses separate
integer arithmetic for the two domain predicates and predicts
all nine observations before comparison with the native
return. The exact signature graph retains the old and new
record and contract identities. Each of the two replays uses
one O3 ELF. Both artifacts are 3,943,680 bytes and their
whole-file digests differ. The checker preserves both
digests alongside the matching stored subjects and runtime
outcomes. The cause of the file difference was outside this
study.

## Reproduction and limits

Set the [ordinary research server environment](RT-04-MANAGED-RECEIVER-HANDOFF.md#reproduction)
for Linux x86-64, CPython 3.12.14 and Rust 1.85.1. The
[runner](NOMINAL-MANAGED-HANDOFF-01/check.py) checks the
pinned server executable and relevant source paths. Its
[body templates](NOMINAL-MANAGED-HANDOFF-01/bodies.json) retain
the exact text. Both the [first receipt](NOMINAL-MANAGED-HANDOFF-01/evidence-37.json)
and [second receipt](NOMINAL-MANAGED-HANDOFF-01/evidence-91.json)
retain the exact serialized application and call identities,
publication dispositions and decoded observations.

```sh
study=research/language-design/RT-04/NOMINAL-MANAGED-HANDOFF-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  diff -u <(jq -S 'del(.caller.artifact_sha256)' "$study/evidence-$seed.json") \
    <(jq -S 'del(.caller.artifact_sha256)' "$out/$seed.json") || exit 1
done
```

The authoring results exercise named refusals. The admitted
provider and caller both report `NO_OBLIGATIONS`. The native
build reports `unchecked`. The runtime checking and fixed
table supply bounded observations. A phase transition that
must retain `Open` on failure needs a route that explicitly
preserves its owner until commit. This experiment advances
the explicit receiver and typestate comparison. The
[Stage 5 criterion](../../research-management/registry/stage-5.json)
remains open for inferred effects, verified return and
atomic cross-owner transition. No new language rule is
adopted. The table and diagram communicate the categorical
observations. Hosted Mermaid rendering and human review
remain pending.
