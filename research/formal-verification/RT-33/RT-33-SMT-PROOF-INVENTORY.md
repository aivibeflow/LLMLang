# RT-33 solver and proof-format inventory

[SMT-01 and SMT-04](../../../plan-smt.md#a-research-and-formalization) ask which established tools and certificates support externally produced evidence for LLMLang. This study compares versioned public documentation, licenses and observed binary interfaces. It distinguishes documented availability, observed runtime verification and separately proved checker soundness. It covers the selected Boolean and scalar arithmetic routes. It makes no claim of proof export for every logic or independent implementation of solver search.

## Exact sources and binaries

The runner checks 19 independently recorded public Git blob identities as well as four original research receipts. It retrieves these upstream files from pinned commits and compares their byte digests. It queries the actual Z3 4.13.3, cvc5 1.4.2, CaDiCaL 2.1.2 and Carcara 1.2.0 executables. The binary help for cvc5 lists `none`, `dot`, `alethe` and `cpc` for `--proof-format-mode`. The help is written to stderr and exits 1 for that option on this build. It does not advertise LFSC through that interface.

| Tool or source | Pin and scope |
| --- | --- |
| Z3 | 4.13.3 release, `54d30f26f72ce62f5dcb5a5258f632f84858714f`, MIT source license. The pinned executable was used for differential search on the frozen scalar queries. |
| cvc5 | 1.4.2 release, `282d5e0c84baf49c780704c532f87ba66d8b513d`, modified BSD source license. The selected binary copyright report separately identifies LGPLv3 GMP and LibPoly dependencies. |
| CaDiCaL and Lean | CaDiCaL 2.1.2, MIT text, paired with the standard LRAT checker at Lean 4.36.0. The proof of soundness refers to an exact CNF and action array. |
| Carcara | 1.2.0, Apache 2.0, documents Alethe checking and elaboration with the original SMT-LIB problem. |
| Ethos, Logos and SMTCoq | Pinned sources document Eunoia checking or proof-witness intake. Logos and Lean have checked or audited artifacts in this repository. The Ethos and SMTCoq entries are source observations. SMTCoq's repository records CeCILL-C. |
| veriT | The pinned Isabelle integration source identifies its `verit-2026.05` component and upstream tarball. The upstream site and Git endpoint returned CONNECT 403 in the current executor. The veriT engine, exact upstream archive contents and license remain unverified here. |
| DRAT-trim and LFSC | Pinned public checker sources. DRAT-trim has MIT license text and expects DIMACS plus a proof. LFSC uses a modified BSD license text and a checker with its own signature and proof inputs. |

The [pinned source list](SMT-PROOF-INVENTORY-01/pins.json) and [machine receipt](SMT-PROOF-INVENTORY-01/evidence.json) contain exact repository and binary revisions, source excerpts, tool hashes and previously measured fixture identities. A source license alone does not identify the license obligations of a particular assembled binary. The cvc5 executable report shows why deployment would need the actual dependency set.

## Format and trust boundaries

```mermaid
flowchart LR
  Input[Exact query and assumptions] --> Tool[External solver]
  Tool --> Format[Certificate in a selected format]
  Input --> Bind[Check exact assumptions or clauses]
  Format --> Bind
  Bind --> Check[Check rules and final contradiction]
  Check --> Policy[Apply the checker proof and runtime trust policy]
```

The diagram describes a common admission sequence. Each format needs its own exact input relation and parser. A successful external search result has a different evidence class from a checked proof. An adopted rule such as an explicit CPC trust step could otherwise assert an arbitrary formula. The selected policy treats unchecked or unsupported proof steps as unclosed.

| Format | Binding and proof distinctions | Evidence in this research line |
| --- | --- | --- |
| LRAT | Check exact DIMACS clauses, learned clause hints, clause identity and active deletions. | [Lean baseline](RT-33-LRAT-CHECKER-BASELINE.md) closes three text RUP-only proofs and refuses corrupted, incomplete and swapped inputs. |
| DRAT | Check against exact DIMACS. The trace does not supply the same explicit antecedent lists as LRAT. | [Pinned reference checker](https://github.com/marijnheule/drat-trim/blob/2e3b2dc0ecf938addbd779d42877b6ed69d9a985/README.md) inspected. The [matched follow-up](RT-33-DRAT-MATCHED-SCOPE.md) checks raw and terminal-prefix proofs on the exact LRAT formulas. |
| CPC | Bind exact declarations and ordered assumptions, exclude trust steps, distinguish incorrect from incomplete. | [Logos replay](RT-33-CPC-SCALAR-CLOSURE.md) checks all 24 selected exports at runtime. The pinned upstream proof retains its audited native computation axioms. |
| Alethe | Preserve declared input and step context. Elaboration and holes must be accounted for independently. | [Carcara replay](RT-33-ALETHE-CERTIFICATE-SCOPE.md) finds no closure among 48 exports on the matched scalar cohort and separately verifies a small positive control. |
| LFSC | A proof must be interpreted with the applicable signature and side-condition checker. | [Pinned checker sources](https://github.com/cvc5/LFSC/tree/5a127dbbcf9a0f822768e783dbf892ee90c435d5) inspected. This cvc5 build lists no LFSC format mode, and a matched LFSC replay remains open. |

The tested narrow text LRAT subset is a candidate baseline for propositional certificate checking because its independent Lean theorem and exact controls are already recorded. The tested CPC route supports separate scalar comparisons with its stated trust assumptions. Standard-library reuse keeps the checked logic small for this subset. A LLMLang-hosted implementation would need its own exact parser, rule and artifact correspondence. General theory coverage, an adopted certificate format and independent promotion review remain open. No timings are measured.

## Reproduction

Use CPython 3.12.14, the pinned executable versions above and access to `raw.githubusercontent.com`. The [runner](SMT-PROOF-INVENTORY-01/check.py) compares the source blobs, reports the exact tools and rereads the immutable local evidence. Both hash seeds produced byte-identical receipts. The veriT network observation is separate from the reproducible pinned-source audit.

```sh
study=research/formal-verification/RT-33/SMT-PROOF-INVENTORY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$Z3" "$CVC5" "$CADICAL" "$CARCARA" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The admission diagram was compared with the supported evidence routes. Hosted rendering was outside local validation.
