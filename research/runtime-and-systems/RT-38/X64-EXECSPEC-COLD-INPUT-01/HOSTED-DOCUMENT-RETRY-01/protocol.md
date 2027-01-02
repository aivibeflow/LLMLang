# X64-EXECSPEC-HOSTED-DOCUMENT-RETRY-01 preregistration

Freeze before executing the retry. The baseline is hosted run
`50593978041` at `ef8dd373c13216569ab910e8aab776897324e63c`.
The first attempt generated and validated the exact X64 inputs,
reported both strict flags false, and failed when Word_Lib
attempted PDF creation using missing LuaLaTeX. ExecSpec was cancelled.

Hold both release source trees, the generated theory and configuration
identity obligations, the Isabelle2025-2 image, empty l4v user heaps,
the actual upstream ExecSpec session, strict flags, network boundary,
and the previously approved runner/time/memory limits constant.
Change only the requested list of document variants and add the
corresponding guard and diagnostics. The retry must use the exact same
one-shot mechanism with a new request value and run identity.

1. Confirm the release Isabelle option implementation accepts an
   explicit empty string, maps it to no document variants, and
   invokes the document engine only if the selected list is nonempty.
   Check the exact registered ROOT entries for overrides of
   `document_variants`.
2. Before checking any session, query the augmented runtime option
   to assert an empty variant list, then pass the same option to the
   actual ExecSpec invocation. Preserve explicit false values for
   `skip_proofs` and `quick_and_dirty`. The complete log must show a
   proper ExecSpec disposition and a new heap hash for success.
3. A nonempty effective list, expected variant overridden by a
   selected ROOT, execution of a PDF engine, proof failure, missing
   heap receipt or unavailable resources leaves the retry unqualified.
   Preserve the exact first failure even if a later run succeeds.
   Theorem-object assumptions, oracle use and the full release
   refinement closure remain independently open.

Local validation covers pinned semantics and shell/ROOT checks. This
isolated implementation does not request or dispatch the hosted job.
