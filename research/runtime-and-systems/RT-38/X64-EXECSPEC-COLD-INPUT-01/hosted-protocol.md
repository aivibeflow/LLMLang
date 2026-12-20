# X64-EXECSPEC-HOSTED-01 one-shot protocol

Freeze against published PR #1090 head
`526c21d5f04f326be34cda3009377d90fd5528e0` after the local
[ExecSpec input preparation](protocol.md). Evidence here concerns
one cold named upstream X64 session in one standard public
`ubuntu-24.04` Actions job. The entire c3 proof closure remains open.

1. Compute only after an explicit one-line request added or changed
   by the exact same-repository PR #1090 head on its first attempt.
   Check immutable action pins and read-only contents permissions.
   Run no mandatory checks, cross-repository task or additional job.
2. Fetch clean l4v and seL4 release commits, verify their full Git
   identities, run ordinary design-spec generation and check the
   72 generated digests, Kernel_Config theory and generated machine
   configuration against the pinned observations. Preserve
   preparation logs, input checksums and project tool identities.
3. Provision the exact Linux amd64 workbench OCI manifest and config
   after measuring its actual local data filesystem. Require 8 GiB
   available before pull and immediately before the prover. Use a
   115-minute job budget, a 90-minute prover budget, at most 12 GiB
   container memory and 2 logical CPUs, and single-job/single-thread
   Isabelle settings. Proof stage uses no network and starts with
   no restored l4v heaps. Allow the image's system HOL as a named
   base dependency.
4. Check the selected source ROOT and effective proof options for
   shortcut overrides, require `skip_proofs=false` and
   `quick_and_dirty=false`, and pass both explicitly in the actual
   invocation. Success requires the exact upstream `ExecSpec`
   completed session and its fresh heap hash. Archive the workload
   log, time and resource samples. Keep theorem-object dependencies,
   oracle usage, and proof term audits independently open.
5. Source mismatch, staging ambiguity, warning of unqualified
   effective options, failed session, incomplete logs, or exhaustion
   of the allotted resources leaves the one-shot unmet. Do not
   infer a successful result from the log validator or action
   metadata alone. No dispatch or push is part of isolated workflow
   implementation.
