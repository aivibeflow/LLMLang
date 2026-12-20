# X64 ExecSpec build graph and a separate theorem inspection

Isabelle2025-2 constructs the session build graph from session parents.
It then adds imported sessions to form the import graph. Direct
`ExecSpec` inherits `Word_Lib`. The system workbench supplies HOL.
The selected theorem source scope also includes imported library
sessions. Their appearance in `Session` lines or as theory namespaces
does not establish a separate heap build. The receipt checks the
planned import roster, actual build start and finish records and
per-theory progress independently. [Exact Isabelle source anchors](source-method.json)

~~~mermaid
flowchart LR
  H["Preinstalled HOL session heap"] --> W["Build parent Word_Lib heap"]
  W --> E["Build selected ExecSpec heap"]
  I["Imported library session source"] --> E
  E --> Witness["Optional theorem-object inspection"]
~~~

The next theorem-object check would start from a qualified fresh
ExecSpec heap. A separate witness theory can import the generated
`ExecSpec.Kernel_Config` theory and select the exact named
`numDomains_def` and `config_ARCH_X86_64_def` facts. Their propositions
can be compared to the pinned generation receipt, including the
default 16-domain value and the X86_64 setting. The witness can call
`thm_oracles` on each resolved theorem. This Isabelle command
traverses transitive proof dependencies for oracle use.
`Thm_Deps.has_skip_proof` checks for the distinguished skip oracle.
`thm_deps` reports immediate named theorem dependencies. An empty
oracle output would cover the named facts under the inspected proof
objects only. Axiom dependencies and verification of the top-level
refinement theorems require separate evidence.
[Exact Isabelle source anchors](source-method.json)

A minimized follow-up for the abstract specification selects the
unmodified upstream `ASpec` session, after running the exact
`make -C spec L4V_ARCH=X64 ASpec-files design-spec` input route.
ASpec's ROOT names the document metadata files, so generation is
appropriate even when PDF variants are empty. It adds ASpec to the
declared local import closure and still declares Word_Lib as parent.
A saved ExecSpec heap is therefore not an implied ASpec parent.
Any reuse must identify actual dependency behavior and cached
proof subjects. The exact same release selector was also executed in dry-run mode and
listed six named regression commands for ASpec. [Selector receipt](next-aspec-dry-run.txt)

This document describes source and tool qualification
for a future test. It introduces no additional hosted run.
[Prior ExecSpec input preparation](../REPORT.md)
