#!/bin/sh
# Recreate the two public inputs without reading other fixture values.
set -eu
d=research/language-design/RT-01
s=$d/PUBLIC-NEUTRAL-STOCK-DEV-01
python3 -B "$s/dev_projection.py" "$d/PUBLIC-NEUTRAL-RECORD-ROUTE-01" "$GATE.base"
python3 -B "$s/exit-correction/apply_correction.py" "$GATE.base" examples/0010-balance-transfer.md "$GATE"
