# Parsed Boolean assertions and complete row replay

This development harness addresses the evaluator premise of the
[production row proof](../../BOOLEAN-ROWS-01/REPORT.md). It applies to
[the Boolean checker](../../../../../draft/src/server/boolean_certificates.rs)
at `e6e790707fa9339bcc724f8475091c338e478392`. It leaves the
[historical trace protocol](../protocol.md), pins and evidence unchanged.

## Composed success theorem

Run this entry point from the repository root with VERUS pointing to the
[pinned Verus executable](../../BOOLEAN-ROWS-01/protocol.md). It checks
the components in a single crate. The other commands below describe
earlier, narrower development harnesses.

```sh
d=research/formal-verification/RT-07/BOOLEAN-SUBTERMS-01/correspondence
python3 -B "$d/compose.py" "$VERUS"
(cd "$d" && python3 -B -c 'import compose; print(compose.harness())')
```

**Claim.** Given the string order and token sequence premises below,
if [checked](compose.rs) returns a query, its assertion trees cover the
entire ASCII wire of at most 8192 bytes under the original Boolean
grammar. Its distinct, legal declarations determine the variable
indices. The key is the exact 64-byte payload prefix. For every Boolean
assignment there is a matching row, and the byte for that row selects
an existing false assertion. No assignment satisfies all assertions.

[The generator](compose.py) joins the two source extractions using one
Term, Query and validity predicate. The query checker consumes the
actual returned parser value. Its contract supplies the refutation
premise of the assignment lemma. This establishes a success implication
for the translated replay path. It makes no completeness claim.

[The spacing proof](spacing.rs) inducts over arbitrary character
sequences. Padding each opening parenthesis and then each closing
parenthesis with spaces before splitting produces the same sequence
as recognizing each parenthesis directly. Both scans split on the five
ASCII whitespace bytes 9, 10, 12, 13 and 32. Vertical tab stays in a word.
The combined harness extracts the wire guard and restores the identifier
checks omitted in the standalone token proof. It proves an initial ASCII
letter followed by ASCII letters, digits or underscores. The cursor
returns the head of the unread suffix on peek and next. Only next removes
it, and exhaustion persists.

**Trust boundary.** The two explicit preconditions are `ordered()` below
and `spells`, which requires the supplied slice to equal the specified
result of the two Rust replacements and ASCII split, in order, with no
empty words. The generator extracts both spacing targets and checks the
split call. Applying the theorem to Rust assumes those library operations
implement their specified effects, that `Peekable` obeys the same head
and tail laws on this fused iterator, and that iterating the byte slice
yields the same values as `str::bytes`. The Rust implementations of these
laws are outside the proof. The earlier translation and toolchain review
requirements still apply. Source lowering, digest identity, compilation,
#1069 extensions, Logos and hosted CI remain separate.

For independent development review, remove the outer closing-parenthesis
spacing operation from the generated input premise, or change the failed
row check to return the parsed query. In separate copies, each must fail
the success postcondition of `checked`. Keep the production files intact.

## Standalone evaluator check

Run from the repository root with the [pinned Verus distribution and
Rust toolchain](../../BOOLEAN-ROWS-01/protocol.md) and VERUS set to the
absolute path of its executable.

```sh
d=research/formal-verification/RT-07/BOOLEAN-SUBTERMS-01/correspondence
python3 -B "$d/prove.py" "$VERUS"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib boolean_certificates::
```

Inspect the annotated source before relying on the translation.

```sh
(cd "$d" && python3 -B -c 'import prove; print(prove.harness())')
```

[The generator](prove.py) takes the enum, evaluator, query fields and
check method from the server. It reuses the existing row annotations.
It names the iterator, predicate and result of each `all` and `any`
expression to expose their contracts. The same recursive call runs in
the predicate. The row callback gains argument and result types, a
contract and a ghost function passed to the row loop. Review these
substitutions and the trusted vstd contracts for strings, vectors,
closures and slice iterators. The checker uses Verus with
`--no-cheating`. The translation, Verus, vstd, Z3 and compiler remain
trusted.

## Proof obligations

* [Term::holds](spec.rs) interprets variables by shifting the row right.
  A bit-vector lemma relates this to the executable left-shift mask.
  Structural recursion covers constants, variables, negation, equality,
  implication and arbitrary conjunctions and disjunctions. The latter
  use universal and existential quantification over child indices.
  The iterator proof accounts for the first short-circuiting child and
  for exhaustion. Each recursive call must be on a smaller valid term.
* Given assertion trees whose variable indices are below eight,
  `Query::check` must discharge both callback premises. For every key
  and payload, acceptance is equivalent to the exact length, count
  bounds, key prefix and one in-range false selection per supplied row.
  No row in that interval satisfies all assertions.
* `encode` constructs a matching row for any Boolean assignment on
  zero through eight declarations. `refuted_assignment` uses the
  exclusion postcondition of `Query::check` when the supplied count is
  one shifted left by the number of declarations. The witness agrees
  on every declared bit and fails the conjunction of assertions.

The parser must still supply that count and map every variable to its
correct declaration below the count. A substitution during parsing can
produce a valid tree with a different meaning. Neither lexical decoding,
source lowering, digest or history identity nor executable correspondence
is established. The server tests cover the parser and replay boundary.
The archived [subterm controls](../DEVELOPMENT.md) retain their separate
purpose. For a development check of the proof boundary, substitute
`valuation & (1 << 0)` for `valuation & (1 << index)` in the generated
evaluator alone. Require a failed evaluator postcondition. A compiler
error would give no such assurance.

The separate [#1069 evaluator](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/boolean_certificates.rs)
adds exit-code disequality and conditional literals. Extending this
argument requires their semantics and a fresh review of the actual row
path. This harness does not change production code or establish coverage
of that branch.

This is development code without a registered repeat, held-out evidence
or hosted proof CI receipt. The [Logos verdict trust review](../../RT-07-LOGOS-RULE-TRUST.md)
still needs an exact rule and axiom disposition. SCW-35 through SCW-41
and the pinned CI evidence remain separate obligations. Certificate
source correspondence c4 remains open.

## Declaration order and valuation count

Run the separate [binding proof](parser.py) from the repository root with
the same Verus executable. The second command prints its complete input.

```sh
d=research/formal-verification/RT-07/BOOLEAN-SUBTERMS-01/correspondence
python3 -B "$d/parser.py" "$VERUS"
(cd "$d" && python3 -B -c 'import parser; print(parser.harness())')
```

The [template](parser.rs) extracts six expressions from the pinned server
file. It checks the declaration limit, empty map, capacity guard, insertion
and duplicate check, borrowed variable lookup and row count. The source
digest prevents applying the extraction to changed surrounding code without
review. The proof uses the actual `BTreeMap<&str, usize>` operations.

The ghost sequence records declaration order. The invariant `bound` relates
each position to its map entry and each key back to its position.
`declarations` composes the extracted steps over any sequence of names
after lexical checks. It succeeds exactly for at most eight pairwise
distinct names. A duplicate insertion can overwrite the old index before
returning an error. No invariant on a rejected map is claimed or needed.
`lookup` returns an index exactly when that position contains the queried
string, and every returned index is below the number of declarations.
Map iteration order plays no role. `count` proves the executable shift
equals the natural power of two, including the one row for zero names.
These are the index bound and count needed by the evaluator and
`refuted_assignment`. The two harnesses verify their contracts separately.

**Library premise.** `ordered()` requires the vstd comparison laws for
borrowed strings and comparison equality exactly when the character
sequences agree. This is an explicit premise of all four operations and
the sequence proof. It is not proved here. Review the pinned
[map specifications](https://github.com/verus-lang/verus/blob/7c69201dc9760da87be2306d74fc2f281a4fbf50/source/vstd/std_specs/btree.rs)
and Rust string order before using this conditional proof for admission.

**Parser context.** The sequence driver is a proof harness. The actual
[parser](../../../../../draft/src/server/boolean_certificates.rs#L43-L120)
accepts declarations only before its first assertion, checks each name
and sort before insertion, and exits on a duplicate. Assertions pass the
same map by shared reference through recursive calls. The variable arm
wraps the lookup result directly, after handling the two constants. These
connections are source review premises. The token proof below relates tokens
to this declaration prefix and shows that recursive parsing preserves the
indices and child order of the whole assertion tree. No conclusion follows
about malformed wire rejection in general or #1069's additional grammar.

To check the proof boundary, change only the generated insertion value
from `symbols.len()` to `0` or only the generated count from
`1 << symbols.len()` to `1 << 0` in separate copies. Require a failed
`declare` invariant postcondition or a failed `count` equality respectively.

The [existing binding workflow](../../../../../.github/workflows/logos-binding.yml)
pins Lean 4.36.0. It does not attest the archived Lean 4.34 rule audit.
SCW-34 still needs the actual upstream rule closure. SCW-35–38 cover
expression semantics, execution, source binding and malformed inputs.
SCW-39–41 require the relevant axiom audit, pinned hosted run and matching
published receipts. This local Verus proof supplies none of those receipts.

## Successful parses from a token slice

Use the same pinned tools. From the repository root, run the proof and
inspect the generated Rust with

```sh
d=research/formal-verification/RT-07/BOOLEAN-SUBTERMS-01/correspondence
python3 -B "$d/tokens.py" "$VERUS"
(cd "$d" && python3 -B -c 'import tokens; print(tokens.harness())')
```

[The generator](tokens.py) reuses the pinned binding extraction, the
production types and recursive parse body, and the evaluator's actual
`valid` predicate. It imports the map operations into the same verification
unit as the parser. [The recursive specification](tokens.rs) relates a
returned term to a half-open interval of input tokens. Every successful
call advances the cursor and returns a valid term. A leaf consumes one
token and resolves either a Boolean literal or the corresponding declared
name. For an application, a sequence of boundaries partitions the whole
operand interval into consecutive, nonempty child intervals. Each child
satisfies the relation at the next depth. The operator determines the
constructor, arity and order of these children. The relation stops at
depth 64 inclusive.

[The query invariant](query.rs) tracks a prefix of five-token Boolean
declarations followed by complete assertion spans. For a successful
result the spans reach the end of the input. There are at most eight
distinct declaration names, one to 256 valid assertion trees and exactly
two to the power of the declaration count rows. Every assertion uses
the same name sequence. This establishes the shape and bounds needed
by the separate evaluator proof for this translation. No parser
completeness or equivalence of refusal behavior is claimed.

### Review boundary

* Input is the slice produced **after** ASCII checking, parenthesis
  spacing and ASCII whitespace splitting. The proof does not verify
  those steps, the byte limit or identifier character checks. Omitting
  the character guards admits extra token sequences in the harness.
  Apply its success implication only after checking that the production
  guards passed. In particular an arbitrary token slice may contain
  punctuation in a name.
* Review the correspondence of the slice cursor to the production
  `Peekable` iterator. Peeking must leave the next token available,
  consuming it must advance once and exhaustion must persist. The
  cursor implementation is verified locally. The iterator substitution
  and the previously described `ordered()` string laws remain trusted.
* Verus rejects string literal patterns in this parser. The generator
  converts them to equality and length guards, extracts the operator
  body into `reduce`, and uses the checked lookup helper. The query
  template uses the extracted command guards and token operations.
  It moves the closing delimiter into each successful branch, checks
  the capacity inside `declare` after the sort, and replaces the final
  nonempty `then_some` with an early refusal. These translations require
  independent source review. No new server parser is installed.
* For proof development, swapping only the operands of the generated
  implication must break `builds`. Consuming the name but binding the
  command keyword must break the declaration position check. Neither
  change should be made to the production file.

The [newer #1069 parser](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/boolean_certificates.rs)
branches on literal comparisons before the Boolean argument loop.
An integration proof needs separate span rules for those atoms, signed
literal decoding and exit-code choices, including their flag bindings.
It must show that lookahead selects the correct equality grammar and
re-establish the evaluator and row contracts at that revision. The
source pin deliberately excludes that change. No Logos, hosted CI or
registry conclusion follows.
