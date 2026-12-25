# RT-00 research-management evidence review

All 304 outstanding management documents have a scoped assessment. **Stage 0
corpus-claim-evidence c3 and c4 remain open.** Even within this direction,
a recorded replay can establish what a team observed without giving us a
second execution. The synthesis reports also show why several positive
results cannot support the broader architecture decisions.

## Population and interpretation

The [protocol](MANAGEMENT-RESIDUAL-01/protocol.md) was published at
`59b01bc8da4474f656400b296b9e58459875da35`. The
[inventory](CLAIM-INVENTORY-01/inventory.jsonl) at
`328a2904fb94765d4421114acb762c25c17fdc6e` (blob
`a53afb2e2e0629bc80295b0a49909bf758990ca4`) supplies the eligibility
decisions. The original tree under research/research-management is
`f1408b8d798faad5652f3ac8e35b76c4bcdec21d` at
`6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`. This includes the registry
as it stood then. Later reports about this review do not enter its own
denominator. Management was the largest remaining direction by both
documents and outstanding lines.

| Area | Documents | Lines | Claim groups | Supporting files |
| --- | ---: | ---: | ---: | ---: |
| Direction reports and their option and scalability packages | 20 | 5,085 | 48 | 5 |
| RT-00 | 251 | 16,985 | 272 | 511 |
| Inventory guide | 1 | 25 | 1 | 0 |
| Planning and synthesis | 31 | 3,796 | 49 | 140 |
| Registry | 1 | 185 | 1 | 11 |
| Total | 304 | 26,076 | 371 | 667 |

The [review](MANAGEMENT-RESIDUAL-01/review.psv) records document number,
evidence class and successive claims, then common limits, disconfirmation
test and affected decision. A numeric prefix gives an inclusive end line.
The last claim extends to the end of the document. Related statements
sharing the same test are grouped. Read the final test as a potential
counterexample or invalid inference, including where the archive already
exhibits it. The [ledger](MANAGEMENT-RESIDUAL-01/ledger.json) expands these
records into exact paths, Git identities, SHA-256 hashes and source ranges.
Group hashes use LF between selected lines. Each group inherits its
document's assessment. Only 37 groups carry additional independent checks
and only for the operation named in each `independent_scope`.

The [context assignments](MANAGEMENT-RESIDUAL-01/contexts.psv) identify
the lead and related reports for 216 packages. All 667 supporting paths
have distinct blobs. Package membership records provenance, including
fixtures, inputs and scripts. It gives no independent vote to a file.
The 3,875 link records retain source line, public target, blob and fragment
for matched inline references. They neither resolve every anchor nor
exhaust references. Where only the report is available, its own text
supports attribution alone. No proposal, index, quality screen or recorded
milestone changes an ADR or grants acceptance.

## Historical disagreements and provenance

Numbers below are ledger document ordinals. These qualifications leave
the original observations in place.

* **39**. The earlier attribution report names different merges in its
  header and first section. Comparing parents and document rosters against
  the four Git trees separates the three 256-document checkouts. The
  archived counts sum to 2,890 at `9b780f67` and 2,891 at `3643ea09`
  and `94f459d4`. The 288-document checkout at `1e20da50` has 3,142.
  All four report 82 errors. The shared error count fails as an identity
  check. The maintained Python suite adds three named tests to the
  historical 27. The earlier workflow cannot attest the later decoder.
  No link scanner was rerun.
* **139**. The original dependency register has 264 named edges across
  255 directed pairs. DEP-074 was Refines at the historical revision and
  is Constrains at the corpus pin. Using the later labels would erase the
  earlier single Refines observation. Direct relations alone give no
  transitive authority.
* **107, 119**. The historical census spans 1,896 documents, 1,316
  request URLs and 2,613 occurrences. The initial gap contains 726 URLs
  in 1,170 positions across 262 documents, including 678 transport errors
  covering 1,094 positions. Having some older coordinate for 622 URLs
  leaves only 1,022 unchanged positions, 140 changed or new and eight
  unobserved. Literal substring lookup alone finds 1,137 in passage,
  27 elsewhere and six requiring normalization. Checking reference
  definitions, fragments, percent encoding and root slashes against
  the historical text supports the declared 1,145 passage and 25
  definition witnesses. No live reachability follows. Likewise **111**
  records metadata for 31 artifacts from 26 runs without retrieving their
  contents. The outstanding attribution questions in **88–89** stay open.
* **152, 161, 225–227, 231**. The 335 cue associations map to 322 pairs.
  Four disjoint queues of 47, 48, 151 and 76 account for them exactly.
  Seven separate RT-12 pairs bring the total to 329, with 327 scoped and
  two protected targets open. No protected content was needed.
* **173, 233, 239, 241, 261, 267**. Source anchors or slices reconcile
  66 + 114 + 75 + 41 + 53 + 49 historical claim records. These 398
  checks bind prior assessments without counting their claims again.
  Six RT-35 records lack a separate supporting artifact. **184** supplies
  a disconfirming control for warning-only selection. Three of 13 reports
  had no warnings yet contained 12 of the 50 claims. All 50 source lines
  and evidence blob identities were checked at their original pin.
* **205, 207–209, 214**. Among 376 fields outside direct matches,
  the content-only cohort resolves in groups of 61, 86 and 42. Checking
  the original receipt fields and producer paths confirms 189 entries
  and 187 input digests. Two agent-task scripts have presence checks only.
  This cohort leaves the [language review](RT-00-LANGUAGE-RESIDUAL.md)'s
  104 unresolved producer references unchanged.

## Independent controls on engineering decisions

**146, image packaging.** Decoding the three stored ESP32 image and ELF
pairs gives seven file-backed sections and 192,397 bytes. All 192,365
bytes outside the reserved ELF digest agree. Inserting the SHA-256 digest
changes 32 bytes for seeds 37 and 91 and 31 for the locked build because
one byte already agrees. All 72 bytes at 0x3ffb176c stay zero. The
192,512-byte image leaves 856,064 bytes in the factory partition. This
checks packaging and explains the byte differences. It gives no board
execution or DMA behavior.

**274, 276, 282, 286, reuse and compatibility.** Across 63 archive-key
cells, omitting the archive allows six different-artifact reuses hidden
by a negative-only ABI check. The complete key has no such reuse in this
fixture. Reconstructing both ordered traces for 8,640 checked-read cells
gives 2,484 compatible, 1,368 conflicting and 4,788 unresolved. The 864
numeric and 468 wrong-provider conflicts leave 36 settlement conflicts.
Missing implementation accounts for 4,320 unresolved cases and missing
provider for 468. Only 684 samples record terminal calls. Agreement on
refusal alone cannot validate provider identity or settlement.

For 144 features the 18 explicit pair judgments leave 10,278 of 10,296
unordered pairs unresolved. The 26 group judgments do not fill those
cells. Independently joining the twelve backend subjects to each other
shows how quickly evidence narrows.

| Required observation | Match | Conflict | Missing |
| --- | ---: | ---: | ---: |
| Bounded output | 144 | 0 | 0 |
| Warm reuse | 52 | 48 | 44 |
| Exact loaded closure | 24 | 76 | 44 |
| Callback origin | 6 | 30 | 108 |

**290, 296–298, rollback and settlement.** In 784 controls both recorded
routes agree with the independent result. Omitting the release event
breaks 392 comparisons per route and discarding the failed owner breaks
196. The typed settlement product contains 62,208 distinct coordinates.
Recounting gives 3,424 model admissions, 37,664 conflicts including 1,536
premature publications, 7,296 unavailable and 13,824 outside the fixture.
Among 4,608 handler omissions, 3,924 reach refusal and 684 leave the
outcome unchanged. Missing settlement can still follow a write in 288
cases. Across all six schedules, 480 of 768 cases have one balance and
none has one full outcome. A balance cannot certify order or rollback.

**301, 303, transfer and ownership.** All 84 structural keep cases lack
composed admission. Rebinding yields 36 conflicts and 48 unknowns. The
reported twelve retarget conflicts qualify the update/update prediction,
leaving 72 update/update cases. Recombining the stored exclusions for
360 configurations gives 84 satisfying exact disposition with discharge
and two satisfying opaque live-owner relay. Recovery after observation
cannot establish discharge at observation.

## Reproduction and residual

Run from the repository root with assertions enabled.

```sh
audit=research/research-management/RT-00/MANAGEMENT-RESIDUAL-01
python3 -B "$audit/check.py"
python3 -B "$audit/validate.py" --original
```

The first reconstructs the ledger and [controls](MANAGEMENT-RESIDUAL-01/controls.py).
The second independently enumerates the population, checks coverage,
identities and assignments, and exercises 21 mutations. Full mode also
[checks historical Git objects](MANAGEMENT-RESIDUAL-01/history.py).
It needs the producer revisions in the ledger, historical source pins
in the checker and all four merge objects under `document_rosters` in
[remote.json](ATTRIBUTION-DISCREPANCY-01/remote.json). Omitting
`--original` skips those historical comparisons in a limited checkout.
Both checks passed in full here. These are archive and Git checks only.
No producer workflow, native execution, proof, solver or service probe
was repeated.

The [formal](RT-00-FORMAL-RESIDUAL.md) and language partitions retain
their own limits. Subtracting only this direction leaves **972 documents**
(869 pending and 103 partial), **73,726 outstanding lines** and **3,682
supporting candidates**. The ledger's `outside` counts are per direction.
Toolchain and collaboration is next by document count with 341 documents
(291 pending and 50 partial),
25,335 lines and 928 candidates. Global acceptance still requires the
other directions and the unresolved evidence to be addressed.
