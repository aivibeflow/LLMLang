# X64-ISABELLE-HOSTED-SMOKE-01 protocol

Frozen at LLMLang base `b7613b228c28ca207c9b0a1570a987d4fd9a68c7` as an
optional prerequisite experiment for `x64-m0-upstream-refinement/c3`.

Can a fresh standard public Linux amd64 GitHub Actions runner provision
the pinned Isabelle2025-2 workbench and distinguish one valid HOL proof
from an intentionally false one? The subject is prover provisioning
and elementary result classification. The target-specific l4v and
seL4 sessions are outside this test.

1. Require a manual-only workflow, a token restricted to reading
   repository contents, immutable checkout and artifact action refs,
   and no changes to existing checks. Use the exact Linux amd64 OCI
   manifest and config from the fresh-runner study.
2. Before pulling the image require at least 8 GiB free on the real
   Docker data filesystem and at least 256 MiB free on the receipt
   filesystem. Recheck after provisioning with a 256 MiB minimum.
   Capture actual reported amounts. Reject missing or ambiguous values.
3. Use a disposable user home in the proof container. Confirm the
   resolved home and empty user heap path and record both proof options
   as false. Disable network for the proof stage and disallow implicit
   image pulls there. Quote all paths.
4. Build two separate sessions with HOL as their declared parent and
   explicit strict options. The valid session must finish. The false
   session must fail with the expected proof diagnosis about False.
   Provisioning, setup and generic execution errors fail the experiment
   even when the false session returns nonzero.
5. Preserve run ref, image identity, disk snapshots, effective options,
   and proof log diagnostics. A local syntax, metadata and input-routing
   check is separate from an actual hosted run. No dispatch is part of
   this implementation task.
