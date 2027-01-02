# RT-07 source premises of an Alethe state-construction certificate

**Study ID:** `RT07-ALETHE-CONSTRUCTION-PREMISES-01`

**Registry criterion:** [`certificate-source-correspondence/c2`](../../research-management/registry/stage-2.json)

**Status:** Completed for one two-field QF_LIA Alethe construction. The all-profile correspondence criterion and the Logos verdict trust criterion remain open.

**Baseline:** `ac1434d2406977a774de23f6625cddfa1461dbd8`, prepared Toolchain server source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`.

**Evidence type:** Executable and independent arithmetic proof

**Decision status:** No production proof policy, solver or checker change.

## Problem and hypotheses

The [previous production Alethe cache replay](../RT-33/RT-33-SMT-EXTERNAL-CERTIFICATE-CACHE.md) establishes scope binding for a single copied field and contrasts the unsigned domain with a signed counterexample. This study asks whether a certificate for an actual two-field construction depends on both sides of the type information it receives, how those premises appear in the current encoder output, and whether the checker can distinguish essential bounds from unused query assertions. It also checks whether the automatic producer can supply a complete certificate for the same source claim.

The predeclared constructor copies `credit: U8` and `debit: I8` into named fields. Its operation-exit invariant requires `credit - debit ≥ -127`. A source operand swap, either essential bound withheld, or the wrong assertion polarity must change the refutation's applicability. Removing an irrelevant endpoint can preserve the logical proof while changing the exact query identity. A failing producer and a valid hand-supplied proof are distinguishable outcomes for the same statement.

## Completion criteria

| Check | Result | Boundary |
| --- | --- | --- |
| Source, terms and exact parser/checker | Exact stored constructor, resolved record, invariant rule, type views and predicate projection match the actual captured Toolchain assertion stream. | Typed two-field copying and a restricted arithmetic expression. |
| Valid and invalid certificate cases | Carcara accepts the exact supplied proof and both unused-endpoint omission cases. It refuses required-premise omissions, wrong polarity, a malformed delimiter and a missing closing inference. | Pinned Carcara, one explicit affine lemma and three resolution steps. |
| Ordinary source applicability | Three modified constructors or contracts produced a source-confirmed counterexample and refused publication after refusing the original proof. The nonlinear control failed at authoring. | Exact range and operand identities in this Toolchain state-construction profile. |
| Independent semantics and producer scope | Lean checks the sufficient bound implication and concrete withheld-premise models. cvc5's ordinary export for this term has ten holes and does not establish checked evidence in Toolchain. | Source/checker relation for this fixture, no new arithmetic parser or checker soundness theorem. |

The [criteria](ALETHE-CONSTRUCTION-PREMISES-01/criteria.json) record the pre-measurement plan, including the expectation of an automatically produced proof. The automated export failed that check. A separate fixed supplied proof reused the same frozen source/query/checker lane and preserved the automated result as a negative observation.

## Prior art and alternatives

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) requires source-to-query correspondence and preserves the independence of LLMLang's verification architecture. [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) requires exact polarity, assumptions and independent checking. The earlier [certificate trust replay](RT-07-CERTIFICATE-TRUST-REPLAY.md) preserves CPC-binding and Logos native-assumption boundaries. The [Alethe format scope survey](../RT-33/RT-33-ALETHE-CERTIFICATE-SCOPE.md) records complete, invalid and holey outcomes on external exports. The present test follows the actual Toolchain scalar state route and isolates the source meaning of the essential premises. General Logos verdict trust, other certificate formats and full SMT checker integration remain distinct studies.

## Formal model and assumptions

In the admitted source, the initial arguments are copied directly into the record. The representation uses two integers constrained by their respective source scalar ranges. The producer wire declares `arg_0` for credit and `arg_1` for debit. The constructor binds the same named fields in the stored graph. The proof assumes only the following assertions from that wire.

- `arg_0 ≥ 0`, from the credit lower bound.
- `arg_1 ≤ 127`, from the debit upper bound.
- `¬(arg_0 - arg_1 ≥ -127)`, the negation of the exact source invariant.

The credit upper endpoint 255 and debit lower endpoint −128 appear in the encoded query and lie outside the supplied proof's assumptions. An independent proof of the positive result follows by adding the two required inequalities. The [Lean oracle](ALETHE-CONSTRUCTION-PREMISES-01/Relation.lean) proves the implication for arbitrary mathematical integers and checks concrete models for removal of each necessary premise, change of polarity and source operand swap. The [axiom transcript](ALETHE-CONSTRUCTION-PREMISES-01/axioms.txt) records only standard Lean dependencies.

The runner reprojects the stored SPG state predicate using independently written mapping for its exact admitted field, literal, subtraction and comparison shapes. A separate wire parser checks the original declarations and machine ranges and evaluates the explicit countermodels under the exact altered assertion lists. The actual Carcara parser and checker read the complete file pair. Each reader and its accepted grammar has a separate trust boundary.

```mermaid
flowchart LR
  source["Stored copied fields and ordered invariant"] --> query["Actual captured QF_LIA and bound roles"]
  source --> proof["Independent Lean premise theorem and countermodels"]
  query --> producer["cvc5 automated proof"]
  producer --> holes["Carcara holey, no checked certificate"]
  query --> exact["Supplied seven-command affine proof"]
  exact --> valid["Carcara valid on exact query"]
  valid --> publish["Ordinary Toolchain retained checked construction"]
  query --> controls["Each bound withheld, polarity changed, or source changed"]
  proof --> controls
  controls --> refuse["Required premise failure, optional endpoint independence"]
```

The two checker paths consume the same original assertion stream. One returns parsed but incomplete proof evidence. The second binds a complete checked proof to the recorded source obligation. The controls preserve the difference between ordinary source rejection and a direct checker accepting a theorem with extra irrelevant assertions removed.

## Experiments and method

**Fixture:** [Runner](ALETHE-CONSTRUCTION-PREMISES-01/run.py), [Carcara pass-through](ALETHE-CONSTRUCTION-PREMISES-01/checker-proxy.py), and [fixed affine proof](ALETHE-CONSTRUCTION-PREMISES-01/affine.alethe). The original cvc5 output is retained in the [first](ALETHE-CONSTRUCTION-PREMISES-01/evidence.json) and [second](ALETHE-CONSTRUCTION-PREMISES-01/replay.json) raw receipts. The exact source frontend, solver encoder and proof-cache code identities are recorded in both.

**Tool versions:** CPython 3.12.14, Z3 4.13.3, cvc5 1.4.2 at `282d5e0`, Carcara 1.2.0, Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`, and Linux x86-64 kernel 6.18.64.

**Expected output:** Zero exit with one complete JSON receipt witnessing non-retention for the automatic proof, checked retention of the supplied proof, eight direct checker cases, three source-confirmed publication refusals and a rejected unsupported grammar case.

First a fresh daemon authors and checks the real constructor with ordinary proof production enabled. The runner independently matches the recorded query and observes the automatic proof's actual checker disposition. A new daemon has cvc5 unavailable. The runner places the fixed proof in the normal cache entry obtained for the same exact key, authors the same source, and checks publication through the ordinary API. It then reads the exact stored constructor and record fields, resolves the state contract and rule, verifies the rule identifier and reconstructs its selected term. The stored obligation retains the actual proof bytes.

For the withheld-premise cases, the direct checker receives the identical proof bytes and precisely modified query. Two unused endpoint omissions strengthen the claim classification by showing proof validity under a smaller context. Each actual changed-source branch starts in a new catalog with the same proof at the current query's own cache key. The actual Toolchain re-renders the query, attempts the checker and invokes its ordinary solver route. The solver model is independently replayed through the affected typed source construction and checked against the rejected invariant.

## Results and evidence classification

| Scenario | Relevant proof outcome | Independent/source outcome |
| --- | --- | --- |
| Automatically produced cvc5 export for the exact valid source | Carcara returns `holey` with exit 0 and ten hole steps. | Toolchain reports trusted Z3, with no checked certificate. |
| Supplied fixed affine proof on exact wire | Carcara returns `valid` with exit 0. | Ordinary publication retains the checked proof for the stored construction rule. The verified construction avoids a solver check on replay. |
| Remove credit lower bound or debit upper bound | Both `invalid` on the exact missing `assume`. | `(-1,127)` and `(0,128)` give a difference of −128 respectively. These are models of the enlarged assertion scope. |
| Drop the unused credit upper or debit lower bound | Both `valid` under the direct checker. | Arithmetic implication still holds. The altered wire has its own exact identity. |
| Reverse query polarity | `invalid` on the missing negated goal assumption. | `(0,0)` satisfies the positive-goal control. |
| Malformed final delimiter | `invalid`, parser reports unexpected EOF. | No proof verdict beyond the parse refusal. |
| Remove final inference | `invalid`, no empty clause. | Its well-formed prefix cannot discharge the goal. |
| Signed credit, unsigned debit, or reversed subtraction | Original proof `invalid` for all three current source queries. | Actual publication returns `VerificationFailed`, with each independent source witness producing −128. |
| Add nonlinear multiplication to state rule | Rejected during authoring as `InvalidArguments`. | No candidate query or certificate for that unsupported translation. |

In the actual modified source programs, the observed argument pairs were `(-128,0)`, `(0,128)` and `(128,0)` respectively. These counterexamples are separate from the direct proof omission inputs. Both ordinary proof rejection and source meaning matter. For example, placing the same proof at each modified query's correct key does not make the changed premise available.

Two fresh catalogs reproduced the same source shape, rule identity, all direct checker dispositions, proof bytes, countermodels and unsupported-operation diagnostic. The [comparison receipt](ALETHE-CONSTRUCTION-PREMISES-01/comparison.json) records the different outer snapshot IDs and verification-run table hash. Exact source and proof applicability were checked inside each catalog.

## Limitations and decision boundary

The experiment verifies one scalar state constructor and its selected rule. The trusted components include package interpretation outside the independently decoded expression, this fixture's exact byte projection, the pinned Carcara parser/checker, and the process/file observations. The Lean arithmetic theorem gives an independent implication and concrete models. It does not prove Carcara soundness, the general SMT-LIB parser, production term extraction for other shapes, or a Logos checker theorem. Direct Carcara acceptance with fewer unused constraints is evidence of logical applicability in that context. It is not a relaxation of the ordinary exact query-binding policy.

## Draft impact and traceability

This result advances [PLAN §§2.2–2.3](../../../PLAN.md#23-lean-logos-smt-and-solver-integration) and `certificate-source-correspondence/c2` for one production Alethe fragment. Other admitted certificate profiles, mixed theories, staged writes, imported model scope, and SCW-34 through SCW-41 remain open. It proposes no source, solver, admission or draft change.

## Reproduction and quality-gate review

Use the pinned tools and the normal prepared server environment, including the configured Z3 shared library path. The runner checks the Lean transcript during each replay and stores exact proof/query bytes and checker outcomes. The comparison verifies both retained receipts without accepting source, premise or verdict divergence.

```sh
fixture=research/formal-verification/RT-07/ALETHE-CONSTRUCTION-PREMISES-01
for ledger in evidence replay; do
  python3 -B "$fixture/run.py" --server "$LLMLANG_SERVER" --z3 "$Z3" \
    --cvc5 "$CVC5" --carcara "$CARCARA" --lean "$LEAN" > "/tmp/rt07-$ledger.json"
done
python3 -B "$fixture/compare.py" /tmp/rt07-evidence.json /tmp/rt07-replay.json
```

Q1–Q5 were self-reviewed for provenance, independent model, evidence classification, malformed/premise controls and decision boundary. The categorical outcomes are shown in a table because the evidence consists of discrete verdict and premise checks. Separate researcher review remains pending.
