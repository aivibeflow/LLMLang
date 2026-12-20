# RT-38 linked seL4_Yield dispatch on both exact PC99 images

The [ABI round trip](RT-38-SEL4-X64-BOCHS-YIELD.md) observed the architecture handler and the return to the user probe. A common entry breakpoint leaves the selected kernel operation unspecified. This follow-up checks whether the named non-MCS Yield arm corresponds to the actual branch and scheduler call sites exercised by both exact images.

## Static binding and runtime control

The [prior source and build receipt](SEL4-X64-BOCHS-YIELD-01/evidence.json) binds the generated Yield number to `-7` and identifies the non-MCS C profile. Its `SysYield` arm dequeues and appends the current thread's TCB (thread control block) and requests rescheduling. The common syscall tail calls `schedule` and `activateThread`. Visiting those two common sites alone cannot identify Yield.

The checker admits only the two archived whole ELF hashes and checks the earlier media receipt. It decodes the dispatch table base from the linked jump instruction, adds eight to the syscall number for the table index, and reads the little-endian target from the file-backed ELF load segment. It also decodes the four direct call destinations and checks their symbol names against the disassembly. Bochs breakpoints sample the addresses, registers and privilege during execution. The equal-width no-op uses the same user addresses and kernel breakpoints.

```mermaid
flowchart LR
  User["User probe passes Yield = -7"] --> Handler["Architecture handler"]
  Handler --> Dispatch["Common dispatcher"]
  Dispatch --> Slot["ELF table index 1 and reached Yield case"]
  Slot --> Queue["Dequeue and append call sites receive the same TCB"]
  Queue --> Tail["Schedule and activate call sites"]
  Tail --> Return["Return and restore user stack"]
  Control["Same-width no-op"] --> Return
```

Arrows show checkpoint order and the checked table and call edges. The no-op visits only the three user checkpoints. The runner compares those user snapshots and the three corresponding snapshots in the syscall run with the archived ABI observations.

## Results and limits

Both exact images enter the dispatcher with RDI holding signed `-7` and reach the same Yield case at `0xffffffff80814fa0` with RAX holding index 1. Each visit is bound to the table entry in that ELF. Both executions pass the same nonzero kernel TCB address to the dequeue and append call sites, reach `schedule` and then `activateThread`, and return to the original user probe. Each no-op control reaches the three user checkpoints without visiting any of the seven kernel checkpoints.

For [X64-M1 and X64-M2](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension), this is a bounded correspondence between the named source arm and the linked dispatch observed in both single-core emulator profiles. The breakpoint argument checks do not establish complete queue contents, fairness, the outcome with a second runnable thread or general C-to-ELF refinement. A second runnable thread could distinguish a scheduler that always picks the caller from one that follows the required queue policy. This fixture has just one runnable user thread.

## Reproduction

Use the pinned [PC99 build inputs](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction) and [GRUB and Bochs tools](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). Preserve the prior build outputs as `upstream-default.elf` and `fastpath-disabled.elf` in a single directory. The [runner](SEL4-X64-YIELD-DISPATCH-01/check.py) checks the hashes before using them. The [stable receipt](SEL4-X64-YIELD-DISPATCH-01/evidence.json) and [raw trace](SEL4-X64-YIELD-DISPATCH-01/raw-observation.json) preserve both profiles and both probe variants. The Mermaid order was checked against the runner and trace. Hosted rendering was outside local validation.

```sh
out=$(mktemp -d)
build=research/runtime-and-systems/RT-38/SEL4-X64-BUILD-SCOPE-01/check.py
python3 -B - "$build" "$SEL4_ARCHIVE" "$SEL4_TREE" "$BUILD_TOOLS" "$out" <<'PY'
from pathlib import Path
import runpy
import shutil
import sys

script, archive, tree, tool_root, out = (Path(arg).resolve() for arg in sys.argv[1:])
helper = runpy.run_path(str(script))
source, _ = helper["checked_source"](archive, tree, out)
commands, env, _ = helper["tools"](tool_root)
for profile in ("upstream-default", "fastpath-disabled"):
    helper["build"](source, profile, out, commands, env)
    shutil.copyfile(out / f"build-{profile}" / "kernel.elf", out / f"{profile}.elf")
    shutil.rmtree(out / f"build-{profile}")
PY

study=research/runtime-and-systems/RT-38/SEL4-X64-YIELD-DISPATCH-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out" "$BOOT_TOOLS" "$BOCHS_TOOLS" \
    --raw "$out/dispatch-debugger-$seed.json" > "$out/dispatch-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/dispatch-$seed.json" || exit 1
done
```
