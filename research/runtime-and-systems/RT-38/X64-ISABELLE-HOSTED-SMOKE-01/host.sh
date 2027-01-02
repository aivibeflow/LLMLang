#!/usr/bin/env bash
set -euo pipefail

study=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
receipt=${1:?expected receipt directory}
mkdir -p -- "$receipt"

readonly manifest=sha256:9bd33b183c399327c5d554fc8cde27c29b5d2b20cdc6fe7a604caa3f951018fc
readonly config=sha256:56809f7a384ef4164595061efd2899665ec5a57ada526dd8b0813b25eda70d77
readonly image="docker.io/makarius/isabelle@$manifest"
readonly pull_free_bytes=8589934592
readonly run_free_bytes=268435456

check_space() {
    local directory=$1 minimum=$2 bytes
    bytes=$(df -B1 --output=avail -- "$directory" | awk 'NR == 2 { print $1 }')
    if [[ ! $bytes =~ ^[0-9]+$ ]]; then
        echo "Cannot measure available bytes for $directory" >&2
        return 1
    fi
    printf 'space path=%s available_bytes=%s required_bytes=%s\n' "$directory" "$bytes" "$minimum"
    if ((bytes < minimum)); then
        echo "Cannot provision within the measured free space" >&2
        return 1
    fi
}

qualify() {
    echo "revision=$(git -C "$study" rev-parse HEAD)"
    printf 'runner_os=%s runner_arch=%s\n' "${RUNNER_OS:-local}" "${RUNNER_ARCH:-local}"
    printf 'image_manifest=%s image_config=%s\n' "$manifest" "$config"
    [[ $(uname -m) == x86_64 ]]
    [[ $(docker version --format '{{.Server.Os}}/{{.Server.Arch}}') == linux/amd64 ]]

    # The space sample must describe the filesystem used by the local daemon.
    socket=$(docker context inspect --format '{{.Endpoints.docker.Host}}' "$(docker context show)")
    [[ -z ${DOCKER_HOST:-} && -z ${DOCKER_CONTEXT:-} && $socket == unix:///* ]]
    docker_root=$(docker info --format '{{.DockerRootDir}}')
    if [[ $docker_root != /* || ! -d $docker_root ]]; then
        echo "Cannot resolve the local Docker data filesystem: $docker_root" >&2
        exit 1
    fi
    check_space "$docker_root" "$pull_free_bytes"
    if [[ -d /var/lib/containerd ]]; then
        check_space /var/lib/containerd "$pull_free_bytes"
    fi
    check_space "$receipt" "$run_free_bytes"

    docker pull --platform linux/amd64 "$image"
    docker image inspect "$image" > "$receipt/image-inspect.json"
    [[ $(docker image inspect --format '{{.Id}} {{.Os}}/{{.Architecture}}' "$image") == "$config linux/amd64" ]]
    check_space "$docker_root" "$run_free_bytes"
    if [[ -d /var/lib/containerd ]]; then
        check_space /var/lib/containerd "$run_free_bytes"
    fi
    check_space "$receipt" "$run_free_bytes"

    docker run --rm --pull=never --platform linux/amd64 --network none \
        --cap-drop ALL --security-opt no-new-privileges --user isabelle \
        --tmpfs /tmp:rw,nosuid,nodev,size=1073741824,mode=1777 \
        --mount "type=bind,src=$study,dst=/study,readonly" --entrypoint /bin/bash \
        "$image" /study/prove.sh 2>&1 | tee "$receipt/proof.log"
}

qualify 2>&1 | tee "$receipt/host.log"
