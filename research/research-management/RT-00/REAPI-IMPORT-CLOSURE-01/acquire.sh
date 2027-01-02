#!/usr/bin/env bash
# Acquire only the immutable upstream REAPI descriptor inputs and compiler.
set -euo pipefail

destination=$1
mkdir -p -- "$destination"
revision=e0c0554bfc8a37abf336c3e78070684367738e1d
google_version=0.0.0-20260130-c0fcb356
google_commit=c0fcb35628690e9eb15dcefae41c651c67cd050b

fetch_file() {
    gh api "repos/$1/contents/$2" --jq .content | base64 -d > "$destination/$3"
}

fetch_file bazelbuild/remote-apis "MODULE.bazel?ref=$revision" MODULE.bazel
fetch_file bazelbuild/remote-apis "MODULE.bazel.lock?ref=$revision" MODULE.bazel.lock
fetch_file bazelbuild/remote-apis "build/bazel/semver/semver.proto?ref=$revision" semver.proto
fetch_file bazelbuild/bazel-central-registry "modules/googleapis/$google_version/source.json" googleapis-bcr-source.json
fetch_file bazelbuild/bazel-central-registry "modules/protobuf/33.4/source.json" protobuf-bcr-source.json
for patch in module_dot_bazel.patch remove_upb_c_rules.patch; do
    fetch_file bazelbuild/bazel-central-registry "modules/googleapis/$google_version/patches/$patch" "$patch"
done
curl --fail --silent --show-error --location --max-time 120 \
    "https://github.com/googleapis/googleapis/archive/$google_commit.zip" -o "$destination/googleapis-c0fcb356.zip"
gh release download v33.4 --repo protocolbuffers/protobuf --pattern protobuf-33.4.bazel.tar.gz \
    --pattern protoc-33.4-linux-x86_64.zip --dir "$destination"
