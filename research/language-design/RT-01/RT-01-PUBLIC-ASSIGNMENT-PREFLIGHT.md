# RT-01 — Public starter and staged-release preflight for all 69 assignments

[PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption) calls for calibrated tasks with isolated starters and usable variant specifications. The [public workload map](../../../agent-test-tasks/examples/README.md#workload-map) and [variant design](../../../agent-test-tasks/VARIANTS.md) list the requirements. This audit runs the maintained exporter over the complete public base roster. It tests starting-point references, the staged T30 disclosure boundary and all frozen contract-only workspaces. It does not issue assignments to participants or open or create hidden scoring material.

## Coverage and admission

The starter classifier distinguishes a direct public artifact path, a parent assignment reference, an explicit empty start, and a described starter without an artifact or parent link in the starting-point sentence. A parent reference records a dependency to prepare, with no assumption that a working implementation is already downloadable. All checked local file references resolve. The starter graph is acyclic. The exporter validates every T31–T55 formal deliverable and attaches the maintained public submission rules. The five T30 exports preserve the appropriate prefix of release instructions, withholding future releases.

```mermaid
flowchart LR
    R["69 public assignments and variant dimensions"] --> P["Parse starter references and package roles"]
    P --> D["Check parent chain and local file availability"]
    R --> E["Export each public packet with its assigned release"]
    P --> F["Prepare paired contract-only workspaces"]
    D --> L["Record preflight readiness by task"]
    E --> L
    F --> L
```

All 69 assignments export. There are 73 packets because T30 has five releases. Twenty-seven tasks name a public parent, which gives a graph with 30 edges and a longest chain of 12 tasks. Twenty-three starting points are described without a parent assignment or direct artifact link in the relevant line. Five declare empty starts. Fourteen link directly to seven project files for paired author and auditor roles. Their preparation preserves identical project bytes with different briefs and separate digests for each role. The runner independently enumerates 690 distinct public design dimensions. None of these design cells is recorded as a sealed, preflighted or scored experimental case solely from its text.

The repository suite passes 51 tests, including the maintained export disclosure and role checks. Separate [reference checks](RT-01-PRICING-PILOT-PREFLIGHT.md) qualify the first pricing assignments, and the [ten public T04 calibration fixtures](RT-01-T04-VARIANT-CALIBRATION.md) exercise concrete rule and reachability changes. A complete calibrated cohort requires a working executable starting point for each selected project and backend, independent defect controls, and held-out variants prepared and reviewed outside participant access. Prioritizing direct frozen projects or shallow graph prefixes makes a first trial tractable. A working transfer of a long parent chain could admit it later, with setup effort and task difficulty reported separately.

The [public calibration roster](RT-01-PUBLIC-CALIBRATION-ROSTER.md) follows the 69 prepared briefs to the later public experiment and proof reports.

## Reproduce

Run with CPython 3.12.14 and the checked-in public exporter. The [runner](PUBLIC-ASSIGNMENT-PREFLIGHT-01/run.py) and [ledger](PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json) retain each public input digest, starter classification and release boundary. The two replays at Python hash seeds 37 and 91 match. Timing was not measured. The Mermaid flow was inspected against the exporter and preflight. Hosted rendering remains unverified.

```sh
fixture=research/language-design/RT-01/PUBLIC-ASSIGNMENT-PREFLIGHT-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" > public-preflight.json
cmp "$fixture/evidence.json" public-preflight.json
python3 -B -m unittest discover -s agent-test-tasks -q
```
