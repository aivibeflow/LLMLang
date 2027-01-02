# RT-04 — Capability issuer and revocation at Linux and Cortex-M3 boundaries

PLAN §1.4.1 asks when a scoped grant remains usable after transfer and a concurrent authority change. This study checks three policies on the same finite grant and update schedules. The platforms are Linux with an actual descriptor transfer, and a Cortex-M3 firmware image on QEMU with an actual PendSV exception and UART output. The tested capability permits one effect, emitting a marker. An issuer with two logical lanes delegates one lane, intersecting the caller's scope with the ancestor scope. Requests from an unrecognized issuer or for the other lane are refused before granting authority.

The reference condition is that the exact live ancestor and child from issuance still authorize the operation at its effect, or that the authority update occurs afterward. A reissued ancestor has a new revision even if its active bit and name match. Unrelated updates do not affect this grant. Parent and child identities are fixed fixture roles. The study therefore evaluates a grant policy under an assumed issuer identity. It does not measure issuer authentication or arbitrary redispatch.

| Policy | Linux execution boundary | Cortex-M3 execution boundary |
| --- | --- | --- |
| Possession | Pass a descriptor with Unix-domain `SCM_RIGHTS`. Close the sender's copy. The receiving process keeps a usable description. | Check grant at issuance and carry the decision to the UART write. |
| Recheck | Pass the same descriptor and recheck both revisions before telling the receiving process to write. | Recheck both revisions before the write while the revocation interrupt stays enabled. |
| Serialized | Keep the descriptor inside the single issuer process. Order authority updates and brokered writes at that process. | Mask the configurable revocation exception across the final check and UART marker write. The pending exception runs after unmasking. |

```mermaid
sequenceDiagram
    participant I as Trusted fixture issuer
    participant H as Holder or foreground code
    participant U as Competing revocation
    I->>H: Issue for the narrower lane and retain exact revisions
    H->>I: Check current authority when required by policy
    U->>I: Schedule relevant or unrelated update
    alt Shared serialization
        H->>I: Commit brokered or interrupt-masked effect
        I->>U: Apply pending update
    else Separate check and effect
        U->>I: Apply update before the effect
        H->>H: Use the issued or freshly checked decision
    end
```

The schedule in the diagram targets the interval after the last check. Linux uses two actual processes for descriptor transfer and ordered acknowledgments. The broker arm holds the only writable descriptor and models updates through one issuer's event order. Cortex exercises a hardware exception in emulation, so the update marker demonstrates it ran on the specified side of the write. Interrupt masking is the exclusive mechanism for the tested exception. The study assumes no competing nonmaskable exception, DMA writer or second core.

## Results

An `E` marker means the effect occurred, `D` means it was refused, `r` denotes a relevant authority update, and `u` denotes an unrelated one. An independent table predicts each trace. Linux reads the actual file to corroborate the marker, and Cortex receives the emitted UART bytes from the emulated device. The 54 route and scenario observations match the table exactly.

| Schedule | Possession | Final recheck | Serialized effect |
| --- | --- | --- | --- |
| No update | E | E | E |
| Ancestor revoked before final check | rE | rD | rD |
| Ancestor revoked after final check | rE | rE | Er |
| Unrelated grant updated after final check | uE | uE | Eu |
| Ancestor revoked after effect | Er | Er | Er |
| Unrecognized issuer | D | D | D |
| Excessive scope at grant | D | D | D |
| Child revoked after final check | rE | rE | Er |
| Exact ancestor withdrawn and reissued before check | rE | rD | rD |

Possession admits four stale effects per platform. The last recheck reduces those to two while leaving a window between check and effect. Serialization admits zero in the tested schedules, delaying updates during three overlapping cases, including the unrelated grant. The serialized protocol considers an effect already made before its ordered revocation valid. A revocation cannot undo an emitted byte.

A transferable descriptor can express scoped possession for a handle, while a broker or device fence can additionally constrain when that authority remains usable. Keep signatures and effect rows distinct from the issuer policy. The [SQLite race replay](RT-04-CONCURRENT-GRANT-REVOCATION-2026-11-25.md) compares coarser epochs and ancestry-aware commit. The [external replacement replay](RT-04-EXTERNAL-EFFECT-REVOCATION-2026-11-25.md) identifies the separate problem of crashes between a filesystem effect and its receipt. Neither current policy implementation is selected for LLMLang. Authenticated issuers, actual board execution, concurrent uncooperative parties, and remote effects remain open.

## Reproduce

Use CPython 3.12.14, Clang and LLD 19.1.7, QEMU 10.0.13 and a Linux host. The [runner](PLATFORM-ISSUER-01/run.py) uses the RT-37 linker script and QEMU board boot helper. Its [ledger](PLATFORM-ISSUER-01/evidence.json) records exact source, binary and image digests, QEMU and host versions, and every observation. Two Python hash seeds yielded identical ledgers. The experiment enumerates fixed schedules and measures no timing. The diagram was checked against the fixtures. GitHub rendering remains unverified.

```sh
fixture=research/language-design/RT-04/PLATFORM-ISSUER-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$(command -v clang-19)" \
  "$(command -v ld.lld-19)" "$(command -v qemu-system-arm)" > platform-issuer.json
cmp "$fixture/evidence.json" platform-issuer.json
```
