# RT-33 — Deriving a complete finite interface from repeated state components

**Study** `smt-20-31-theory-combination` · SMT-GRAPH-COVER-01 · **c3 and c4 remain open**.

One stored child implementation occurs twice under different paths. The
ordinary verifier preserved both occurrences. In the extended experiment,
43 of 112 cases had a model on each side and no joint model. Every one of
the 11 observation slots had at least one concrete false match when omitted.
A separate research checker rejected all 47 attempts to manufacture an
exclusion by suppressing just the matching rows.

Only the Boolean and I64 state contracts went through ordinary required
verification and publication. The additional theories and finite evidence
gate are a research overlay. No native evidence or approval under
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) or
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
follows from an overlay result.

## Question, basis and registration

[Exact join](RT-33-SMT-EXACT-JOIN.md) proved a reference rule conditional
on adequate keys and complete covers. [Shared state](RT-33-SMT-SHARED-STATE-COMBINATION.md)
handled one component, [shared function](RT-33-SMT-SHARED-FUNCTION-LIA.md)
used detached function terms and [first byte](RT-33-SMT-FIRST-BYTE-COMBINATION.md)
observed an ordinary sequence route. Here we ask whether live typed
objects determine all required observations under repeated embedding,
and whether complete local tables suffice for the specified finite extension.

Baseline `ac4a5b4170b7c2a13bd58ad1311ccafa084020fd`. The
[protocol](SMT-GRAPH-COVER-01/protocol.md) and
[roster](SMT-GRAPH-COVER-01/roster.py) were pushed at
`e82e80d1e2a9fd4393f8a9d0f9a679a287817e09` on the isolated branch
before collection. Remote lookup confirmed that pin. No held-out selection.

## Ordinary state composition

[Authoring](SMT-GRAPH-COVER-01/ordinary.py) sent new change sets to an
ordinary locally built server. A child has amount in [0,2] and active
equal to the comparison amount ≥ 1. Outer embeds the **same** child
implementation as part and peer. The outer rules separately fix each
amount and flag. A declaration marker returns zero. It does not construct
either child. The [record](SMT-GRAPH-COVER-01/native.gz) includes the
operations, workspace and revision, applied identities, stored objects,
actual solver exchanges and verify and commit replies.

For every accepted change set, the [graph walk](SMT-GRAPH-COVER-01/derive.py)
starts at the outer implementation, descends canonical fields and follows
owning-contract edges to rule rows. Two structure objects, two contracts
and six rules produce eight rule occurrences. The four child occurrences
are keyed by path **and** revision and rule identity. Deduplicating the
child revision before traversal loses an instance. During implementation
we found that incoming OwningContract edges also include structures.
The walk selects rule-table objects and checks ownership.

[Ordinary audit](SMT-GRAPH-COVER-01/native_audit.py) independently checks
the instantiated source requests, observed bindings, canonical declarations
and predicates. It reconstructs the first-use field numbering and every
named assertion, including signed I64 bounds, for both local queries and
the joint one. It checks returned field values, reported conflict rows
and commit outcomes. The [ordinary implementation](../../../draft/src/server/state_solver.rs#L517)
tracks component paths when it collects scopes.

| Input | Actual result |
|---|---|
| Both components at 0, 1 or 2 with consistent flags | Three VERIFIED publications. |
| Distinct (0,1) and reverse (2,0) with consistent flags | Two VERIFIED publications. Different amounts and flags coexist despite identical child implementation IDs. |
| Force amount 0 and active true at just part or just peer | Both local contracts SAT separately. Joint REJECTED and both commits refused. Each core contains the offending path's two fixed values and the matching child comparison. |
| Consistent zero case with one Z3 resource unit only on the eight-rule check | Both local checks succeeded. Verify and the commit recheck returned UNKNOWN. No publication. The solver reported canceled under the injected resource option. |
| Integer zero in place of a Boolean literal | ValidationFailed during authoring, no solver traffic or commit request. |

The launcher passed the ordinary request through with a recorded rlimit
option. This is an experimental resource control. No caller-level budget
feature is inferred. Seven additional corrupted ordinary records were
refused, including path substitution, duplicate fields, missing rules,
changed sort, changed solver assertion and invented publication on UNKNOWN.

## From stored fields to finite theory observations

The two sides are the embedded invariants and the outer fixed-value rules.
[Typed extensions](SMT-GRAPH-COVER-01/roster.py) add an array A with
indices 0 through 2 and BV2 values, and a total function F from BV2 to
Bool. They are explicitly authored extensions to the retrieved graph.
On the left let i and b denote part.amount and part.active. On the right
let j and c denote peer.amount and peer.active. The left requires
A[i] = (i + step) mod 4 and F(A[i]) = b. The right applies the corresponding
relations at j and c, with the mode changes below. Step is 0 or 3.

```mermaid
flowchart TD
    G["Ordinary outer revision and rule edges"] --> P["part and peer field occurrences"]
    P --> N["Ordinary joint check and required commit gate"]
    P --> L["Embedded rules plus left extension"]
    P --> R["Root rules plus right extension"]
    L --> S["Shared typed names and finite domains"]
    R --> S
    S --> A["Four state slots, three array cells, four function results"]
    A --> B["Two independently checked complete covers"]
    B --> C["Common row or checked exclusion"]
    C --> D["Research decision only"]
```

**Adequacy for this grammar.** The compiler gathers each side's referenced
typed names from expression leaves, resolves paths against the declaration
walk and requires both sets to equal the available symbol set. It orders
state fields by full path and then expands each total symbol by increasing
argument. There are no other free inputs. For a fixed assignment to the
bound frame index, matching field leaves and table entries determine every
read and application, including applications at computed arguments.
Deterministic arithmetic, tests, stores, selection and constructors preserve
agreement. The frame rule examines all three bound indices. Consequently
equal vectors determine the same interpretation of every shared expression.
This is a structural argument for the listed syntax and finite carriers.
The runtime tests do not prove a general extraction theorem.

**Coverage.** Each amount is bounded on the left by the child contract
and fixed within those bounds on the right. Thus restricting I64 to the
three values loses no local solution here. The four scalar slots have
6 × 6 valuations. There are 4³ arrays and 2⁴ total functions, giving
36,864 complete rows per case. The [producer](SMT-GRAPH-COVER-01/collect.py)
evaluates typed expressions and records a bit per row per side. Within a
byte the low bit is first. The order is part.active, part.amount,
peer.active, peer.amount, A[0..2], F[0..3], last slot varying fastest.
A SAT witness carries its ordinal and all 11 values. An UNSAT receipt
must name every surviving left row for exclusion and show no intersection.

[Independent checking](SMT-GRAPH-COVER-01/gate.py) decodes the ordinal by
integer division and bit positions. It reconstructs the two full membership
vectors directly from the fixed values, comparisons and mode equations
without calling the graph evaluator. It verifies source, premise and
profile equality and binds the requested polarity. The gate charges 36,864
row positions per query as a structural budget, without claiming that
this counts all machine work. The [wire check](SMT-GRAPH-COVER-01/external.py)
reconstructs the emitted SMT-LIB separately and tests every SAT model
returned by a fresh Z3 process. SMT arrays range over Int. Only the three
bounded indices are observable. Other indices can be filled arbitrarily.

## c3 · Profile coverage and local rules

[Combined records](SMT-GRAPH-COVER-01/combined.gz) contain 7 graph instances
× 2 offsets × 8 modes. Each row below has 14 trials. Mode conditions are
added on the right unless stated otherwise.

| Mode | Independent semantic test | SAT | UNSAT |
|---|---|---:|---:|
| match | Same modular offset and function convention | 10 | 4 |
| address | Increase right modular offset by one | 4 | 10 |
| function | Complement right function result | 4 | 10 |
| store | At every k, read after writing word 2 at i equals 2 if k = i and the previous read otherwise | 10 | 4 |
| frame_error | All three reads unchanged after that write iff the old A[i] was 2 | 2 | 12 |
| option | Read the pair of words at position i, using Some in bounds and None otherwise. Test the discriminator. | 6 | 8 |
| product | i × j ≤ 2 excludes precisely (2,2) in this domain | 8 | 6 |
| signed | BV2 signed comparison with zero selects words 2 or 3 | 3 | 11 |

The 112 cases account for 4,128,768 assignments per evaluator, each
classified on both sides. The left covers contain 129,024 rows in total,
the right 10,752 and the intersections 3,328. All 47 SAT and 65 UNSAT
results matched Z3. In 38 SAT cases Z3 chose a different valid row.
All 517 returned model slots were decoded and checked together. For 22
UNSAT cases the right side was empty. In the other 43 both local
procedures alone would have reported a model. External UNSAT status is
corroboration only. The independently recomputed disjoint sets support
the finite negative finding.

**Outside c3.** This adds bounded evidence for Boolean expressions, BV2
addition and signed comparison, congruence via complete tables, closed
integer intervals, guarded finite arrays, option discrimination, a pair
sequence, bounded integer product and a three-point universal. It does
not supply a general bit blaster, equality closure over arbitrary terms,
rational or integer search, floating-point lowering, extensionality over
unbounded arrays, recursive datatype procedures, general sequences,
nonlinear search or general quantifier instantiation. Larger carriers
need new model coverage and independently checked rules. A selector or
sequence value insensitive to this discriminator is outside its claim.

## c4 · Missing observations and refusal

The [checked ledger](SMT-GRAPH-COVER-01/checked.json) contains each
decision, both cardinalities, rejection classes and a concrete pair for
every slot. We erased each coordinate separately in the negative cases
and searched for a pair differing **only** at that coordinate. There were
76 case and slot combinations that become satisfiable this way, spanning
all 11 slots. With zero amounts, step zero and function mode, row 0 and
row 8 agree on every state and array value and three function outputs.
They disagree at F[0]. With bad_part, step zero and match mode, rows
5,154 and 23,586 disagree only on part.active. These pairs disprove the
adequacy of those shortened keys even though all retained equalities hold.

The research gate accepted 112 exact-budget answers. It refused 5,109
mutations or unavailable cases, including all 1,232 omissions and 1,232
neighbor swaps, changed premises, foreign owner, stale revision, wrong
polarity, altered valuation, incomplete cover, missing exclusion and
underfunding. As an additional discrimination check, removing precisely
the common rows from each of 47 SAT left covers left two nonempty
disjoint tables. Even with a matching exclusion and recomputed UNSAT
label, all 47 failed the full-cover check. The audit also presented valid
SAT evidence at the observed UNKNOWN and wrong-sort gates and requested
an unregistered mode and width. None passed. Two altered external records
failed wire and model validation.

**Outside c4.** The ordinary required gate receives the state fragment
only. The extension's model validator is a separate executable. No
ordinary commit consumes its slot list, proof or coverage judgment.
Before admitting a wider combination, derive the new signatures from the
maintained query representation, check finite bounds or a complete
infinite-domain projection, then run omitted-slot, stale, unsupported and
undecided evidence through that required gate. In particular, cases with
arrays or functions hidden in unsupported operators cannot inherit the
present interface argument.

## Reproduction, costs and limits

From the experiment directory with full history, CPython 3.12.14 and
Z3 4.13.3 on PATH, use the following commands. The second command also
builds the ordinary server with Cargo 1.85.1 from the locked offline
dependencies unless SERVER names an existing executable.

```sh
bash replay.sh
bash replay.sh "$(mktemp -d)"
```

[Replay](SMT-GRAPH-COVER-01/replay.sh) first runs the [offline audit](SMT-GRAPH-COVER-01/audit.py).
The recorded count output is

```text
counts {"SAT":47,"UNSAT":65,"both_local_only":43,"different_valid_models":38,"false_matches":76,"rejections":5109,"right_empty":22}
```

Linux x86-64, locked dev server without debug information, SHA-256
`b501e996abcd55dcbef30c296154057fb1046e73beeac081ef74760271820daa`.
The initial build took 71 seconds and emitted seven warnings. The nine
ordinary cases took 3.509 seconds. Overlay collection took 25.032 seconds,
including 22.124 seconds in derivation and enumeration and 2.686 seconds
in fresh solver calls. A second run using the same server binary took
3.279 and 25.356 seconds. Declaration IDs, covers, producer witnesses,
exclusions, wires and outcome counts matched. Workspace identifiers,
receipt hashes, process IDs and timings are run specific. The final
47 additional cover controls were checked offline on the same records.
Initial reader development exposed the additional incoming edges and
a sort-control expectation that encoded zero as Boolean. The latter was
corrected to check the intentionally ill-typed integer in the request.

Budgets were 300 seconds each for build and ordinary collection, 10 per
fresh solver and 600 each for overlay collection and audit. No producer
retry or excluded case. This is deterministic finite evidence. The
ordinary server, fixture transport, Python implementations, host and
compiler remain trusted for their respective observations. No statistical
generalization, end-to-end compilation proof or new verification policy.
