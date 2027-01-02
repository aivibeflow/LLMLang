# X64-FRESH-RUNNER-FEASIBILITY-01 protocol

Frozen before the metadata comparison at LLMLang commit
`a24fdf26c692a16b28a4fa6db61fbf90ddb3a4e7` for
`x64-m0-upstream-refinement/c3`. Preliminary public discovery identified
the release manifest, OCI descriptor, runner documentation, and source
build metadata. The comparison does not repeat the official job log audit.

Can a fresh instance reproduce the seL4 17.0.0 X64 refinement sessions
with their release-pinned Isabelle, normal proof options, identifiable
dependencies, and a documented unprivileged runner resource envelope?

1. Reconcile the manifest's two Git roots with the Isabelle release and
   the Linux amd64 workbench descriptor. Reject a digest, platform,
   project revision, or workbench release substitution.
2. Bind each retained HTTP byte range to its descriptor and recompute
   compressed sizes and gzip trailer size residues independently.
   Distinguish representation sizes from measured installed disk usage.
   A wrong range or nonmatching digest falsifies the storage receipt.
3. Compare the maintained proof recipe and its CPU-time limits with the
   standard public GitHub runner hardware and hosted wall limit.
   Record the local disk, memory, tool state, and resource availability.
   A selected dependency or architecture configuration outside the
   release-pinned recipe falsifies that route.
4. A full replay requires an actual independent run with a fresh l4v
   user heap directory, exact sources, effective Isabelle options, and
   the expected strict X64 sessions and their independent evidence.
   Missing resources, unavailable prover execution, or unmeasured peak
   space and duration leave that outcome open.

Do not pull image layers, start a cloud job, or alter existing CI gates.
Archive package metadata, exact option and source references, and
both positive and malformed receipt checks. No artifact in this study
certifies an Isabelle derivation.
