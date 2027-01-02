# POB-030 majority and agreement for three exact voters

- **Registry study** `contract-corpus-routing`, criterion c3.
- **Experiment** POB030-QUORUM-AGREEMENT-01.
- **Baseline** `4f0908b796ada99484305135f31e53498825a714`.
- **Evidence** Captured ordinary Boogie inputs, ordinary publish decisions, bounded ABI observations and independent Lean checks.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Question and scope

[POB-030](cases/POB-030.json) asks whether two values can both
commit when they need two of three distinct voters and each
voter chooses at most one value. O1 requires two votes for
every accepted commit. O2 requires at most one accepted value.
The [preregistration](POB030-QUORUM-AGREEMENT-01/protocol.json)
keeps all 64 ordered pairs of three-bit masks, separating the
27 disjoint pairs admitted by non-equivocation and the 37
other inputs.

The ordinary entry accepts six binary flags as I64 values.
The return is 0 for neither decision, 1 for A, 2 for B and 3
for both. One reference counts the distinct flags directly.
The other checks whether at least one of the three possible
pairs has both flags set, using products of binary flags.
The mutation accepts a single vote. The strong claims require
an in-range return, a majority for each accepted decision,
and a result at most 2 under the non-equivocation premise.
The two independent obligations are also exercised on the
unchanged mutant under separate contracts.

```mermaid
flowchart LR
    F["Six binary vote flags"] --> P{"Each voter chooses at most one value?"}
    P -->|Admitted| C["Observe each candidate's commit decisions"]
    P -->|Outside premise| X["Record behavior separately"]
    C --> A["O1 · Each commit has two distinct voters"]
    C --> B["O2 · At most one value commits"]
    V["Ordinary body and public contracts"] --> Q["Capture exact Boogie query and publication"]
    I["Independent voter sets and Lean model"] --> A
    I --> B
```

## Results

| Claimed ordinary scope | Body conformance | Public refinement | Publication |
| --- | --- | --- | --- |
| Counted majority, O1 and O2 | Verified | Verified | Published |
| Pairwise majority, O1 and O2 | Verified | Verified | Published |
| Threshold one, O1 and O2 | Rejected | Verified | Refused |
| Threshold one, O1 only | Rejected | Verified | Refused |
| Threshold one, O2 only | Rejected | Verified | Refused |
| Counted majority, O1 and O2 without non-equivocation | Rejected | Verified | Refused |

All six reports retain exact body and public-refinement
obligation identities and [captured Boogie inputs](POB030-QUORUM-AGREEMENT-01/queries/).
The identical declared provided and public contracts explain
why refinement alone can verify for a body that violates its
claim. In the O1 witness, one voter commits B under the
threshold-one code. In the O2 witness, separate single
voters commit A and B. The widened majority witness counts
two votes for each, with the second voter shared. Every
rejected claim has a source-confirmed result that the
independent finite checker recomputes.

Each seed records 384 ABI calls, namely three bodies at O0
and O3 over all 64 inputs. Both majority bodies agree with
the set reference everywhere. On the 27 admitted pairs, the
threshold-one mutation violates O1 in 18 rows and O2 in 12.
Sixteen outside-premise pairs produce two commits in each
majority body. The native builds use separate plain-contract
publications and report `unchecked`. The retained exact
strong claims therefore remain distinct from the bounded
observations.

The [Lean model](POB030-QUORUM-AGREEMENT-01/Quorum.lean)
independently relates pairwise majority to a distinct-vote
count and checks disjoint majority exclusion and both
illustrative negative cases. The
[axiom output](POB030-QUORUM-AGREEMENT-01/lean.txt) records
four kernel verdicts without axioms. The model is a finite
Boolean specification. The Boogie proofs and exact native
results provide separate evidence about the authored bodies.

## Reproduction and remaining scope

Use CPython 3.12.14, Lean 4.36.0 and the pinned ordinary
[Linux x86-64 Toolchain and Boogie environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts).
The [runner](POB030-QUORUM-AGREEMENT-01/check.py) binds body and
tool digests, checks the actual query predicates and recomputes
the solver's witnesses from voter sets.
The [seed 37](POB030-QUORUM-AGREEMENT-01/seed37.json) and
[seed 91](POB030-QUORUM-AGREEMENT-01/seed91.json) ledgers
agree on queries, identities and full observations. Both
retain the distinct complete O0 artifact digests. The O3
digest matches. Earlier authoring attempts exposed unsupported
scalar conditional-expression syntax and a floating-fragment
diagnostic for the disjunctive body form. The exact tested
body uses ordinary branching and explicit products for
pair enumeration.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB030-QUORUM-AGREEMENT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/queries-$seed" > "$out/seed$seed.json" || exit 1
  diff -r "$study/queries" "$out/queries-$seed" || exit 1
  diff -u <(jq -S 'del(.native.runs.O0.artifact_sha256)' "$study/seed$seed.json") \
    <(jq -S 'del(.native.runs.O0.artifact_sha256)' "$out/seed$seed.json") || exit 1
done
"$LEAN" "$study/Quorum.lean" > "$out/lean.txt"
cmp "$study/lean.txt" "$out/lean.txt"
```

The table and diagram express categorical observations without
a chart. Hosted rendering and an independent human review
remain pending. This addresses one exact benchmark family.
The [corpus criterion](../../research-management/registry/stage-1.json)
remains open for remaining families. The findings cover no
leader election, asynchronous protocol, dynamic membership,
liveness or general concurrency property.
