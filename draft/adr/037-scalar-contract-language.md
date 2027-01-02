# ADR-037 — Define the scalar function contract language

- **Status** — Accepted
- **Accepted** — 2026-11-28
- **Date** — 2026-11-28
- **Amended** — 2026-12-14 (scalar outcome coverage and overlap diagnostics)
- **Scope** — Function contracts, predicate syntax, typed Contract IR, and proof obligations for `scalar-v1`
- **Related decisions** — [Formal verification backends](018-formal-verification-backends.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [MCP package authoring](031-llmlang-server-mcp-package-authoring.md) · [Composite language version](038-composite-language-version.md)
- **Design sources** — [Package manifest and table dumps](030-per-table-package-dumps.md) · [Function signature storage](033-function-signature-storage.md) · [RT-18 language versioning](../../research/packages-and-ecosystem/RT-18/LANGUAGE-VERSIONING.md)

The signature storage described here reflects the accepted v8 design.
[ADR-039](039-unified-compilation-and-contract-verification.md) specifies
the updated v9 contract and interface records.

## Context

[ADR-039](039-unified-compilation-and-contract-verification.md) replaces
the stored profile, contract signature, and contract identity described
here. [ADR-041](041-entry-point-process-cases.md) and
[ADR-042](042-fixed-width-integer-conversions.md) add process cases, fixed-width
types, and conversion policies to the rules below.

A coding agent needs to state what a function guarantees, inspect the exact
contract a caller relies on, and see why a proposed change violates it.
The draft server already implements a scalar contract checker and verifier.
This decision specifies that language at the SPG boundary so that the
meaning of a contract is shared by the editor, verifier, and report.

## Decision

[ADR-076](076-target-profile-capability-bitset.md) defines the edition-gated static rule `only_features` for any contract kind. Its canonical textual feature set participates in contract identity and is checked over the executable subject's exact reachable closure. It is not a scalar Boolean predicate or new rule in the historical `scalar-v1` codec below. Register the adopting rule and encoding before interpreting it in an edition.

Use a typed function signature and a set of rules. The signature has an
ordered list of distinct parameter names and their types, followed by a
success result type. The interface types are `I64` and `Bool`.
Both `put_function` and `put_contract` accept a `signature` string such as
`(left: I64, right: I64) -> I64`. Store that same canonical text without a
profile prefix. The empty parameter list is
`()`. Separate each parameter name and type with `: `, separate parameters
with `, `, and place a single space on each side of `->`. Use the same
parser that resolves stored function signatures. A contract
attached to an implementation must match its parameter names, order, types,
and result type. Identifiers follow `[A-Za-z_][A-Za-z0-9_]*` and exclude
Python keywords in the current parser. Parameter names also exclude
`result`, `quotient`, and the `builtin__` prefix.

Read the owning package's manifest `language_version` before parsing its
signatures. Use that version to select the applicable signature grammar and
type rules and to resolve the semantic context used by the signature digest.
The repository profile defines the physical encoding. For a dependency,
use the dependency's manifest. Reject missing and unsupported language
versions. A verifier can separately identify the subset it supports and
version its IR and reports.

RT-18 models a language version as ordered component revisions for syntax,
core semantics, the type system, effects and execution, and modules and
packages. This decision needs an exact language definition selected at the
package boundary. It leaves the component tuple encoding and compatibility
rules to the language versioning work. Repository profile v8 reads the composite language version and registry digest
from the manifest. The v6 and v7 migration rebuilds affected signature rows
and references.

| Rule kind | Required fields besides `kind` | Meaning |
| --- | --- | --- |
| `requires` | `predicate` | Defines which inputs the caller may supply. |
| `ensures` | `predicate` | Constrains the successful result for admitted inputs. |
| `error_declaration` | `error_label` | Declares one named error outcome. |
| `error_guard` | `error_label`, `predicate` | Constrains when an already declared error is allowed. |

A predicate is a Boolean expression string or a JSON Boolean.
Preconditions and error guards can read parameters. Postconditions can
also read `result`, with the type specified by the signature. Each group
of predicates is a conjunction. An empty conjunction is true. A declared
error without guards is allowed throughout the input domain. When its
guards hold, the error is permitted. The implementation can also succeed
if its result satisfies the postconditions. Outcomes consist of either a
typed success value or a declared error label without a value.

### Predicate expressions

| Form | Operands | Result |
| --- | --- | --- |
| Integer literal | Decimal digits, with optional digit separators | Mathematical integer |
| `True`, `False` | Boolean literals | `Bool` |
| Parameter, `result` | Name in scope | Mathematical integer or `Bool` |
| `-x` | Integer | Integer |
| `x * y`, `x + y`, `x - y` | Integers | Integer |
| `quotient(x, y)` | Integers | Integer |
| `<`, `<=`, `>`, `>=` | Integers | `Bool` |
| `==`, `!=` | Two operands of the same sort | `Bool` |
| `not`, `and`, `or` | Booleans | `Bool` |

Parentheses group expressions and delimit quotient arguments. Precedence
from strongest to weakest is literals, names, groups and quotient calls,
unary minus, multiplication, addition and subtraction, comparisons,
`not`, `and`, then `or`. Binary arithmetic at the same precedence
associates to the left. A comparison chain is a conjunction of adjacent
comparisons, so `0 <= x < 10` means `(0 <= x) and (x < 10)`. The expression
checker rejects names outside the clause scope, mismatched operands, and
other expression forms. The current checker uses a native expression parser
with a restricted set of checked nodes. The table specifies the expression
forms of this profile.

Values of type `I64` at the function boundary range from `-2^63` through
`2^63 - 1`. Predicates interpret these values and all intermediate
arithmetic as mathematical integers. The total function `quotient`
truncates toward zero and returns zero when its divisor is zero. Program
arithmetic remains checked and can produce `ArithmeticOverflow` or
`DivisionByZero`. Predicate evaluation has no program side effects.

#### Scalar contract quality before body verification

A guard permits an error. To require `DivisionByZero` at a zero divisor,
require a nonzero divisor for success while still admitting zero as input.
For `(left: I64, right: I64) -> I64`, restricting the dividend to
nonnegative values also excludes the signed minimum divided by minus one.

```json
[
  {"kind":"requires","predicate":"left >= 0"},
  {"kind":"ensures","predicate":"right != 0 and result == quotient(left, right)"},
  {"kind":"error_declaration","error_label":"DivisionByZero"},
  {"kind":"error_guard","error_label":"DivisionByZero","predicate":"right == 0"}
]
```

In a profile adopting these checks, analyze each scalar contract in its
provided, public or caller-required role after type-checking its rules
against the resolved signature and before proving body conformance. A rule
set without a resolved signature has no quality verdict. Use only the typed
input and result domains and the contract rules, independently of any
implementation. The initial analysis covers Boolean and fixed-width
integer predicates with the four rule kinds `requires`, `ensures`,
`error_declaration` and `error_guard`.
Other rules retain their own checks. If an unmodeled rule may change these
domains or outcomes, report the affected analysis as `UNSUPPORTED`.

Let `P(x)` conjoin the preconditions on a typed input tuple, `S(x,r)` the
postconditions on a typed success result, and `G_e(x)` the guards of
declared error e. Each empty conjunction is true. Let `V(x)` mean that
some representable result r satisfies `S(x,r)`. The disjunction of guards
over no declared errors is false. Use mathematical predicate arithmetic
while enforcing the boundary types, including the range of r.

| Check | Question | Consequence in the adopting profile |
| --- | --- | --- |
| Inhabited domain | Does any x satisfy `P(x)`? | Required. Reject a proved empty domain. |
| Outcome coverage | Does every x satisfying `P(x)` satisfy `V(x)` or at least one `G_e(x)`? | Required. Reject a confirmed gap. |
| Success and error overlap | For each e, can `P(x) and S(x,r) and G_e(x)` hold? | Report a witness for each confirmed overlap as a warning. |
| Multiple errors | For each distinct pair e, f, can `P(x) and G_e(x) and G_f(x)` hold? | Report a witness for each confirmed overlap as a warning. |

Bind diagnostics to the candidate revision, contract role and hash, resolved
signature, language semantics, check and relevant rule identities. For an
overlap, replay the input and both permitted outcomes against the typed rules.
For a gap, confirm the input passes the preconditions, every error is excluded
and **no** typed result satisfies the postconditions. One unsuccessful result
cannot establish a gap. Report an empty domain without inventing a witness.
An inconclusive query, timeout or unconfirmed witness yields `UNKNOWN`.
Neither sampling nor a failed witness search proves coverage.

Use the same checks in `verify_workspace` and `commit_workspace`. Failure,
missing evidence, `UNKNOWN` or `UNSUPPORTED` for a required check prevents
publication. Report inconclusive advisory checks separately. Intentional
alternatives remain legal without a waiver. Never rewrite a rule, narrow a
precondition or impose error priority to clear a warning. These checks do
not establish agreement with user intent, uniqueness of a successful value,
termination, body conformance or refinement. This design adds no stored
rule, hash input or historical admission requirement. Support for the
additional checks requires verifier integration.

### SPG representation and Contract IR

Use the existing `CONTRACTS` and `CONTRACT_RULES` tables with the following
logical fields for `scalar-v1`.

| Table | Column | Type and constraint |
| --- | --- | --- |
| `CONTRACTS` | `contract_hash` | Hash and primary key. |
| | `contract_kind` | String equal to `function`. |
| | `profile` | String equal to `scalar-v1`. |
| | `typed_signature` | Required canonical signature string, interpreted under the package's manifest language version. |
| | `state_signature` | Optional typed state signature, absent for this profile. |
| | `user_request_texts` | List of strings. May be empty. |
| | `review_records` | List of review metadata records. May be empty. |
| `CONTRACT_RULES` | `contract_hash` | Hash and foreign key to `CONTRACTS.contract_hash`. First component of the primary key. |
| | `rule_hash` | Hash and second component of the primary key. |
| | `kind` | Required rule kind from the rule table above. |
| | `error_label` | Identifier string present only for declarations and guards. Labels are declared once per contract. |
| | `predicate` | Boolean or expression string present for `requires`, `ensures`, and `error_guard`. |
| | `check_boundary` | Optional state check boundary, absent for this profile. |

The server hashes each rule's `kind` and applicable payload fields
using the `llmlang-server-rule-v1` domain. The contract hash covers an
object with `profile`, the canonical string `signature`,
`language_version`, `language_component_registry_digest`, and `rules`.
The rules are a lexicographically sorted array of distinct rule hashes. It uses the
`llmlang-server-contract-v1` domain. Both are lowercase hexadecimal SHA-256
digests over the bytes `llmlang-spg-content/v1\0` followed by compact UTF-8
JSON of `{"key":DOMAIN,"content":OBJECT}`, with object keys sorted
recursively and array order preserved. Here `\0` denotes a single zero
byte. The `profile` field scopes the contract to its rule semantics and is
separate from the signature text. Duplicate rules in a Change Set are rejected. Metadata and rule
submission order have no effect on the contract hash. Predicate spelling
participates in SPG identity. Equivalent predicates can have different SPG
hashes even when they lower to the same checked expression.

Lower the checked rules to `llmlang-contract-ir/scalar-v1`. This is the
proof input and can be reconstructed from the signature and rules.

| IR object | Required fields |
| --- | --- |
| Contract | `schema` with value `llmlang-contract-ir/scalar-v1`, ordered `parameters` as `{name,type}` objects, `returns`, `requires` and `ensures` as lists of Boolean terms, and `errors` as a map from declared labels to lists of Boolean guard terms. Interface types are `I64` or `Bool`. |
| Literal | `op: "literal"`, `type` (`Bool` or `Int`), and `value` (JSON Boolean or a decimal string for `Int`). |
| Variable | `op: "variable"`, `type` (`Bool` or `Int`), and `name` in clause scope. |
| Operation | `op`, `type` of the result, and ordered `args`. Use `not` and `negate` for unary operators, `and` and `or` for two or more Boolean terms, and the predicate spelling for the remaining binary operators, including `quotient`. |

The lowering maps `I64` operands to `Int` terms, flattens nested
conjunctions or disjunctions of the same kind, and expands comparison
chains. The verifier separately enforces the interface range. Contracts in
reports are keyed by the SPG contract hash for navigation to the exact rules.
The derived IR requires no new package tables or record columns.

### Verification and publication

The implementation pins its **provided** contract. An interface pins its
**public** contract. A direct call pins both the callee implementation and
the **required** contract its caller assumes. All three roles can refer to
the same contract.

1. For every admitted input, the body must produce an outcome allowed by its
   provided contract.
2. For each selected export and exact call dependency, the public or required
   input domain must imply the provider's precondition. On that domain,
   every outcome admitted by the provided contract must satisfy the public
   or required contract.
3. At each call, the actual arguments must satisfy its pinned required
   precondition. The caller may assume the guarantees of that contract for
   the call's outcome.
4. The verifier must establish that each checked input domain is inhabited.
   An empty domain rejects verification.

`apply_change_set` checks and resolves candidate rules before advancing the
revision. The current legacy Boogie and Z3 route checks the resulting obligations; the target route is the native VCG and direct SMT adapters under [ADR-082](082-native-verification-ir-and-vcg.md). The server
independently replays candidate counterexamples. A timeout,
unsupported check, or missing proof has insufficient evidence for
publication. `verify_workspace` previews the exact revision, and
`commit_workspace` runs the same verification again before publication.

```mermaid
flowchart LR
    A["Signature and rules in SPG"] --> B["Resolve names and check types"]
    M["Owning package manifest language_version"] --> B
    B --> C["Typed Contract IR"]
    C --> Q["Contract quality in the adopting profile"]
    Q --> R["Revision-bound report"]
    Q --> D["Typed obligations and verification route"]
    P["Function bodies and exact call pins"] --> D
    D --> R
    D --> E["Replay candidate counterexamples"]
    P --> E
    E --> R
    R --> G["Commit decision for the verified revision"]
```

The diagram follows one revision through the adopting verifier. Earlier
profiles proceed from typed IR directly to their proof obligations.
Each contract reference resolves to its exact SPG rules. Confirmed failures
identify the function and violated contract so an agent can revise either.

## Alternatives and consequences

A host-language assertion would reuse executable expression syntax and its
machine arithmetic. Mathematical predicates keep specifications total and
let a rule describe overflow or division errors explicitly. Free-form prose
can accompany contracts as request metadata. Typed rules define the proof
obligations.

The original scalar implementation verified finite bodies with acyclic direct
calls. Its workspaces were in memory and its native profile lacked a
behavioral verifier. State contracts retain their own typed
signatures and check boundaries. Extending this expression language to
memory, effects, recursion, or native providers requires a separate decision
about their semantics and evidence.

## Implementation validation

The MCP integration test checks type errors at edit time, typed IR for
comparison chains, checked arithmetic outcomes, and exact callee pins.
It exercises body conformance, provider refinement, call precondition
failures, and independent counterexample replay at commit time. The
language reference and server guide document the authoring syntax and
report shape. [MCP test](../build/server/tests/mcp_e2e.py) ·
[Language reference](../docs/lang.md#contract-rules) · [Server guide](../docs/server.md)

To validate the signature encoding, verify that function and
contract signatures round-trip without a profile prefix, that dependency
signatures use their owning manifest, and that unknown language versions
are rejected before interpreting signatures. Check migrated graph references
and recovered types against the original packages.

For the adopting quality checks, run the following cases through verification
and commit on the same candidate revision.

- Remove `right != 0` from the example postcondition. The input `(1, 0)`
  permits both success with zero and `DivisionByZero`. Expect a warning
  with a valid witness. Restoring the clause excludes success on zero.
  Reject a mutated body that returns zero on that path under the strict
  contract. Keep `(7, -2)` successful with result `-3`.
- Check a contradictory precondition, an unguarded declared error and two
  simultaneously allowed labels. Reject the empty domain and keep overlaps
  advisory. An error-only contract with `ensures False` and one unguarded
  error has full coverage.
- Apply `ensures result == 256` without errors to otherwise identical
  signatures returning `U8` and `U16` in an edition admitting both. Only
  the first has a gap. Check that evidence for the second cannot mask it.
- Force a timeout and an unsupported query separately. Verify that neither
  can satisfy a required check and that an advisory timeout alone cannot
  block an otherwise valid publication. Preserve the previous snapshot on
  rejection.
