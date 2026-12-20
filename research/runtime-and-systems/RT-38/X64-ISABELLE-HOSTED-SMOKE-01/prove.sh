#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C.UTF-8

readonly isabelle=/home/isabelle/Isabelle/bin/isabelle
export USER_HOME
USER_HOME=$(mktemp -d /tmp/llmlang-isabelle-home.XXXXXXXX)
export HOME=$USER_HOME
trap 'rm -rf -- "$USER_HOME"' EXIT

version=$("$isabelle" version)
printf 'isabelle_version=%s\n' "$version"
[[ $version == Isabelle2025-2 ]]
user_settings=$("$isabelle" getenv -b ISABELLE_HOME_USER)
user_heaps=$("$isabelle" getenv -b ISABELLE_HEAPS)
system_heaps=$("$isabelle" getenv -b ISABELLE_HEAPS_SYSTEM)
printf 'isabelle_user=%s\nisabelle_user_heaps=%s\nisabelle_system_heaps=%s\n' "$user_settings" "$user_heaps" "$system_heaps"
[[ $user_settings == "$USER_HOME/"* && $user_heaps == "$user_settings/"* ]]
[[ $system_heaps == /home/isabelle/Isabelle/heaps ]]
[[ ! -d $user_heaps || -z $(find "$user_heaps" -type f -print -quit) ]]
for option in skip_proofs quick_and_dirty; do
    value=$("$isabelle" options -b -g "$option")
    printf 'effective_%s=%s\n' "$option" "$value"
    [[ $value == false ]]
done

strict=(-j 1 -v -o threads=1 -o skip_proofs=false -o quick_and_dirty=false -o system_heaps=false)
valid_log="$USER_HOME/valid.log"
"$isabelle" build "${strict[@]}" -d /study/valid LLMLang_Smoke_Valid 2>&1 | tee "$valid_log"
grep -Fq 'Finished LLMLang_Smoke_Valid (' "$valid_log"
echo 'valid_session_exit=0'

failure_log="$USER_HOME/invalid.log"
invalid_status=0
"$isabelle" build "${strict[@]}" -d /study/invalid LLMLang_Smoke_Invalid > "$failure_log" 2>&1 || invalid_status=$?
cat "$failure_log"
printf 'invalid_session_exit=%d\n' "$invalid_status"
bash /study/require-invalid-proof.sh "$invalid_status" "$failure_log"
echo 'qualification=passed'
