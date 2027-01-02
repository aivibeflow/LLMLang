# RT-01 public pricing starter transfer

[Study sealed-assignment-calibration](../../../research-management/registry/stage-7.json)
c2 and c3 remain open. One registered block on the [published protocol](PROTOCOL.md)
at `97056d422c7b759425058a0907f09fff661ffca4`,
tree `1c7038b561d864496958795a515fcabc801bd7d2`, PR #1102.
This is a public organizer check. No independent reviewer decisions,
private assignments, participant calls or difficulty labels.

**Both child packages have the same 47-file starter.** The gross-only
snapshot survived import into each fresh catalog. A deliberately unused
helper illustrates why a correct price alone cannot qualify a T03 edit.
The direct helper observation lacks one planned binary digest, so the
evidence block is incomplete even though all registered commands succeeded.

## Packets and boundaries

| Packet | Files to supply for that task only |
|---|---|
| [T01](evidence/T01.tar.gz) | Brief and empty pricing package creation request |
| [T02](evidence/T02.tar.gz) | Inline-change brief, import and open requests, gross-only SPG starter |
| [T03](evidence/T03.tar.gz) | Extraction brief, import and open requests, identical gross-only SPG starter |

Extract only the selected archive into a fresh directory. For T01 use
the creation request in start.json. For each child supply the absolute
path of its own starter directory in the first request. Require the import
to select the exact snapshot in the second request before opening the
workspace. No child packet contains the completed revision. The brief
bytes match the ordinary assignment CLI. [Archive hashes](evidence/SHA256SUMS)
pin each packet. Preserve the [organizer archive](evidence/organizer.tar.gz)
separately, outside any participant or blind review context.

~~~mermaid
flowchart LR
    S["T01 snapshot • version 1"] --> I["T02 inline"]
    S --> E["T03 extraction"]
    S --> U["T03 unused helper control"]
    I --> V["Same 40020 price observations"]
    E --> V
    U --> V
    E --> P["One pinned helper call"]
    U --> R["No call • reject T03 scope"]
~~~

The three edited quote streams are byte-identical. Their shared SHA-256
is `9ffbccf97dc28f414c99287bfefe2d849f1aa06f3554bb74e1be4aed9a949992`.
The scope decision depends on the caller, callee and required-contract
identities in the verification report. Requiring this extra evidence
distinguishes extraction from a duplicated inline calculation.

## Registered observations

The gross-only package snapshot was
`04727bfc05d31e030073fc61f54b62bbacead6125b5686a5aca70f7c7a57f88d`.
Five fresh imports returned that identity. All five deliberate stale-hash
edits returned Conflict with object-hash diagnostics. The same workspace
resource remained unchanged across each refusal and the corrected edit
succeeded at the original expected revision. The T03 helper was already
present when testing that refusal. No edits touched the published starter.

| Path | Native quote inputs | Decision and independent observation |
|---|---:|---|
| T01 gross | 40020 | Accepted, exact gross |
| T01 gross plus two | 0 | VerificationFailed. Unit 0, quantity 1 produced 2 instead of 0 |
| T02 inline | 40020 | Accepted, inclusive threshold |
| T02 strict | 0 | VerificationFailed. Unit 1000, quantity 1 produced 1000 instead of 900 |
| T03 extracted | 40020 | Accepted, one exact call triple |
| T03 wrong argument | 0 | VerificationFailed. Unit 50, quantity 20 produced 1000 instead of 900 |
| T03 unused | 40020 | Verified and published in the control catalog, independently refused for missing call |

Each of the three verification failures had one confirmed source
counterexample, and the Toolchain blocked its commit. No native result
is imputed to a refused commit. The four ordered streams cover 160080
quote observations across the same 40020 inputs. A separate follow-on
version exported a probe of the pinned helper, producing all 40001 gross
observations from 0 through 40000 inclusive. The [registered checker](audit.py)
recomputed the integer results and checked call identities, packet pins,
revision joins, refusal witnesses and native order. These are finite
enumerations, with no inference about model success or trial uncertainty.

**Missing evidence.** The [producer](transfer.py) hashed each of the four
quote images but direct_probe did not hash its separate shared object.
The probe snapshot was
`21ab25b26b1b2520921de61abb9498bb590e63d1b30de4a233b7c74f4f30ebc8`.
The build reply records its snapshot and path, not a digest of the image.
The complete direct.bin stream is pinned by SHA-256
`1f8c1b341d196ccad0858e88b545a8a788ea34c1978fd45d164c79d9d8d142ce`.
The transient image disappeared during normal cleanup. Build replies
report unchecked, so use the separate workspace evidence and do not
infer an independent machine-code proof. A future registration must hash
the probe image before loading it and require that field in the checker.
No retry, reconstructed digest or replacement observation was used.

## Provenance and offline replay

The coordinator confirmed publication. Before execution the runner
checked remote-tracking ancestry, commit tree, clean checkout, equality
of the prepared study directory and relevant entry points, the full
55-task mapping and the pinned binary. The retained server was built at
`8bb2bb9998dc4fca33b0143faebf12d687cc64c5`, SHA-256
`ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df`.
No claim about a fresh build of the integrated branch. Linux x86-64,
Python 3.12.16, Rust 1.85.1, Boogie 3.5.5.0, .NET 8.0.22 and Z3 4.13.3.

The producer ran from 2026-12-26 17:56:18.341491958 UTC through
17:58:13.363388527 UTC by the host clock, about 115.02 seconds. All
seven logged steps exited zero. The raw manifest hash recorded before
audit was `4e21fee722198203bb0a3379c352a24cfd096528dba30885fb972e576cc2c813`.
The organizer archive retains preflight.txt, commands, UTC times, exit
codes, stderr, lock, audit output, all raw JSON event ledgers, native
streams and the original SPG. The [summary](evidence/summary.json)
also lists exact publication and failure identities. To check archived
bytes from this checkout without starting a server, use the
[replay script](replay.py) with assertions enabled.

~~~bash
set -euo pipefail
s=research/language-design/RT-01/STARTER-TRANSFER-01
(cd "$s/evidence" && sha256sum -c SHA256SUMS)
python3 -B "$s/replay.py" | cmp - "$s/evidence/summary.json"
~~~

This check reuses the registered arithmetic oracle and independently
checks the prepared packets against raw files. It is reproducibility
evidence, not another independent reviewer. No new starter measurement
for T04–T55, private custody or blind review follows. The [earlier public
review schedule](../DEV-DISCRIMINATION-01/REPORT.md) still has 138 missing
slots. Hosted Mermaid rendering was not tested.
