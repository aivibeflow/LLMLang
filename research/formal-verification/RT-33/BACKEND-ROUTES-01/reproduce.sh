#!/bin/bash
# Supply SERVER, BOOGIE, A, C and an empty absolute OUT directory.
set -euo pipefail
study=research/formal-verification/RT-33/BACKEND-ROUTES-01
mkdir -p "$OUT"
for item in cohort:40bd03868774efe339db8f4b4808f915091c0705 recovery:499ca023b9f09e05d764e91d700b00e3755d7a7d dependencies:dca15e94f29212a9efedce4858fb8d9a8878f19c imported:d2c7d9bec78cf9fa50572e554d746e8303f3fb6a; do
    name=${item%:*}
    revision=${item#*:}
    git worktree add --detach "$OUT/$name" "$revision"
    for seed in 37 91; do
        export PYTHONHASHSEED=$seed
        destination="$OUT/$name-$seed.json.gz"
        if [[ $name == imported ]]; then
            timeout 360 python3 -B "$OUT/$name/$study/imported.py" "$SERVER" "$BOOGIE" "$A" "$seed" "$destination" "$revision"
        else
            timeout 1800 python3 -B "$OUT/$name/$study/capture.py" "$SERVER" "$BOOGIE" "$A" "$C" "$destination" "$revision"
        fi
    done
done
for seed in 37 91; do
    python3 -B "$study/audit.py" "$seed" "$A" "$C" "$OUT" > "$OUT/audit-$seed.json"
done
cp "$study/compare.py" "$OUT/"
python3 -B "$OUT/compare.py"
