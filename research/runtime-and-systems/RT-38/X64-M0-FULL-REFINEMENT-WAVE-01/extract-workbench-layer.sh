#!/usr/bin/env bash
set -euo pipefail
echo 'f7469e3dcdb67ea5c6876b5bd3e216c65aa130d917ca5c9ff52b8922026744eb  isabelle-workbench-layer.tar.gz' | sha256sum -c --strict
mkdir layer-files
tar -xzf isabelle-workbench-layer.tar.gz -C layer-files --no-same-owner --no-same-permissions home/isabelle/Isabelle
mv layer-files/home/isabelle/Isabelle Isabelle
(
    cd Isabelle
    sha256sum --check --strict ../isabelle-root-sources.sha256
    find heaps -name HOL -type f -print0 | xargs -0 -r sha256sum
)
test -x Isabelle/bin/isabelle
ln -s Isabelle isabelle
test -x l4v/isabelle/bin/isabelle
(
    export USER_HOME="$PWD/workbench-smoke-home"
    mkdir "$USER_HOME"
    Isabelle/bin/isabelle version
    Isabelle/bin/isabelle getenv ISABELLE_HEAPS_SYSTEM ISABELLE_HEAPS ISABELLE_HOME_USER
)
