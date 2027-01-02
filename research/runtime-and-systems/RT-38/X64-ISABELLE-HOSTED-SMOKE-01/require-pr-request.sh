#!/usr/bin/env bash
set -euo pipefail

readonly marker=research/runtime-and-systems/RT-38/X64-ISABELLE-HOSTED-SMOKE-01/pr-1090.request
readonly prefix="X64-ISABELLE-HOSTED-SMOKE-01 REQUEST "

fail() {
    printf '%s\n' "$1" >&2
    exit 1
}

expected_head=${1:?expected PR head commit}
[[ $expected_head =~ ^[0-9a-f]{40}$ ]] || fail 'Expected a full PR head commit ID.'
head=$(git rev-parse --verify 'HEAD^{commit}')
[[ $head == "$expected_head" ]] || fail 'The checked-out commit differs from the PR head.'

ancestry=$(git show -s --format=%P "$head")
read -r -a parents <<< "$ancestry"
((${#parents[@]} > 0)) || fail 'The exact PR head requires one available parent.'
for parent in "${parents[@]}"; do
    [[ $parent =~ ^[0-9a-f]{40}$ ]] || fail 'Invalid PR parent.'
    git cat-file -e "$parent^{commit}" || fail 'The PR head parent is unavailable.'
done

# Merging another agent's branch cannot request another provisioning run.
if ((${#parents[@]} > 1)); then
    current=$(git ls-tree --full-tree "$head" -- "$marker")
    for parent in "${parents[@]}"; do
        prior=$(git ls-tree --full-tree "$parent" -- "$marker")
        if [[ -z $current || $current == "$prior" ]]; then
            echo false
            exit 0
        fi
    done
    fail 'Use a separate one-parent commit for a new request.'
fi
parent=${parents[0]}

change=$(git diff-tree --no-commit-id --name-status --no-renames -r "$parent" "$head" -- "$marker")
case $change in
    "" | $'D\t'"$marker")
        echo false
        exit 0
        ;;
    $'A\t'"$marker" | $'M\t'"$marker")
        ;;
    *)
        fail 'The PR head has an unsupported change at the request path.'
        ;;
esac

entry=$(git ls-tree --full-tree "$head" -- "$marker")
IFS=$'\t' read -r description path <<< "$entry"
[[ $path == "$marker" && $description =~ ^100644\ blob\ ([0-9a-f]{40})$ ]] ||
    fail 'The request path must name a regular, non-executable Git blob.'
blob=${BASH_REMATCH[1]}
[[ $(git cat-file -s "$blob") == $(("${#prefix}" + 4)) ]] || fail 'Unexpected request marker byte count.'
line=$(git cat-file blob "$blob")
[[ $line == "$prefix"[0-9][0-9][0-9] && $line != "${prefix}000" ]] ||
    fail 'The request marker has an invalid request value.'
git cat-file blob "$blob" | cmp -s - <(printf '%s\n' "$line") ||
    fail 'The request marker must have one ASCII line with one LF terminator.'
echo true
