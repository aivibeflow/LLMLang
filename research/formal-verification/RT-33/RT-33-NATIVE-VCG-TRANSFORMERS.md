# RT-33 predicate transformers and a guarded join for scalar VCs

[VCG-03](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) compares weakest preconditions, strongest postconditions, and single-assignment constraints. The [checked path model](RT-33-NATIVE-VCG-PATHS.md) already establishes exact enumeration of finite scalar trials. This study asks whether structurally generated backward and forward predicates retain the same complete result, and whether a shared continuation after two checked assignments changes that result. The model retains an immutable input, one mutable cell, signed I64 assignment checks, deterministic branching, assertion failure and exclusion by an assumption. The Lean theorems quantify over this finite statement grammar and arbitrary mathematical inputs, with the original range check on assignment.

## Candidate rules

For a program `p`, a state `s`, a permitted initial-state predicate `P` and an observation predicate `Q`:

- The weakest precondition `weakest p Q s` transforms the postcondition backward. A branch supplies an implication for each guard. A checked assignment uses the updated state on success and asks `Q` directly about the overflow observation on failure. A false assumption creates no postcondition obligation.
- The strongest postcondition `strongest p P o` transforms the initial-state set into a relationship over observations `o`. The assignment rule existentially retains the previous state and binds the exact new cell. A branch unions the observation sets of its guarded predecessors. Both overflow and assertion failure preserve the cell at the point where execution stops.
- A single-assignment join introduces one fresh symbolic value for the local cell. A disjunction binds that value to the exact expression from its guarded predecessor. The success arm presents the chosen value to one shared continuation. The overflow arm reports the original cell. The join applies to branches whose two arms each make one checked assignment and then enter the same continuation.

```mermaid
flowchart LR
  Grammar["Exact finite scalar grammar"] --> WP["Backward observation obligations"]
  Grammar --> SP["Forward reachable observations"]
  Grammar --> Paths["Existing complete path semantics"]
  WP --> Equivalence["Kernel-checked agreement and separate admission"]
  Paths --> Equivalence
  SP --> Equivalence
  SP --> Join["Guarded predecessor values and one continuation"]
  Join --> Mutate["Remove a predecessor guard"]
  Mutate --> Witness["Checked wrong-result counterexample"]
```

The two predicate generators are defined separately from the operational interpreter. Structural induction compares each generator with that interpreter. The forward/backward equivalence then follows by eliminating the existential initial state on the forward side and instantiating the arbitrary admitted state on the backward side. The earlier completeness theorem independently connects the same interpreter to explicit guarded paths. The join theorem compares the shared representation with duplicated continuations for every input predicate, eligible pair of expressions and tail in this grammar.

## Checked results and trade-offs

| Question | Checked result |
| --- | --- |
| Same obligations for all modeled states? | Backward generation and the complete path list have equivalent validity conditions for every observation predicate. |
| Same reachable observations from admitted inputs? | Forward generation describes exactly the tagged observation and final cell of some admissible input. Forward inclusion in a postcondition is equivalent to the backward precondition holding throughout the permitted input set. |
| Can validity be vacuous? | A contradictory assumption satisfies the backward condition even for a false postcondition, while forward reachability and the selected path list both yield no observation. |
| Can a generator discard errors or committed cell updates? | A return-only postcondition fails at maximum I64 on checked increment. An assertion following a successful write observes the new cell when it fails. |
| Can two predecessors share a tail? | A guarded fresh value is equivalent to two assignment arms with their duplicated tail. Removing the right predecessor's guard admits return value 2 when the taken left arm must return 1. |

Explicit paths list separate terminal outcomes and are easy to compare for completeness. Backward implication directly expresses a chosen goal and can repeat a continuation across branches. Forward sets express possible observations independently of a chosen goal and introduce existential state/value bindings. The checked single-assignment join represents one shared tail in the candidate rule and retains exact branch and representability predicates. These are structural comparisons. No timings or solver-size measurements were collected. Lean's checked clauses do not establish that a compiler implements the rules, that an SMT encoding preserves them, or that the same join handles loops, memory or exceptional effects beyond this fragment. This work leaves production VCG, general passification and SSA pipeline decisions open.

## Reproduction

Use Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and CPython 3.12.14. The [runner](NATIVE-VCG-TRANSFORMERS-01/check.py) checks the imported model file against exact LLMLang commit `476593d3fbfb856f378bd2292cc734c3f3363186`, compiles both Lean modules in a fresh directory and requires exactly the ten theorem reports in the [receipt](NATIVE-VCG-TRANSFORMERS-01/evidence.json). Three statements report the standard `propext` and `Quot.sound` axioms. The other seven also report `Classical.choice` from the forward proof. No new axiom or proof placeholder is admitted. The diagram was checked against the theorem routes. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-TRANSFORMERS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "$out/transformers-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/transformers-$seed.json" || exit 1
done
```
