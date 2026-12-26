# RT-00 claim audit: ordinary values, cleanup and resource accounting

**Study:** `corpus-claim-evidence/c3,c4`. **Stratum:** 26 named direct RT-03, RT-04, and RT-26 reports at `696c0a627d794b880b86c4d693e190baf183d789`. [Prospective protocol](VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01/preregister.json) published in `6c4c237ef41c117f990bfc85b8ee89a6506bdc9c`. **Result:** 53 traceable claim groups. This is not a corpus-wide verdict.

## Independently checked observations

| Subject | Observation | Limit |
| --- | --- | --- |
| Ordinary connection close | Fresh native SQLite 3.46.1 C-API calls over six in-memory cells crossed strict/deferred close with zero, one and two unevaluated prepared statements. Strict close returned BUSY in both dependent cases, then succeeded after finalization. Deferred close returned OK in all three cases; the still-owned statements finalized normally. | No access after connection close, no destruction callback, failing SQL step, backup/BLOB, concurrent teardown or real toolchain integration. Official [close](https://www.sqlite.org/c3ref/close.html) and [finalize](https://www.sqlite.org/c3ref/finalize.html) contracts supply the scope. The 510 independently reconstructed policy/ownership plans and 356 admitted plans are finite counts, not new invocations. |
| Logical read progress | Fresh local Linux pipe measured 16 small known-payload cases, 45 calls including 16 EOF responses, and 52 logical bytes returned. Every positive byte count and data prefix matched the independent recurrence. Recounted archived socket/metric vectors separately: one datagram profile copies three while removing seven, and the associated provider recorded different virtual and resident quantities. | No new socket run, scheduling, cancellation, quota enforcement, throughput or physical bytes claim. A pipe EOF after its writer closes is not native movable cleanup evidence. |
| Value and representation | Recounted all 216 three-key equality/hash models and 1,296 insertion outcomes: pair-congruence admits 66 with nine order-dependent; global laws admit 57 with none in this fixture. Recomputed 2,769 signed division input pairs and 1,097 differences for each wrong variant, 961 bounded Boolean-list pairs/4,805 declarations, and the two 16-bit encodings' intersection of 258 words, of which 256 differ in logical meaning. | No new C/sanitizer or Lean replay in these domains and no proposal for default ABI, collection or numeric semantics. Finite interpretation tests are not a correspondence theorem. |
| Cleanup and progress traces | Reconstructed 1,536 complete-fixture inputs and 18,432 parsed profile observations from pinned rows. Cleanup-only observation matches all 24 paired failures; caller-owned or combined observation matches none. The two archived process cases reach marker 104 after two/three work steps, and both remain TIMEOUT. | A scalar or cleanup error does not identify an exact ordered resource behavior. A timeout, authored work cap and UNKNOWN analyzer result still have distinct meanings; no production totality proof. |
| Quota and handler settlement | Recalculated 1,819 quota partitions, 19,291 requests and 68,067 exact settlements. Full-grant reclaim would allow 8,736 requests that can exceed the bound; unused-only reclaim admits none in-domain. Recounted 84 archived handler cases: fresh capacity/cancellation checks alone leave three duplicate holds; exact modeled event binding leaves none. Eighteen archived executor-credit phase rows conserve the five-unit ceiling. | Serialized finite model and research-broker receipts, not an adopted production ledger, atomic external receipt storage, work stealing proof, or managed dynamic admission. |

The [claim ledger](VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01/claims.json) pins every source span, evidence class, claim, falsifier, limitation, and affected ADR or plan. Breakdown: two fresh native groups, seven independent finite groups, nine archive recalculations, 26 scoped archive/source reviews and nine recorded open production boundaries. The same ledger lists all 157 other direct Markdown files in the four checkpoint directories, including the already independently reviewed 15 RT-25 files. No old audit was counted as new research and no protected organizer material was used.

## Reproduce

```sh
d=research/research-management/RT-00/VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01
PYTHONHASHSEED=37 PYTHONDONTWRITEBYTECODE=1 python3 -B "$d/native.py"
PYTHONHASHSEED=37 PYTHONDONTWRITEBYTECODE=1 python3 -B "$d/audit.py" . "$d/claims.json" "$d/native.json"
```

CPython 3.12.16 on Linux x86-64 produced identical [native](VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01/native.json) and [independent](VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01/evidence.json) receipts under seeds 37 and 91. The audit pins file bytes and refuses duplicate/omitted subjects, wrong close status, wrong source coordinate and unsupported promotion. The fresh native program writes no disk and makes no network call.

The results can inform cleanup ownership, exact evidence scope and accounting-unit distinctions without choosing an allocator or changing accepted semantics. The maintained proof, cleanup/cancellation and accounting integration boundaries, and corpus-wide c3/c4, remain open.
