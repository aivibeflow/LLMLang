#!/usr/bin/env bash
set -euo pipefail

study=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
bundle=${1:?expected new disposable bundle directory}
target=${2:-ExecSpec}
case $target in
    ExecSpec) preparer="$study/prepare.py" ;;
    ASpec) preparer="$study/../X64-ASPEC-HOSTED-01/prepare.py" ;;
    *) echo 'unsupported upstream session' >&2; exit 1 ;;
esac
mkdir -p -- "$bundle/evidence"
[[ ! -e $bundle/sources ]]
mkdir -- "$bundle/sources"

checkout() {
    local name=$1 commit=$2 source_path="$bundle/sources/$1"
    git init --quiet "$source_path"
    timeout --kill-after=10s 3m git -C "$source_path" fetch --no-tags --depth=1 "https://github.com/seL4/$name.git" "$commit"
    git -C "$source_path" checkout --quiet --detach FETCH_HEAD
    [[ $(git -C "$source_path" rev-parse HEAD) == "$commit" ]]
}

prepare() {
    checkout l4v 12c300e75bb0ca0c82f76496fafacd7e614c0aba
    checkout seL4 62e345c240a15671484530b4e6e069ce266c28d7
    python3 -B "$study/option-audit.py" "$bundle/sources/l4v" --session "$target" > "$bundle/evidence/root-options.json"
    python3 -B "$preparer" "$bundle/sources" "$bundle/evidence/prepared"
}

prepare 2>&1 | tee "$bundle/evidence/preparation-host.log"
