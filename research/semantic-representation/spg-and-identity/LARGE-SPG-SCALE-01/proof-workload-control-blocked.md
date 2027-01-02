# U135 proof-bearing migration stopped at the discovery control

**Study:** `unified-spg-scale`
**Criterion:** `c1`

The proof-bearing migration
[preregistration](proof-workload-amendment.md) at
`b3e8dea9a1dcb6693708ca3623eb19aecf728293`, subject
`4891a82b66ee654329037219f0740f27458788ef`, and harness
`56d20f62fa9e2804602437a11983e37bcae0c904` called for one
`n=100` cell plus the entry at seed 0 and three paired rounds.
A required discovery control failed before any migration workload.
The campaign has zero collected workload pairs and no proof-stage
or performance observations.

The collector used CPython 3.12.14 on Linux 6.18.64 x86-64. The
[raw control](stage-rss-data/proof-workload/controls-pid-limit.json)
has SHA-256 `ff2ef036eaf03dec4d2e26248b1a41efbe77da314bd46688d4ae6180d2f62816`.
It records the cap amendment `47367616e4207f134737f23616bcd06d8aefc708`
and keeps the other control phases and synthetic negative controls.

| Phase | Sweeps | Entries per sweep | Numeric PIDs indexed per sweep | Candidates | Readings | Limit |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Helper baseline | 3 | 820 | 768 | 0 | 0 | `pid_limit` in all 3 |
| Helper held | 3 | 820 | 768 | 0 | 0 | `pid_limit` in all 3 |

The six sweeps lasted 5.785–11.724 ms, within the 12 ms limit.
The index had 768 readable numeric PIDs and hit the PID cap on
the next numeric entry in each sweep, before the 1,024-directory-entry
cap. These counts are bounded observations of each scan. The complete
namespace size is unknown. The independently read held helper
had an RSS of 64,588 KiB. That direct reading cannot supply a
discovery baseline, replace a matched helper reading, or establish
attribution.

```mermaid
flowchart LR
    Scope["Three baseline and three held passes"] --> Index["Index ambient proc entries"]
    Index --> Cap["768 PID cap reached in all six"]
    Cap --> Skip["Skip candidate and role checks"]
    Skip --> Stop["Independent checker refuses; zero workload pairs"]
```

The [scanner](proc_stat_discovery.py) intentionally discards discovery
results on capped enumeration before attempting candidate attribution.
The [checker](check_stage_rss.py) accepted the earlier parent, isolation
and short-pulse controls and reached the discovery baseline check.
It refused the missing helper RSS. The fixture records a live two-edge
helper chain and an off-tree same-executable decoy. Zero candidates
and empty omissions put this failure before reading candidate identity,
role, ancestry, or RSS. The [historical cap-profile campaign](stage-rss-data/helpers/campaign.tar.gz)
is a separate control record under the same cap: its original sweeps
indexed 580 numeric PIDs and recorded one helper reading apiece.
It cannot substitute for this required fresh control.

The retained raw record includes aggregate scan counts, fixture process
identities and held executable identities, monotonic read brackets,
and the decoy's Boolean checks. It excludes an ambient process list,
decoy identifiers, executable paths, command lines and environment
values. The collector command receipt from this attempt remains
external because it includes local paths. Its portable arguments
are recorded below.

## Offline reproduction and restart requirement

The collection used `python3 -B stage_rss_controls.py --collect
--helper-discovery proc-stat --output controls.json` from the reviewed
harness. Replay uses only the retained file:

```sh
study=research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01
python3 -B "$study/check_stage_rss.py" \
  --controls "$study/stage-rss-data/proof-workload/controls-pid-limit.json"
```

The checker exits with status 1 and prints
`stage RSS check failed: discovery control did not observe helper RSS`.

Keep this attempt stopped. A separate, reviewed restart with the same
registered scanner and caps requires an eligible Linux x86-64 runner
whose visible process load and enumeration time leave room for the full
controls. Record the new runner and retain both attempts. The complete
control set, including the off-tree decoy, must pass independently there
before starting any measured arm. Changing visibility rules, scan
limits, roster, or decision criteria requires a published protocol
amendment and reviewed harness before collecting fresh controls.
