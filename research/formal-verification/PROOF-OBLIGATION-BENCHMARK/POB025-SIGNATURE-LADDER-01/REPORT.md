# POB-025 — isolate the ordinary typed record-result signature gate

- **Study:** `contract-corpus-routing/c3`.
- **Status:** Both original POB-025 obligations O1 and O2 remain open.
- **Integration baseline:** `eba4baacbc1186dfae121f380c049f173ed7a0e9`.
- **Evidence:** New ordinary read-back, generated solver inputs and exact refusal records for four minimal benign probes; no rerun of the original direct indexed candidates.

## Question

The [residual review](../C3-RESIDUAL-REVIEW.md) leaves the computed-index bounds (O1) and exact requested slot/byte result (O2) without matching generated ordinary roles. The [detached source model](../POB025-DIRECT-SOURCE-MODEL.md) independently checks their finite semantics, and the [latest full ordinary run](../C3-MAINTAINED-TOOLCHAIN-01/REPORT.md) already measures the exact direct subjects' unsupported body/public roles and no solver inputs. The [copy-address study](../POB025-COPY-ADDRESS.md) additionally compares an already working no-slice constructor with the complete refused direct subjects. That contrast changes more than one feature. Here the fixed minimal literal constructor and its clause do not contain an index, arithmetic, guards, branch, length conversion, or any use of the additional input. Can the **input signatures alone** account for two independent barriers?

## Frozen materials and route

The [protocol](protocol.json), [one fixed body and clause](subjects.json), [original public blobs](original-blobs.json), [ordinary runner](probe.py) and [independent finite reference](oracle.py) were published at [06a217fa](https://github.com/aivibeflow/LLMLang/commit/06a217fa04882435164f41ee25f8a910ffdb117d) before probing. The whole maintained `draft` tree is identical (`42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`) at this baseline, the prior ordinary wave's `153976c6`, and the exact revision of the [freshly built stock server](../POB028-DETACHED-FRAME-01/build-inputs.txt). The binary and Z3 executable hashes are pinned; the harness transparently captures Z3 and Boogie exact proof inputs. Genuine Boogie 3.5.5 and Z3 4.13.3 remained available. The stock service author/readback and verify stages use separate temporary catalogs for each new probe. No changed checker, fake proof, unguarded indexing or native array execution was used.

On the [original 20 diagnostic inputs](original-oracle.json), there are 6 admitted and 14 outside. Reference and `n - (n - i)` both satisfy O1 and O2 on all 6 admitted inputs. The guarded shift `i + 1` satisfies O1 on 3/6 and O2 on 0/6; the second guard prevents an invalid load in the other three. These independent values describe the original benchmark, not proof results from the new literal-only controls.

## Observations per seed

| Exact signature change | Ordinary authoring and read-back | Body / public dispositions | Actual Z3 checks | Boogie proof inputs |
| --- | --- | --- | ---: | ---: |
| One `U8` input `x` | Accepted | VERIFIED / VERIFIED | 2 | 0 |
| Add unused `U8` | Accepted | VERIFIED / VERIFIED | 2 | 0 |
| Add unused signed `I64` | Accepted | UNSUPPORTED / UNSUPPORTED | 0 | 0 |
| Add unused `ByteSlice` | Accepted | UNSUPPORTED / UNSUPPORTED | 0 | 0 |

All four preserve exactly the same canonical constructed fields `(slot = 0, byte = x)` and the same recorded `record_result(slot = 0, byte = x)` predicate. The same extra parameter name is used in all three two-argument subjects. The unsigned arity control adds a bounded second solver input but does not change either projected field. Each positive's two role checks share one distinct input; they do not constitute two independent proofs. Both unsupported probes return the exact reason: `the verifier has no model for this callable signature and body`. No solver assertion, successful proof, malformed parse, or native observation is inferred from those roles. [Seed 37](observations-37.json), [seed 91](observations-91.json), and [summary](summary.json) preserve the observed bodies, bound role identities, dispositions and solver streams. Both seeds agree on the normalized summary.

## Smallest implementation prerequisites and stop rule

The observed signatures cleanly separate two independent issues before the direct index term is considered: the maintained [record-result job classifier](../../../../draft/src/server/record_result.rs#L172) requires unsigned scalar models for **all** input arguments, including unused ones. A source-matched route for the original function needs an admitted model for the signed request and a typed slice model relating an exact length to U8 element selection. A bounded implementation must then derive O1 for the selected signed index **before** its guard redirects an out-of-range value, and derive O2 for the actual selected address plus value, using O1 under the original input admission. Admitting a new signature alone is not sufficient, nor does a checked range for the eventual reached physical load replace O1. A detached proof or a verified nearby sequence copy still cannot supply these exact ordinary roles.

The maintained draft tree and the archived original roles did not change; the new minimal controls both stop before solving. Following the preregistered condition, no duplicate original verifier run or publication attempt was made. No update to the residual counts, production, or release rules.

## Reproduce

Use CPython 3.12.16 on Linux x86-64, exact checkout containing all three named revisions, and the pinned ordinary server, Boogie launcher and Z3. The [audit](audit.py) can also compare retained observations without a live service.

~~~sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-SIGNATURE-LADDER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/probe.py" "$PWD" "$LLMLANG_SERVER" \
    "$out/catalogs-$seed" "$out/observations-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/observations-37.json" "$out/observations-91.json" \
  | cmp "$study/summary.json" -
~~~
