# RT-35 provider selection under two authoring orders and four target profiles

- **Registry study:** `provider-selection-races`, criterion c2.
- **Experiment:** PROVIDER-TARGET-ORDER-01.
- **Baseline:** `a2bdd53425e67d6108182174f5cc1df7461d1a8b`.
- **Evidence:** Executable production Toolchain replay and independent finite resolution.
- **Decision status:** No change to [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) or [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md).

## Question and completion checks

The [earlier native replay](RT-35-PROVIDER-REVISION-BINDING.md)
checks stale revision, ambiguous build, incompatible publication and
corrected native binding on Linux x86-64. It changes the contract
before trying the binding. This follow-up asks whether reversing
those two authorized requests changes their intermediate outcomes,
and whether either order agrees with exhaustive resolution across
architecture and OS. The [preregistered protocol](PROVIDER-TARGET-ORDER-01/protocol.json)
defines the two schedules, three comparison policies and their falsifiers.

| Check | Observation and separate check | Scope |
| --- | --- | --- |
| Resolve active rows independently at every observed revision | All 48 successful queries agreed with exact SPG rows and their explicit precedence tiers. The receipt retains 40 distinct phase/target rows and checks eight repeated active queries for equality after refusals. | Four registered discovery targets and one nullary scalar interface. |
| Hold the first revision across an edit or a binding | In both orders the obsolete change failed with `StaleRevision`. The eight obsolete discovery requests also failed with the same code. Both refreshed operations and exact commits succeeded. | Two clients and serialized operation orders; the Toolchain schedules are explicit. |
| Compare the retained and candidate-only policies | Eight retained-snapshot results repeated the original exact rows across both histories. The candidate-only comparison agreed in six of sixteen intermediate and final draft target cases. It could still accept the old candidate in the ambiguous Linux x86-64 case. | Actual pinned-snapshot queries, and a separately evaluated candidate-only model with no authoring operation. |

## Method

Both clients start from the same revision. The contract edit raises
the output lower bound from 40 to 42, changes the unconstrained
fallback from 41 to 46 and adds a Linux-only provider returning 43.
The separate binding request adds a Linux x86-64 exact row returning
44. Initially the x86-64-wide row returns 42. Each implementation and
its provided contract is identified by the actual SPG. The reference
enumerates every binding row, matches both selector columns and
assigns rows to the exact, one-column and unconstrained tiers. The
first nonempty tier determines the candidate set. The oracle
independently parses the constant body and compares it with the
authored public lower bound. For each ordinary MCP result it checks
the selected implementation, exact public contract identity and
binding version. Ambiguity means no public match in discovery. The
intermediate binding and contract changes are followed by an actual
ordinary checked publication after refresh.

The candidate-only comparison checks whether the old provider
remains eligible and meets the active lower bound. It uses the same
authoritative rows but never publishes or edits them. A stale
recommendation can therefore be measured without changing the live
authoring policy.

```mermaid
flowchart LR
    Origin["Two clients observe revision 0"] --> Edit["Edit first: Linux x86-64 tie"]
    Origin --> Bind["Bind first: exact Linux x86-64 row"]
    Edit --> Refusal["Both obsolete second requests refused"]
    Bind --> Refusal
    Refusal --> Refresh["Refresh, apply remaining operation and publish"]
    Refresh --> View["Final current snapshot agrees across schedules"]
    Origin --> Retained["Retained snapshot preserves original provider"]
```

The diagram shows request order, revision refusal and the difference
between querying the retained snapshot and the current workspace.

## Results

Values below are the scalar results encoded by the selected bodies,
independently read from the actual SPG. The entry listing two values
has no selected public provider in discovery.

| Target | Retained revision | Contract edit first | Exact binding first | Both refreshed |
| --- | ---: | ---: | ---: | ---: |
| Linux x86-64 | 42 | Tie between 42 and 43 | 44 | 44 |
| Linux AArch64 | 41 | 43 | 41 | 43 |
| Windows x86-64 | 42 | 42 | 42 | 42 |
| Windows AArch64 | 41 | 46 | 41 | 46 |

The active revision is 1 after the first action and 2 after
refresh. The old candidate-only rule agrees on one of four targets
after the contract-first action and three of four after the
binding-first action. In each final draft it agrees on one of four.
The sharpest error appears after the contract edit on Linux x86-64.
The old provider remains present, eligible and compatible at 42,
while the current resolver must report a two-row tie. The
architecture-only match for Windows x86-64 stays at 42 throughout.

The earlier report supplies the distinct normal-build diagnostic
`AmbiguousBinding`, checked-publication failure `VerificationFailed`
with the exact incompatible provider's output of 41, stale row
expectation `Conflict`, and exact native observations of 42 and 44.
This experiment expands the active-revision comparison in two
orders and does not build or execute non-Linux-x86-64 artifacts.
A real binding or refusal was observed under the current-workspace
policy. The retained policy has read-only evidence in this experiment,
and the candidate-only policy is a comparison model. Binding outcomes
under those comparison policies remain necessary to close c2.
Distributed indexes, automatic similarity selection, arbitrary
interleavings and target code portability remain open. A discrepancy
between exact active rows and any published choice would reverse the
recommendation to require revision checks, exhaustive current
resolution and separate compatibility verification.

## Reproduction and review

Use [the runner](PROVIDER-TARGET-ORDER-01/check.py), CPython 3.12.14 and
the exact LLMLang executable built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The runner checks that
the source paths match the experiment baseline and pins both legacy
verifier executable digests. Use the same environment documented in
the [previous replay](RT-35-PROVIDER-REVISION-BINDING.md#experiments-and-method),
including Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419. The independently
computed ranking, tool hashes and diagnostics are retained in
[the receipt](PROVIDER-TARGET-ORDER-01/evidence.json).

```sh
study=research/semantic-representation/RT-35/PROVIDER-TARGET-ORDER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

The two seeds produced byte-identical receipts. Q1–Q5 were reviewed
against the pinned inputs, observable precedence and refusal test,
scope and experimental alternatives. No timing was measured.
Hosted Mermaid rendering and independent human sign-off remain
outstanding. This report links back to [PLAN §6.4](../../../PLAN.md#64-implementation-discovery-selection-and-optimization)
and [the exact registry criterion](../../research-management/registry/stage-6.json).
