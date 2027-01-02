# RT-00 index and source-provenance relationship review

**Study:** `corpus-reconciliation/c5` · **Status:** Partial · **Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9` · **Protocol:** [published before reading this cohort](ADJACENCY-INDEX-AND-PROVENANCE-01/protocol.json) at `fa5cfa80e4481671e389ee645ca9ef01445300cf`.

The [preceding semantic tranche](RT-00-RESIDUAL-ADJACENCY-SEMANTIC-TRANCHE.md) left 275 pairs. This round independently reads the link and the target scope for all 48 remaining pairs anchored by the research index or the five selected RT-00 inventory, translation and provenance reports. Rather than crediting every co-citation with the enclosing paragraph's strongest claim, each target is assigned its own observation or reference role. The [pinned row ledger](ADJACENCY-INDEX-AND-PROVENANCE-01/evidence.json) retains frozen identifiers, current link coordinates, current target reading ranges, narrow scope and remaining ordinals.

```mermaid
flowchart LR
  Q["275 residual relationships"] --> A["48 selected index or provenance links"]
  Q --> R["227 still require semantic review"]
  A --> N["35 navigation or roadmap"]
  A --> E["7 bounded evidence extensions"]
  A --> C["6 composition or inputs"]
  C --> P["Recount and compare original provenance keys"]
```

Of 48 selected pairs, 35 have a changed endpoint (only the central plan or index); the other 13 retain their recorded endpoint bytes. The changed links were matched by normalized relative paths and recorded fragment where relevant, then read against the current target paragraph or planning subsection rather than carrying the old coordinates forward. A plan label, near neighbor, and current hyperlink are not evidence that the other report's conclusion applies. No selected pair lost its current exact-path link under the checker. The table of counts above measures this analytical disposition, not implementation progress.

## Independent archival check

The [static recount](ADJACENCY-INDEX-AND-PROVENANCE-01/audit.mjs) reconstructs the original content-candidate set from raw receipt fields rather than copying the summaries. It uses the full tuple (receipt path, digest field, producer label, digest), not just a count or basename. The original 189 rows and the union of the three cohorts (61, 86 and 42 rows) have 189 unique keys on both sides and exact membership. Substituted identity, repeated field and omitted field controls all refuse. This confirms the partition claim behind the cited producer-path continuation. It does **not** revalidate each declared producer path, recover a missing original invocation, or infer any native outcome or proof.

The semantic review also distinguishes the current English companion from the dated bilingual coverage record; selected checker and scalar renderer experiments from general proof coverage; and a wire-level SAT witness replay from a proof of a solver's UNSAT claims. No status changed in the register. c5 remains open for the 227 other relations and translation/acquisition/upstream coverage not addressed here.

To repeat the raw provenance partition from a full-history checkout: `node research/research-management/RT-00/ADJACENCY-INDEX-AND-PROVENANCE-01/audit.mjs`. The independent recount and three controls used the archived JSON inputs from exact GitHub blobs; the Git adapter in the script was not separately run. A chart would duplicate the categorical counts without adding observations.
