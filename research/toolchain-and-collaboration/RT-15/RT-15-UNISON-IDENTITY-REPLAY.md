# RT-15 — Rename, recursion and replacement across identity models

PLAN §1.5 asks which identity rules from other systems transfer to LLMLang. This experiment runs one Unison release against namespace renaming, mutual recursion and provider replacement. It compares those observations with LLMLang's accepted immutable call rules and a separate Toolchain replay of the same scalar provider change. It evaluates semantic identities and dependency propagation in small fixtures.

A **component** is a set of mutually reachable definitions. Unison identifies the members of a recursive component by a shared hash and a member position. The fixture starts with a left provider that returns 3, a guarded caller that otherwise returns 7, and two mutually recursive parity terms. It renames the provider and one recursive member, reauthors the functions in a different order with fresh parameter names, replaces the provider with a term returning 4, then changes one recursive member's decrement step. A separate control makes the two recursive bodies structurally symmetric. The two source transcripts are available as [rename and replacement](UNISON-IDENTITY-01/identity.md) and [symmetric recursion](UNISON-IDENTITY-01/symmetric.md).

```mermaid
flowchart LR
    N["Namespace name"] --> M["Immutable term reference"]
    M --> H["Component hash"]
    M --> I["Member position"]
    S["Provider replacement"] --> A["Namespace advances"]
    A --> D["UCM update rewrites named dependent"]
    S --> E["LLMLang creates new provider ImplHash"]
    E --> P["Direct pin retains prior provider"]
    E --> B["Explicit interface rebind refreshes evidence"]
```

The upper path explains the two observations recorded from UCM. A namespace entry can be renamed while the reference stays equal. Changing a recursive component can alter its shared hash. The lower paths compare advancing a provider through Unison's update command with the two binding boundaries in LLMLang.

| Case | Unison 2.0.2 observation | LLMLang comparison |
| --- | --- | --- |
| Rename provider and recursive member | All four term references remain equal after the namespace moves. Reauthoring with renamed parameters and reversed member order also retains all four references. | The accepted model separates an immutable implementation from a qualified public name. A name change still needs interface, catalog and compatibility handling. No LLMLang recursive-group or names-only workflow was executed in this replay. |
| Replace scalar provider | The provider and the automatic rewrite of its caller get new references. The watch changes from `(3, 7, true, false)` to `(4, 7, true, false)`. The reported dependent of the provider is the caller. | The [Toolchain replay](../../semantic-representation/RT-06/RT-06-SERVER-CALL-REPLAY.md) preserves the prior exact pin and updates the selected provider edge under an explicit rebind. The pinned branch still returns 3 in the explicit-pin projection. The qualified-call native build in that fixture fails. |
| Edit one member of a recursive component | Both member references get a new shared hash. Both nonrecursive references stay equal. The watch becomes `(4, 7, false, false)`. | ADR-020 leaves recursive-group canonicalization open. The experiment motivates a component identity candidate and a requirement to retain distinguishable member identities when they affect semantics. |
| Make both recursive members symmetric | UCM exits with status 1 and reports it could not completely order the component (E253299). | A proposed canonicalizer needs a specified response to symmetric structure. Rejecting a component safely, encoding equivalence classes with a defined member access rule, and using a stable identity outside the computed hash are candidate responses with different usability and history-dependence costs. |

The bounded evidence favors preserving distinct identities for implementation contents, public names, and binding. The UCM propagation behavior is tied to the `update` command and its ability to rewrite this dependent. It does not establish content equality across independent compilers or equivalent source algorithms. Importing a recursive-component technique also requires a declared typed boundary, a rule for symmetry and a proof or independent check that canonical ordering preserves member references. Compatibility still depends on the caller-required and provider-provided contracts and on applicable evidence. The broader §1.5 synthesis, including cross-system encoding alternatives and LLMLang recursive cases, remains open. [Accepted ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) · [Prior-art comparison](RT-15-PRIOR-ART-IDENTITY-AND-STORAGE-COMPARISON-2026-11-23.md)

## Reproduction

Use CPython 3.12.14 and the x86-64 Linux [UCM release archive](https://github.com/unisonweb/unison/releases/tag/release%2F2.0.2), SHA-256 `fbac62b4ef3938a35f18e75d6af2548836e8967ec5c91cddf0502f95816823fe`. The [runner](UNISON-IDENTITY-01/run.py) checks the binary hash, uses isolated empty codebases, turns off JIT and imports only builtins. It replays three observed tuples against independently evaluated finite recurrences and checks the identities and dependency witness at the specified transitions. The [ledger](UNISON-IDENTITY-01/evidence.json) preserves 20 exact term references, three watch outputs and the negative control. Both hash seeds reproduce that ledger byte for byte.

```sh
fixture=research/toolchain-and-collaboration/RT-15/UNISON-IDENTITY-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" /path/to/ucm > unison-identity.json
cmp "$fixture/evidence.json" unison-identity.json
```

The diagram was checked against the term and binding observations. GitHub rendering remains unverified.
