# RT-00 execution and assurance scope in the bilingual concept

- **Registry study** `corpus-reconciliation`, criterion c5.
- **Experiment** RT-00-BILINGUAL-EXECUTION-ASSURANCE-01.
- **Applicability baseline** `4c68f734ce46ed8c4e7f8761e33cede5190d83d8`.
- **Historical comparison** `9176a0144c43833b77511af6c1c71bdcea6d6797`.
- **Evidence** Direct bilingual source reading, exact content comparison and recorded architecture applicability.

The [companion audit](RT-00-COMPANION-ARCHITECTURE.md) confirms that the concept and verification overviews direct readers to the accepted verification architecture. The [earlier translation audit](RT-00-BILINGUAL-COMPANION-PARITY-2026-12-18.md) checks selected shared claims and records gaps elsewhere. This review reads the full execution and trust sequence in concept §§14–17. It asks whether the two texts communicate the same capability, obligation, trust assumption and evidence boundary. The [protocol](BILINGUAL-EXECUTION-ASSURANCE-01/protocol.json) binds the reading to the archived documents before comparing their treatment. [English concept](../../language-design/RT-01/LLMLang-CONCEPT.md#14-interpreter-vm-and-native-compilation) · [Russian concept](../../language-design/RT-01/LLMLang-CONCEPT.ru.md)

| Check | Observation | Evidence limit |
| --- | --- | --- |
| Recover every section in each edition and both revisions | Eleven section identifiers align across editions. Each of the 22 selected section slices is byte-identical to its own historical edition. The two current pipeline diagrams share exact bytes. Each edition has ten proposed development steps and nine technology rows. | Historical and current whole-file digests can differ. Structural alignment alone does not establish technical translation parity. |
| Read the execution, trust and evidence claims | Eight aligned rows, two modality differences and one shared heading with no substantive claim. Both editions preserve the source-versus-executable and proof-versus-intent boundaries. | Qualitative bilingual reading. No independent translation approval or changed text. |
| Check later architectural applicability | Both later accepted decisions add constraints beyond the historical technology table. The exact rule anchors bind current ownership of generation and checks, admission policy, trust roots and migration. | Decision text was read. Implementation capabilities and completion of the migration gate were outside this check. |

The [manual comparison](BILINGUAL-EXECUTION-ASSURANCE-01/review.tsv) lists the shared meaning and qualification for every row. A missing property, reversal of a premise or current proof claim with only historical evidence would change its classification. The [machine receipt](BILINGUAL-EXECUTION-ASSURANCE-01/evidence.json) binds each reading to the precise line ranges in both versions and identifies their Git blobs and content digests.

## Findings by claim

- **Execution and preservation (§14).** Both describe graph interpretation for development, a proposed initial VM consuming validated bytecode, and a native backend with x86-64 and ARM64 examples. Both require one semantics across development and production. That design goal leaves the correctness of a concrete lowering, target, loader and executable to its own evidence.
- **Trust base (§15.1).** The English says the TCB “should be small”. Russian uses `должна` for the same size goal and can read as a stronger obligation. Both list type checking, proof checking, bytecode verification and a minimal critical runtime. Both exclude the model from the TCB. A current trust inventory must additionally record each admitted artifact's real dependencies and assumptions.
- **Transformation evidence (§15.2).** The English says transformations “should be accompanied” by evidence where possible. Russian uses `должны` while retaining the same feasibility clause. Both allow independent validation of a particular translation in place of a full formal proof for every step. They also explicitly require care about claims of proved execution when only source correctness has been shown. The wording difference affects how a reader interprets the default expectation. It supplies no authority to weaken a required gate.
- **Development cycle and choices (§§15.3–17).** Both retain review and human acceptance for requirements, exact input and tool identities, stale dependent invalidation and conditional reuse. The nine choices are described as provisional. Their historical table does not settle either the current verification route or backend adoption.

```mermaid
flowchart LR
    H["English and Russian concept sections 14–17"] --> P["Historical proposals and assurance boundaries"]
    A["Accepted ADR-082"] --> G["Canonical typed obligations and gated migration"]
    B["Accepted ADR-083"] --> C["Independent checking and exact executable correspondence"]
    P --> L["Scope of claims a reader may make"]
    G --> L
    C --> L
```

The diagram separates the dated source claims from the two current policy sources. ADR-082 owns the derived typed Verification IR and obligation generation, requires explicit source and query bindings, and preserves mandatory legacy checks through migration. ADR-083 requires independent checking with an audited trust root and preserves eligible external solver routes. Claims about an executable must connect to the exact built artifact. These requirements refine the historical text's general trust and validation discussion. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) · [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)

## Reproduction and remaining scope

Use Git 2.56.1 and CPython 3.12.14 with the exact revisions available. The [checker](BILINGUAL-EXECUTION-ASSURANCE-01/check.py) recomputes Git blob identities, slices headings from both archives and checks the exact preserved structure. The modality assessments are manual and separately inspectable.

```sh
study=research/research-management/RT-00/BILINGUAL-EXECUTION-ASSURANCE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

Both seeds reproduced the receipt. Mermaid labels were checked against the compared paragraphs. Hosted rendering and independent bilingual sign-off were outside the check. [Criterion c5](../registry/stage-0.json) remains open for earlier gaps and the parts of the corpus outside this tranche.
