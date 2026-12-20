#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C.UTF-8
export L4V_ARCH=X64

readonly isabelle=/home/isabelle/Isabelle/bin/isabelle
export USER_HOME
USER_HOME=$(mktemp -d /tmp/llmlang-execspec.XXXXXXXX)
export HOME=$USER_HOME
finish() {
    local status=$?
    for metric in memory.peak memory.events cpu.stat; do
        if [[ -r /sys/fs/cgroup/$metric ]]; then
            printf 'cgroup_metric=%s
' "$metric"
            cat "/sys/fs/cgroup/$metric"
        fi
    done
    rm -rf -- "$USER_HOME"
    exit "$status"
}
trap finish EXIT

version=$("$isabelle" version)
printf 'isabelle_version=%s\n' "$version"
[[ $version == Isabelle2025-2 ]]
user_settings=$("$isabelle" getenv -b ISABELLE_HOME_USER)
user_heaps=$("$isabelle" getenv -b ISABELLE_HEAPS)
system_heaps=$("$isabelle" getenv -b ISABELLE_HEAPS_SYSTEM)
printf 'architecture=%s\nisabelle_user=%s\nisabelle_user_heaps=%s\nisabelle_system_heaps=%s\n' \
    "$L4V_ARCH" "$user_settings" "$user_heaps" "$system_heaps"
[[ $user_settings == "$USER_HOME/"* && $user_heaps == "$user_settings/"* ]]
[[ $system_heaps == /home/isabelle/Isabelle/heaps ]]
[[ ! -d $user_heaps || -z $(find "$user_heaps" -type f -print -quit) ]]
for option in skip_proofs quick_and_dirty; do
    value=$("$isabelle" options -b -g "$option")
    printf 'effective_%s=%s\n' "$option" "$value"
    [[ $value == false ]]
done

readonly presentation_option='document_variants='
variants=$("$isabelle" options -b -g document_variants "$presentation_option")
printf 'effective_document_variants=<%s>\n' "$variants"
[[ -z $variants ]]
(cd /home/isabelle/Isabelle && sha256sum --check --strict /isabelle-root-sources.sha256)

cd /l4v
sha256sum --check --strict /proof-inputs.sha256
"$isabelle" build -b -v -j 1 -o threads=1 -o document=false -o "$presentation_option" -o system_heaps=false \
    -o skip_proofs=false -o quick_and_dirty=false -d . ExecSpec 2>&1 | tee "$USER_HOME/build.log"
grep -Fq 'Finished ExecSpec (' "$USER_HOME/build.log"
if grep -Eq '^Preparing [^/]+/(document|manual) |Running lualatex' "$USER_HOME/build.log"; then
    echo 'An unexpected PDF phase ran during the proof-only qualification' >&2
    exit 1
fi
find "$user_heaps" -type f -name ExecSpec -print -quit | grep -q .
du -sb "$user_heaps"
find "$user_heaps" -type f -name ExecSpec -exec sha256sum {} \;
echo 'selected_execspec_exit=0'
