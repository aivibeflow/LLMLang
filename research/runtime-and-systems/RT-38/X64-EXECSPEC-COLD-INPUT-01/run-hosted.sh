#!/usr/bin/env bash
set -euo pipefail

study=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
source_root=$(realpath -- "${1:?expected prepared sibling checkout directory}")
input_receipt=$(realpath -- "${2:?expected output directory from prepare.py}")
run_receipt=${3:?expected output directory for the new run}
target=${4:-ExecSpec}
case $target in
    ExecSpec) checkout_mount=/l4v ;;
    ASpec) checkout_mount="$source_root/l4v" ;;
    *) echo 'unsupported upstream session' >&2; exit 1 ;;
esac
proof_log="$run_receipt/${target,,}.log"
mkdir -p -- "$run_receipt"

readonly manifest=sha256:9bd33b183c399327c5d554fc8cde27c29b5d2b20cdc6fe7a604caa3f951018fc
readonly config=sha256:56809f7a384ef4164595061efd2899665ec5a57ada526dd8b0813b25eda70d77
readonly image="docker.io/makarius/isabelle@$manifest"
readonly disk_budget=8589934592

check_disk() {
    local available
    available=$(df -B1 --output=avail -- "$1" | awk 'NR == 2 { print $1 }')
    [[ $available =~ ^[0-9]+$ ]]
    printf 'space path=%s available_bytes=%s required_bytes=%s\n' "$1" "$available" "$disk_budget"
    ((available >= disk_budget))
}

sample_disk() {
    local available
    while true; do
        available=$(df -B1 --output=avail -- "$1" | awk 'NR == 2 { print $1 }')
        [[ $available =~ ^[0-9]+$ ]]
        printf '%s	%s
' "$(date +%s)" "$available"
        sleep 10
    done
}

run() {
    [[ $(git -C "$source_root/l4v" rev-parse HEAD) == 12c300e75bb0ca0c82f76496fafacd7e614c0aba ]]
    [[ $(git -C "$source_root/seL4" rev-parse HEAD) == 62e345c240a15671484530b4e6e069ce266c28d7 ]]
    git -C "$source_root/l4v" diff --quiet HEAD
    git -C "$source_root/seL4" diff --quiet HEAD
    (cd "$source_root/l4v" && sha256sum --check --strict "$input_receipt/proof-inputs.sha256")

    [[ $(uname -m) == x86_64 && $(docker version --format '{{.Server.Os}}/{{.Server.Arch}}') == linux/amd64 ]]
    [[ -z ${DOCKER_HOST:-} && -z ${DOCKER_CONTEXT:-} ]]
    [[ $(docker context inspect --format '{{.Endpoints.docker.Host}}' "$(docker context show)") == unix:///* ]]
    local store memory
    store=$(docker info --format '{{.DockerRootDir}}')
    if [[ $store != /* || ! -d $store ]]; then
        echo "Cannot measure the actual local Docker filesystem: $store" >&2
        return 1
    fi
    check_disk "$store"
    if [[ -d /var/lib/containerd ]]; then
        check_disk /var/lib/containerd
    fi
    memory=$(docker info --format '{{.MemTotal}}')
    [[ $memory =~ ^[0-9]+$ ]]
    printf 'docker_reported_host_memory_bytes=%s\n' "$memory"
    ((memory >= 12884901888))
    if [[ ${RT38_EXECSPEC_PROVISION:-0} == 1 ]]; then
        timeout --kill-after=20s 12m docker pull --platform linux/amd64 "$image"
        check_disk "$store"
        if [[ -d /var/lib/containerd ]]; then
            check_disk /var/lib/containerd
        fi
    fi
    docker image inspect "$image" > "$run_receipt/image-inspect.json"
    [[ $(docker image inspect --format '{{.Id}} {{.Os}}/{{.Architecture}}' "$image") == "$config linux/amd64" ]]

    printf 'epoch_seconds	available_bytes
' > "$run_receipt/proof-disk-samples.tsv"
    sample_disk "$store" >> "$run_receipt/proof-disk-samples.tsv" &
    sampler=$!
    trap 'kill "$sampler" 2>/dev/null || true; wait "$sampler" 2>/dev/null || true' EXIT
    printf 'proof_started_utc=%s
' "$(date --utc --iso-8601=seconds)"
    local status=0
    timeout --kill-after=45s 90m docker run --rm --pull=never --platform linux/amd64 --network none \
        --memory=12g --cpus=2 --cap-drop ALL --security-opt no-new-privileges --user isabelle \
        --mount "type=bind,src=$source_root/l4v,dst=$checkout_mount,readonly" \
        --mount "type=bind,src=$input_receipt/proof-inputs.sha256,dst=/proof-inputs.sha256,readonly" \
        --mount "type=bind,src=$study/HOSTED-DOCUMENT-RETRY-01/isabelle-root-sources.sha256,dst=/isabelle-root-sources.sha256,readonly" \
        --mount "type=bind,src=$study/heap-receipt.sh,dst=/heap-receipt.sh,readonly" \
        --mount "type=bind,src=$study/session.sh,dst=/execspec-session.sh,readonly" \
        --entrypoint /bin/bash "$image" /execspec-session.sh "$target" "$checkout_mount" 2>&1 | tee "$proof_log" || status=$?
    printf 'proof_finished_utc=%s
selected_container_exit=%s
' "$(date --utc --iso-8601=seconds)" "$status"
    return "$status"
}

run 2>&1 | tee "$run_receipt/host.log"
