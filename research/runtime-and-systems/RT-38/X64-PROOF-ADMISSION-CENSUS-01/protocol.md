# X64-PROOF-ADMISSION-CENSUS-01 protocol

Frozen at PR #1090 head `010724e976153ef454fc5ba687a252983eac7222`
for `x64-m0-upstream-refinement/c3`. The comparison uses l4v
`12c300e75bb0ca0c82f76496fafacd7e614c0aba`, the four explicit
regression targets ASpec, ExecSpec, Refine and CRefine, and the
separately archived Isabelle session declaration closure. It complements
rather than reruns the exact upstream regression selector.

1. Resolve ROOT entry theories in the 21 selected local declarations
   and match tracked import headers transitively under X64 path
   selection. Distinguish directly listed, reached through imports,
   and unresolved generated or external dependencies. Validate scanned
   Git blobs and preserve paths and closure edges. Missing local roots,
   generated theories, external providers, multiple matching paths,
   and parser limits remain visible rather than counting as absence.
2. In distinct reached source files, classify visible theory command
   candidates `sorry`, `oops`, `axiomatization`, `oracle`, and
   `cheat` separately from ML shortcut candidates `Skip_Proof`,
   `quick_and_dirty`, `skip_proofs`, and `Thm.add_oracle`.
   Report source locations and owning stratum, separating imported
   source from direct theory entries and explicitly excluded source
   controls. Detect executable or named paths in ML cartouches and
   imported ML files within this bounded scan. A source marker alone
   gives no theorem dependency or evidence of runtime execution.
3. Require controls for nested comments, string and cartouche
   boundaries, wrong architecture, and unresolvable or ambiguous
   imports. Independently reproduce the census with another hash seed
   and check material nonzero observations directly against pinned
   input lines. A false lexical positive, resolved path on the wrong
   architecture, omitted tracked edge, or misclassified generated
   import falsifies the affected claim.

No Isabelle process, l4v proof, or production gate change is required
for this source census. Keep c3 open pending a run with effective
options and actual theorem/dependency evidence.
