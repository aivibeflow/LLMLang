# OS-02-PAIR-01 offline diagnostics after observation

**The [registered comparison](../OS-02-PAIR-01/REPORT.md) remains inconclusive.**
Its audit rejected four edits and stopped before constructing the fifth.
Seven registered verdicts are missing. No policy selection or criterion
closure follows from this development replay.

[diagnose.py](diagnose.py) reads the archived capture from result
`4ba50e519fb8a894140ad46d0866400ac5254687`. It checks the original
[seven-file manifest](../OS-02-PAIR-01/raw/manifest.json) and the
decompressed serial SHA-256
`56a95d922a4746c466e8364fcce03920bfe78150f11fb4c028c2f2c1f280c5cf`.
It imports only the verification path of the frozen checker. It never
starts a guest, invokes collection or writes to the registered directory.

The original control assumed that the third allocation occupied the
second line after the first. A kernel diagnostic intervenes at line 235.
The development selector parses PAIR records, derives the final requested
slot from the matching open event and any delegated region slot, then
requires a unique match on arm, generation, operation, CNode, slot,
capacity error 10 and zero bytes remaining. For the central request this
selects line 236, slot 10. The delegated request selects line 298, slot 11.
Removing or duplicating either target fails selection. The cancellation
order edit also uses receipt positions. Intervening diagnostic bytes stay
in place. Selection errors occur outside the mutation-verification handler.

The original trace was accepted by the frozen verify function. Eleven
separate edits to in-memory copies were rejected by that same function,
including the seven previously untested edits. The pressure edit changes
only the central reply from 10 to 0. Its recorded exception detail is 0,
the unexpected success code. Other edits cover omission, duplication,
reordering, policy, revoke target, owner, sibling address, refill address,
cookie and suite summary. [development.json](development.json) retains
one-based source lines, SHA-256 of each edited byte stream and exception
details. The ledger's own tuple offsets are zero-based receipt indices.

Reproduce offline from this directory with Debian Python 3.13.5.

```sh
set -eu
tmp=$(mktemp)
timeout 30 /usr/bin/python3 -B diagnose.py > "$tmp"
cmp development.json "$tmp"
```

Only the selector and control construction changed in this separate tool.
These are engineering checks on a known input. They do not authenticate
the capture, independently validate the guest, establish general mutation
coverage or replace any part of the original audit.
