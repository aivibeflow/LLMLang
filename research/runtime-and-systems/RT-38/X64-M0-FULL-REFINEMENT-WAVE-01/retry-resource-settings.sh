#!/usr/bin/env bash
set -euo pipefail
setup=$(pwd -P)
settings="$setup/replay-home/.isabelle/etc/settings"
preferences="$setup/replay-home/.isabelle/etc/preferences"
test ! -e "$settings"
(
    cd replay-home/.isabelle/heaps
    sha256sum --check --strict "$setup/attempt-01/fresh-heaps.sha256"
) > retry-inherited-heaps.log
printf '%s\n' 'ISABELLE_TOOL_JAVA_OPTIONS="-Djava.awt.headless=true -Xms256m -Xmx2g -Xss16m"' > "$settings"
sed -i 's/^threads = 2$/threads = 1/' "$preferences"
printf '%s\n' 'parallel_proofs = 0' >> "$preferences"
cp "$settings" retry-isabelle-settings
cp "$preferences" retry-isabelle-preferences
(
    export USER_HOME="$setup/replay-home"
    for option in skip_proofs quick_and_dirty system_heaps document_variants threads parallel_proofs; do
        printf '%s=' "$option"
        Isabelle/bin/isabelle options -b -g "$option"
        printf '\n'
    done
    Isabelle/bin/isabelle getenv ISABELLE_TOOL_JAVA_OPTIONS ISABELLE_HEAPS ISABELLE_HEAPS_SYSTEM
) > retry-effective-options.log
