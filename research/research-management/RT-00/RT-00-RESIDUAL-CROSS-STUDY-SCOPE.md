# RT-00 residual cross-study evidence and scope review

**Study:** `corpus-reconciliation/c5` · **Completion:** Partial · **Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9` · **Protocol:** [published before selecting final readings](ADJACENCY-RESIDUAL-SEMANTIC-02/protocol.json), `c4353182f040bdcb81db572c10ce40a28bb27a5c`.

From the [prior review](RT-00-INDEX-AND-PROVENANCE-RELATIONSHIPS.md), 227 semantic pairs remained. This tranche completes the exact source and target scope reading for 151, covering the RT-00, RT-07, RT-32, RT-33 and RT-38 cue groups and the RT-01 group except for two organizer references reserved for separate authorized review. The [ledger](ADJACENCY-RESIDUAL-SEMANTIC-02/evidence.json) records all reviewed ordinals, unique link and target ranges, frozen and current blobs, and residual ordinals. The other 76 require further review. A reachable report or matching blob is not itself a semantic verdict.

```mermaid
flowchart LR
  P["227 residual semantic pairs"] --> C["151 scope rulings"]
  P --> R["76 not semantically adjudicated"]
  C --> A["Check material premises and evidence class"]
  A --> X["Do not transfer an unstated guarantee"]
```

| Disposition | Pairs |
| --- | ---: |
| Navigation or roadmap | 71 |
| Composition or prerequisite | 53 |
| Bounded evidence extension | 27 |

For 61 reviewed pairs a source or target blob changed. The associated historic files were read at recorded revisions and compared with the applicable cue or target context. The ledger reports current coordinates and, when it exists, the historic location of the same selected line. A changed report only supports its reviewed scope; line retention does not establish that all content or evidence carried over.

Representative boundaries include exact source/receipt provenance versus proof validity; finite oracle/native observations versus formal claims in the model; reconstructed inputs and upstream official job metadata versus independently replayed seL4 prover sessions; and syntax or plan references versus acceptance of the cited technical proposal. The original 82 offline link errors, for example, apply to intentionally partial snapshots at a historic pin. A later local path/fragment success does not settle external reachability or availability of omitted upstream artifacts.

## Independent archive check: F64 bridge

The [F64 bridge receipt](../../formal-verification/RT-33/F64-NATIVE-BRIDGE-01/evidence.json) is a concrete discriminator for pairs 17 and 305. The independent [recount](ADJACENCY-RESIDUAL-SEMANTIC-02/check.mjs) derives 49,198 observed call slots from five executed families across O0/O3, checking paired optimization and input/output digest directions. The intentionally different signed-zero case changes digests as expected; the publication refusal for a wrong result goal has no native observations. Bad digest, missing optimization partner, and fabricated observations on a refused case all fail the independent check. This reconstructs scoped archived observations. It does not rerun the programs, prove source-to-native preservation, or treat the named symbolic bit theorem as covering all compiler output.

To reproduce the recount use `node research/research-management/RT-00/ADJACENCY-RESIDUAL-SEMANTIC-02/check.mjs` from a full-history checkout. The JavaScript core ran against the pinned connector JSON, including the three mutations. The Git CLI adapter was not run. No new timings or measurements were produced.

## Remaining scope

The 76 untouched cases include other study groups and two public organizer-pointer rows not assessed here; no private inputs were used. c5 still needs semantic relationship review, outstanding bilingual clauses and independent language review where applicable, disposition of unresolved citations and original evidence sources, and a precise upstream completeness boundary. The corpus-wide c3/c4 claim inventory and checker assertions were not closed. No implementation, release, or language decision changes.
