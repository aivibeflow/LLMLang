# Reproduce the RT-38 PC99 refinement attempt

Use a disposable Linux x86-64 directory with the capacity recorded in
[host-provisioned.log](host-provisioned.log). Fetch the exact dependency
trees as siblings of the case-sensitive `Isabelle` directory. The
upstream `l4v/isabelle` symlink resolves through the lowercase sibling
symlink created by the extraction script.

```sh
read -r l4v_pin seL4_pin <<'PINS'
12c300e75bb0ca0c82f76496fafacd7e614c0aba 62e345c240a15671484530b4e6e069ce266c28d7
PINS
mkdir l4v seL4
git -C l4v init -q
git -C l4v fetch --depth=1 https://github.com/seL4/l4v.git "$l4v_pin"
git -C l4v checkout --detach "$l4v_pin"
git -C seL4 init -q
git -C seL4 fetch --depth=1 https://github.com/seL4/seL4.git "$seL4_pin"
git -C seL4 checkout --detach "$seL4_pin"
python3 -m venv python-venv
python-venv/bin/pip install cmake==3.31.6 ninja==1.13.0 sel4-deps==0.9.0 psutil==7.2.2 lxml==6.1.1
```

The native compiler fixture used the MLton 20241230 [amd64 Ubuntu 24.04
static release package](https://github.com/MLton/mlton/releases/tag/on-20241230-release).
Deploy its unpacked tree at `mlton-bin`. Unpack the Debian trixie rsync
and popt packages under `native-tools` using `dpkg-deb -x`. The host
receipt records exact archive digests and the visible tool versions.
The launcher expects rsync at `native-tools/usr/bin/rsync` and the
package library under `native-tools/usr/lib/x86_64-linux-gnu`.
Read the host receipt for the other Python versions used.

Copy the case files into the disposable directory and run the following
from there. Layer download verifies the checked-in public manifest
before requesting each exact byte range and checks the completed layer.
Extraction checks four Isabelle ROOTs and identifies the shipped heap.
Use new control and target directories for an independent rerun.

```sh
python-venv/bin/python3 -u download-workbench-layer.py > layer-download.log
bash extract-workbench-layer.sh > workbench.log 2>&1
bash run-wave.sh
bash input-receipt.sh > generated-inputs.log
```

The launcher supplies a six-hour elapsed-work limit. Resource samples are
shared cgroup observations at 15-second intervals. The build does not
contact an external prover. The separate post-build witness uses Isabelle's
theorem-object and oracle dependency interfaces. It records exactly
the named initialization axioms available in the theorem context and
any matching nodes in the retained dependencies. A missing name in
retained nodes cannot discharge an axiom.

To recompute the archival receipt from the retained raw files, use
Python 3.12. The source roster requires the exact l4v checkout. The plot
uses Matplotlib 3.10.8.

```sh
python3 -B source-roster.py /absolute/path/to/l4v | cmp - source-roster.json
python3 -B replay-receipt.py . --check receipt.json
python3 -B receipt-controls.py . | cmp - receipt-controls.json
python3 -B plot-resources.py resource-samples.csv resources.svg
```

The first three terminal attempts have separate runner or JUnit
receipts. The fourth launcher stopped at the six-hour budget and
did not emit JUnit. Use its verbose log to recover the 12 passing
regression steps and active CKernel boundary. Readbacks use the
shared subject receipts for each terminal attempt.

```sh
for n in 01 02 03; do
    python3 -B replay-receipt.py "attempt-$n" --subject-dir . --check "attempt-$n/receipt.json"
done
python3 -B combine-sessions.py . | cmp - combined-sessions.json
```

The C-side tool recovery unpacked the recorded Debian trixie
`libxml2-utils` package at `native-tools` and prepended the task
Python and native-tool paths in the task's Isabelle user settings.
The wrapper control exercised the selected seL4 syscall XML schema
inside `isabelle env`. The isolated Scala probe used the shipped
workbench and the actual generated C input to compare its source
keys with and without the saved symbolic-directory setting.

The design theorem inspection runs separately after the replay.
It uses the exact fresh Refine heap left by the recorded attempt.
The two earlier witness diagnostics are preserved. To repeat the
observation with the replay workbench and heap directory, run
`bash inspect-design-heap.sh` from the disposable directory. The
export readback can also be run without the proof workspace.

```sh
python3 -B audit-design-export.py design-witness/Refine.refinement.yxml | cmp - design-witness/verified.json
```
