#!/usr/bin/env bash
set -euo pipefail
cd l4v
git diff --quiet HEAD
git -C ../seL4 diff --quiet HEAD
printf 'l4v '; git log -1 --format='%H %T'
printf 'seL4 '; git -C ../seL4 log -1 --format='%H %T'
for root in spec/design spec/machine spec/cspec/c spec/abstract/document tools/c-parser; do
    [[ -d $root ]] || continue
    find "$root" -type f \( \
        -name 'Kernel_Config.thy' -o -name 'kernel_all*.c_pp' -o -name kernel_all_pp.c -o \
        -name gen_config.json -o -name CMakeCache.txt -o -name '*.sml' -o -name '*.sig' -o \
        -name 'umm_types.txt' -o -name 'KernelInc*.thy' -o -name 'kernel_all.c' -o \
        -name 'MachineTypes.thy' -o -name '*_H.thy' -o -name '*_B.thy' -o -name git-root.tex -o \
        -name gitrev.tex -o -name VERSION.tex \) -print0
done | sort -z -u | while IFS= read -r -d '' path; do
    if ! git ls-files --error-unmatch -- "$path" >/dev/null 2>&1; then
        printf 'generated '
        sha256sum "$path"
    fi
done
while IFS= read -r -d '' path; do
    printf '\nconfig excerpt %s\n' "$path"
    rg -n 'numDomains|ARCH_X86_64|PC99|FASTPATH|config_VTX|config_FPU|KernelPlatform:|KernelNumDomains:|KernelSel4Arch:|KernelFastpath:|KernelVTX:' "$path" || true
done < <(find spec -type f \( -name Kernel_Config.thy -o -name CMakeCache.txt \) -print0 | sort -z)
