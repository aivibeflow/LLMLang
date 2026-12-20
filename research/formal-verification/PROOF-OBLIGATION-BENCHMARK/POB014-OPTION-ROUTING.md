# POB-014 explicit option presence through ordinary native and verifier routes

- **Registry study:** `contract-corpus-routing`, criterion c3.
- **Experiment:** POB014-OPTION-ROUTING-01.
- **Baseline:** `4e83e8b1adfdd86ceccb1ecab65e0848e76400a5`.
- **Evidence:** Exact stored source, submitted scalar Boogie input and finite native comparison.
- **Decision status:** No option semantics or verifier policy changed.

## Question and method

[POB-014](cases/POB-014.json) supplies four abstract values.
They are an absent value and the three present payloads −1, 0 and 1.
This study compares an explicit `Option` value and a tagged
integer representation through the ordinary Toolchain. It asks
whether each exact source has a supported body and public
refinement route, and whether native execution preserves presence
under the missing-zero mutation.

The [preregistered protocol](POB014-OPTION-ROUTING-01/protocol.json)
defines the encoding. The C boundary returns −2 for absence, a value
outside the admitted payload range. Any present representative
keeps its original signed integer. In the typed candidate the tag
constructs a genuine language `None` or `Some(n)` and a match
eliminates that value. The scalar tagged candidate branches
directly on the tag. The mutant uses a guard on the `Some` case
that treats payload zero as absent.

| Test | Result | Exact boundary |
| --- | --- | --- |
| Resolve the three exact source bodies and strong contracts and compare their ordinary proof routes. | The tagged scalar body and public refinement are `VERIFIED`. Both are independently recorded. Typed elimination and the typed mutant each report two `UNSUPPORTED` obligations, and both mandatory commits return `VerificationFailed`. | Ordinary proof admission. The tagged form publishes, while no typed option proof is emitted. |
| Inspect the actual scalar body and refinement input. | The submitted Boogie file contains the declared tag/payload bounds, the absent and present assignments, and equal provider/public domain and guarantees. | One exact scalar query. The captured terms contain no encoding of the general `Option` type. |
| Check actual native returns against the independent finite oracle. | The typed and tagged forms preserve all four values at both O0 and O3. The faulty form conflates zero and absence at both levels. | Twenty-four native observations per replay from a separate plain-contract experiment. Its ordinary proof report is `NO_OBLIGATIONS` and its native output is `unchecked`. |

The [tagged query](POB014-OPTION-ROUTING-01/tagged.bpl) pairs
a body procedure that checks a real branch with a separate
refinement procedure. The latter checks domain inclusion and
guarantee preservation for the same explicit scalar predicates.
The strong scalar predicate admits both tags and all three payload
values, so it includes three equivalent representations of absent.
The native experiment chooses one absent representative for the
four exact abstract benchmark cases.

```mermaid
flowchart LR
    S["Exact typed Option and scalar tagged sources"] --> G["Strong presence and payload contract"]
    G --> Q["Ordinary proof report and publication gate"]
    Q --> T["Scalar verified and typed obligations unsupported"]
    S --> P["Separate ordinary plain-contract package"]
    P --> N["Observe native return for four abstract representatives"]
    O["Independent presence and value oracle"] --> N
```

The native fixture records the same bodies in different contracts,
so its implementation identities are kept separate. Successful
native observations supply finite behavior evidence and do not
admit either strong typed claim. In particular the mutation differs
only at `Some(0)`, and this difference is independently observable
despite both typed strong routes returning the same unsupported
diagnostic.

## Reproduction and limits

Use CPython 3.12.14 and the ordinary Linux x86-64 Toolchain built
from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, with the
[prior benchmark environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts).
The [runner](POB014-OPTION-ROUTING-01/check.py) checks exact input
and executable identities, captures the scalar proof input,
and checks all finite observations. The
[ledger](POB014-OPTION-ROUTING-01/evidence.json) records the
native artifact digests, obligations and proof dispositions.
The two seeded runs reproduce the ledger and submitted input
byte-for-byte.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB014-OPTION-ROUTING-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/$seed.bpl" > "$out/$seed.json" || exit 1
  cmp "$study/tagged.bpl" "$out/$seed.bpl" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

A future native run may have distinct whole artifact bytes.
Keep artifact identity and observations separate when comparing
on another checkout or host. The substantive scope is one
explicit representation, two proof paths and the named fault.
General typed option verification and the wider
[corpus-routing criterion](../../research-management/registry/stage-1.json)
remain open. The report records no timing measurements. Hosted
diagram rendering and separate technical review remain pending.
