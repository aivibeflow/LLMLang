# X64-EXECSPEC-COLD-INPUT-01 protocol

Freeze against published LLMLang PR #1090 head
`3d06989f8f86a5c6d9a2451547894b5357827a27`, for
`x64-m0-upstream-refinement/c3`. Candidate subject is the unmodified
seL4 17.0.0 upstream `ExecSpec` session. Among the four original
target sessions, choose the first whose actual generated X64 design
inputs have a smaller dependency scope than ASpec or either refinement
stack. Session declaration and regression command dependencies are
counted separately.

1. Rebuild the standard X64 design and machine inputs through the
   exact upstream Make target with fresh, pinned sibling source trees.
   Match the earlier 72 design-theory byte digests, default generated
   kernel settings, and the independent X64 Kernel_Config theory
   definitions. Record command, measured wall and CPU time, tool refs,
   source inputs and generated sizes. Strong comparison is based on
   exact theory bytes except previously documented generator comment
   normalization. A changed architecture, theory, or default profile
   falsifies the same-input claim.
2. Derive the selected session's actual declared dependency closure
   and map generated input references through the earlier census.
   Keep the full X64 refinement, abstract input route, C parser and
   kernel C proof obligations distinct. Reject unresolved generated
   dependencies within the selected projected context.
3. Recompute official warm regression row duration and memory and
   compare to the actual hosted smoke resource receipt. Preserve
   dependency grouping, architecture, heap provenance, and measurement
   units across runs. A warm test's process maximum does not bound
   fresh heap-building resources.
4. Produce a reproducible optional command for the already qualified
   Isabelle2025-2 Linux amd64 container using empty user heaps,
   strict proof options, and the actual upstream executable session
   name. Record explicit time and storage limits as study budgets.
   Local preparation and shell checks are distinct from hosted
   checking. Dispatch and publication are outside this work.

A partial result retains the smallest real candidate, exact generated
input manifest and any unresolved resource or executable prerequisite.
Keep c3 open pending full independent X64 proof evidence.
