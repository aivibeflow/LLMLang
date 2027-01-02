#!/usr/bin/env bash
# Build one copy of the exact DMA fixture using the prepared SDK environment.
set -euo pipefail
if [[ $# != 5 ]]; then
    printf '%s\n' 'usage: build.sh checkout esp-idf python-env cmake-bin work-dir' >&2
    exit 2
fi
checkout=$(realpath "$1")
sdk=$(realpath "$2")
python_env=$(realpath "$3")
cmake_bin=$(realpath "$4")
work_dir=$5
baseline=cb892961ffb18600f0ce3cfc7f08d733d96b3e1b
fragment=research/runtime-and-systems/RT-37/MCU-DMA-REPLAY-01
sdk_commit=2c211b236707889e8400c4dc5644dd5c4ee071e0

[[ $(git -C "$sdk" rev-parse HEAD) == "$sdk_commit" ]]
[[ -z $(git -C "$sdk" status --porcelain --untracked-files=no) ]]
[[ -z $(git -C "$sdk" submodule status --recursive | awk '/^[+-U]/{print}') ]]
mkdir -p "$work_dir/source" "$work_dir/tmp"
work_dir=$(realpath "$work_dir")
git -C "$checkout" archive "$baseline" "$fragment/esp" "$fragment/dma_case.c" "$fragment/dma_case.h" |
    tar -xf - -C "$work_dir/source"
project="$work_dir/source/$fragment/esp"
export IDF_PATH="$sdk" IDF_PYTHON_ENV_PATH="$python_env"
export TMPDIR="$work_dir/tmp"
export PATH="$python_env/bin:$cmake_bin:$PATH"
export CMAKE_BUILD_PARALLEL_LEVEL=4

python "$sdk/tools/idf.py" --no-hints -C "$project" -B "$work_dir/build" set-target esp32
python "$sdk/tools/idf.py" --no-hints -C "$project" -B "$work_dir/build" build
