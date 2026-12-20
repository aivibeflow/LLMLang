# Research Scenario 32 — Canonical Typed Relational Query IR

**Status:** Python typed query IR, SMT-LIB renderer, deterministic version-2 JSON exporter, and 30 focused tests pass. Lean version-2 decoder, parser-state binding, independent factor-pair construction, and adversarial fixtures are implemented. [Section 9](#9-parser-state-bridge-sketch-superseded-by-compiled-prototype) records pinned CI for the compiled bridge. [Scenario 34](RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md) supplies the follow-up source correspondence for its admitted Int/Bool fragment.

**Date:** 2026-11-17  
**Depends on:** Scenarios 29–31.  
**Question:** What intermediate representation is needed so that one canonical relational query can drive independent SMT-LIB and Logos proof-term generation without making rendered text the semantic source of truth?

## 1. Executive conclusion

Scenario 30 requires one canonical Relational Query IR to feed two independent outputs:

1. SMT-LIB QF_LIA text for cvc5.
2. An expected Logos Term AST for exact CPC-assumption binding.

The first Scenario 31 prototype emitted SMT-LIB directly from strings and hashed a dictionary of rendered fragments. That was useful for testing the narrow fragment, but it was not yet a typed canonical query IR and could not serve as a clean shared source for an independent Logos-Term renderer.

**Selected direction:** use a small immutable, typed expression tree and a typed relational-query record. Each backend is a separate renderer over this same structure. The IR itself contains no SMT-LIB snippets and no Logos-specific structures.

## 2. Implemented representation

New module: src/qf_lia_ir.py.

- Term(op, sort, args, atom) — typed expression node.
- Declaration(name, sort) — explicitly declared Bool/Int constant.
- RelationalQuery(factor, declarations, factor_difference, observations_differ, observation_contract) — canonical per-factor product-program query.
- render_smt2(query) — deterministic SMT-LIB QF_LIA renderer.

The profile builder in src/qf_lia_profile.py constructs the typed IR first, then calls the SMT-LIB renderer. Each FactorQuery retains the typed query object, its canonical digest, the exact SMT-LIB text, and the SHA-256 digest of those exact bytes.

## 3. IR-level restrictions

The renderer validates the entire query before producing output:

- declarations have unique generated identifiers and only Bool/Int sorts;
- every symbol is declared with the same sort used at its occurrence;
- terms are well-typed;
- only the supported Bool/Int operators are accepted;
- multiplication must have an integer-literal operand;
- all assertion roots are Boolean;
- no strings, quantifiers, arrays, uninterpreted functions, or unknown nodes are representable by the accepted term grammar.

The profile builder still performs source-AST validation and constructs the paired executions. The renderer is a second fail-closed boundary: it does not assume that every caller constructed a valid query object.

## 4. Why this is better than a text-first representation

A text-first design makes it difficult to establish that:
- two output backends received the same semantic query;
- a parsed proof assumption corresponds to a specific query term;
- a query digest commits to operator and sort structure rather than only to a serialization convention;
- a backend has not silently widened the accepted fragment.

The typed IR allows:
- a deterministic canonical structural digest;
- a separate exact-byte digest for each rendered artifact;
- an independent Logos-Term renderer in the future;
- backend-specific validation without letting backend syntax leak into the source representation.

A shared IR does not prove either renderer correct. It only gives both renderers the same explicit input. Formal correspondence theorems remain necessary.

## 5. Validation performed

The focused QF_LIA tests now cover:
- acceptance and rendering of linear Int/Bool queries;
- branch ite construction;
- paired input sharing;
- selected-state observations;
- pure function inlining;
- literal multiplication, including zero and negative constants;
- rejection of nonlinear multiplication both in the source AST and directly in a malformed query IR;
- query-IR type and renderer-source identity;
- deterministic query and byte digests;
- unsupported sorts, operators, effects, recursion, and malformed program shapes.

Latest confirmed focused run: **27 tests passed**. Python compileall passed. The tests were executed locally against a compatibility fixture reproducing the repository's formal_core AST dataclasses and exception interface; a full repository checkout and full prototype suite were not available. No cvc5 solver or Logos checker was invoked.

## 6. Remaining obligations

The following pieces are implemented, but their coverage and proof strength must not be overstated:

- The pinned Logos source API has been audited.
- The Lean parser-state bridge retains the final declaration state and compares assumptions with ordinary `Eo.parseProof` on the current fixtures.
- The declaration binder resolves names to exact parser-assigned UConst nodes and rejects duplicate, extra, missing, ambiguous, and wrong-sort declarations.
- A typed Lean query AST and independent Eo.Term renderer compile.
- Native structural equality tests pass for reflexive equality, a compound arithmetic expression, and a compound Boolean expression.

Remaining work:

1. Expand exact structural AST tests across every accepted constructor and edge case, including subtraction, unary negation, ite, and multi-operand Boolean forms.
2. Establish parser-path equivalence for the entire accepted CPC subset, not only the current fixtures; explicitly reject declarations and command forms outside that subset.
3. Implement a strict Lean-side decoder for the canonical typed query IR, with schema, sort, declaration, and operator validation. The decoded source names must be resolved only through the parser-state-derived bindings.
4. Prove in Lean that the generated expected Eo.Term has the intended SMT semantics.
5. Establish that the Python SMT-LIB renderer and Lean Logos-Term renderer denote the same canonical query.
6. Bind the complete parsed CPC assumption list to the expected terms by native structural equality.
7. Prove the product-program query corresponds to the typed LLMLang program semantics.
8. Bind source digests, renderer versions, solver/checker identities, and exact artifacts into a signed evidence manifest.

Until these obligations are met, the output remains QF_LIA_CANDIDATE_QUERIES. Neither a solver UNSAT answer nor a Logos-checked CPC proof can yet become a program-level PROVEN result.

## 7. Next implementation step

The parser-state wrapper, exact declaration binding, typed Lean query AST, and independent Eo.Term renderer are implemented and CI-validated. A strict Lean decoder for the versioned canonical JSON envelope has now been added. It enforces exact field sets, typed atoms, exact operator arities, identifier syntax, declaration uniqueness, and the linear-multiplication restriction. Adversarial fixtures cover malformed leaf atoms, empty symbols, non-null operator atoms, invalid factor/declaration identifiers, unknown schema versions, unknown fields, and nonlinear multiplication. The adversarial decoder and CPC-assumption tests passed in Lean CI run [44180154227](https://github.com/aivibeflow/LLMLang/actions/runs/44180154227) on commit `121612be622ce0c8f0e31b28d1cba7ef17bce6ea`. The intended trust boundary is: decode independently in Lean, resolve declarations only through parser-state-derived UConst bindings, then compare the complete parsed assumption list by native structural equality. Do not create a Python approximation of Lean structural equality and do not normalize parsed proof assumptions.


## 8. Pinned Logos API audit notes

The source audit was performed against commit cf18742973861b3718d04c5f25775448098ff474, not against an unpinned branch.

- Eo.Term includes Boolean, Numeral, UConst, Var, UOp, and Apply constructors.
- The parser's declare-const path calls declareSymbol; non-sort declarations are assigned sequential UConst IDs via mkUConst (ufCount + 1).
- The parser's @var macro constructs Term.Var (Term.String name) type for bound variables. It is not the representation used for declared SMT constants.
- The Eo-to-SMT translation maps Term.UConst to SmtTerm.UConst using the sequential identifier and mapped sort; Term.Boolean and Term.Numeral map to their corresponding SmtTerm literals.
- The audited operator mappings include ite, not, or, and, eq, plus, neg, mult, lt, and leq, represented by nested Term.Apply nodes headed by Term.UOp.
- Eo.parseProof returns the parsed top-level assumption list and proof command list. The public return value does not include the parser's name-to-UConst symbol table.

This means a Logos-Term renderer can build the expected formula structure, but it cannot safely assign UConst indices from query-IR declaration order unless the proof artifact's declaration sequence is independently shown to be identical. That is a proof-binding requirement, not a formatting detail.


## 9. Parser-state bridge sketch (superseded by compiled prototype)

The pinned parser exposes the following relevant contracts:

- ParserM T is StateT (State T) (Except String).
- parseCommands returns the parsed assumptions and command list.
- State stores ufCount and terms, where declared constants are represented by UConst nodes.
- parseProof currently uses run' internally and discards this final state.

A downstream Lean wrapper can preserve it by running parseCommands directly:

```lean
def parseProofWithState (proof : String) :
    Except String (List Eo.Term × Eo.CCmdList × Logos.Parser.State Eo.Term) := do
  let sexps ← Sexp.Parser.manySexps!.run proof
  let initial := {
    Logos.Parser.State.ofOps Eo.parserConfig.ops with
      macros := .ofList Eo.parserConfig.macros
  }
  let ((assumptions, commands), finalState) ←
    (Logos.Parser.parseCommands Eo.parserConfig sexps).run initial
  return (assumptions, commands, finalState)
```

This source-level sketch is superseded by the compiled implementation in `PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/`. CI currently verifies agreement between the state-preserving parser path and ordinary `Eo.parseProof` on the exercised fixtures, and checks exact state-derived bindings. The current tests do not yet constitute exhaustive equivalence over the full accepted QF_LIA CPC grammar.


## 10. Canonical JSON wire envelope (version 2)

The Lean decoder now defines the intended interchange shape. The envelope is UTF-8 JSON with exactly these top-level fields:

- `schema`: the literal `llmlang.qf_lia.relational-query/2`;
- `factor`: non-empty source-level factor name;
- `factor_left` and `factor_right`: distinct references to the generated selected-factor declarations; the left name ends in `_L`, the right in `_R`;
- `declarations`: array of objects with exactly `name` and `sort` (`Int` or `Bool`);
- `factor_difference` and `observations_differ`: recursively typed term objects;
- `observation_contract`: non-empty contract identifier.

Every term object has exactly `op`, `sort`, `args`, and `atom`. Literal and symbol nodes use an integer, Boolean, or string atom respectively and an empty argument array. Composite nodes use `atom: null`. The decoder rejects unknown/missing fields, unknown schema versions and operators, wrong sorts, malformed arities, duplicate declarations, invalid identifiers, malformed leaf atoms, non-null composite-node atoms, and nonlinear multiplication. It does not coerce values.

The Python exporter emits this exact version-2 envelope and validates declaration closure, equal factor sorts, the unique selected _L/_R pair, and the exact factor-difference shape before serialization. Lean independently decodes and checks the envelope. These checks validate the exercised wire and binding boundary, not source-to-query correspondence.


## 11. Factor identity binding: version-2 implementation

Version 1 left a gap: Lean accepted any decoded Boolean term as factor_difference if the CPC proof repeated it. The source-level factor label did not constrain the selected pair.

Version 2 makes the pair explicit:
- factor_left and factor_right name the two selected-factor declarations.
- Both must resolve through the retained Logos parser state to declared Bool/Int constants.
- Both declarations must have the same sort and be distinct.
- The canonical generated pair has the _L and _R roles; the query must contain exactly this one paired declaration set.
- Lean independently constructs not (= factor_left factor_right) from the parser-state-bound terms.
- Lean renders decoded factor_difference separately and requires native structural equality with its independently constructed term.
- Only then does Lean compare the complete ordered CPC assumption list against the expected factor and observation terms.

The Python exporter emits the explicit references and performs matching fail-closed shape validation. Adversarial fixtures cover an undeclared substituted symbol, left/right permutation, a wrong CPC declaration sort, legacy /1 schema rejection, and missing/extra/reordered CPC assumptions. Python tests additionally reject malformed factor-pair IRs and wrong-sort pairs.

This closes the factor-pair construction gap for the exercised fixtures. It does not prove the Python source-to-query encoder semantically correct, prove that factor metadata corresponds to the user's intended source-level variable, or establish source-program-to-query semantic correspondence.