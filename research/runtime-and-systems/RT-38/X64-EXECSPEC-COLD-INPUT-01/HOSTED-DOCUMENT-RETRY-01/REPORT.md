# RT-38 proof-only ExecSpec document retry

**Experiment** `X64-EXECSPEC-HOSTED-DOCUMENT-RETRY-01` · locally qualified retry
**First result** [Word_Lib PDF tool failure](../HOSTED-RECEIPT-01/REPORT.md)
**Evidence** [retry protocol](protocol.md) · [release source references](upstream-sources.json) ·
[effective presentation analysis](local-qualification.json)

The first job already passed global `-o document=false`. In Isabelle2025-2
the ROOT entry options are applied after the global options. Word_Lib
explicitly requests PDF, so the first job reached the optional PDF
stage and failed because the pinned container lacks LuaLaTeX.
The first archive and its failed disposition remain separate evidence.

The retry passes the supported option `-o document_variants=`.
Isabelle's option parser takes everything after the equals sign as the
string value, including an empty string. In the release's session
code an empty string produces a list with no variants. The Java/Scala
build job invokes document construction only after an otherwise
successful build result and only when that session has a nonempty
document list. This changes the optional presentation step at its
own gating condition.

~~~mermaid
flowchart LR
  Global["CLI document=false; document_variants empty"] --> Effective["Merge exact selected ROOT options"]
  Effective --> Word["Word_Lib and Monads select PDF; no variants"]
  Effective --> Analysis["HOL-Analysis selects variants; PDF remains false"]
  Word --> NoPDF["Document list empty"]
  Analysis --> NoPDF
  NoPDF --> Result["Normal proof session outcome"]
~~~

The analysis checked all 20 sessions listed in the prior actual job.
Neither Word_Lib nor Monads overrides the variant list. HOL-Analysis
does override the list, and its effective PDF option stays false.
All 20 source-derived presentation predicates therefore disable the
PDF stage with the proposed arguments. Four exact external release
ROOT files used in that comparison are individually checked inside
the actual pinned image before proof processing. The updated local
ROOT guard also rejects a variant override in the seven selected local
l4v entries. The container checks that the supported CLI accepts the
empty variant option and reports it empty before passing it to the
actual build. A successful session reached after an observed PDF
phase fails the qualification.

Strict proof options, limits, exact seL4 and l4v trees, input identities,
fresh l4v heaps, and the hosted workbench are unchanged. This retry
matches the scope of the initial preregistration. The source audit and
shell validation do not establish that Isabelle has executed the
candidate. The one-shot is eligible only after a separate authorized
change to its existing PR #1090 request marker. A successful retry
still requires the final named session plus an exact new heap hash
and leaves theorem-object provenance and full c3 coverage open.
