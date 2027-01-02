#!/usr/bin/env bash
# Recreate the ESP32 experiment environment using a prepared public distribution directory.
set -euo pipefail
if [[ $# != 2 ]]; then
    printf '%s\n' 'usage: install-locked-python.sh distribution-dir new-python-env' >&2
    exit 2
fi
study=$(cd "$(dirname "$0")" && pwd)
packages=$(realpath "$1")
environment=$2
[[ ! -e "$environment" ]]
python3 -m venv "$environment"
python_env=$(realpath "$environment")
temp_setup=$(mktemp -d "${TMPDIR:-/tmp}/llmlang-esp-python.XXXXXX")
trap 'rm -rf -- "$temp_setup"' EXIT
sed -nE '/^(pip|setuptools)==/p' "$study/requirements.lock" > "$temp_setup/packaging.lock"
pip_command=("$python_env/bin/python" -m pip --isolated install --no-cache-dir --no-index --no-deps --require-hashes --find-links "$packages")
"${pip_command[@]}" --requirement "$temp_setup/packaging.lock"
"${pip_command[@]}" --no-build-isolation --requirement "$study/requirements.lock"
"$python_env/bin/python" -m pip check
"$python_env/bin/python" -m pip freeze --all
