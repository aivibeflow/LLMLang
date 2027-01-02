#!/usr/bin/env bash
set -eu
cd "$(git rev-parse --show-toplevel)"
export PYTHONHASHSEED=37
s=research/research-management/planning-and-synthesis
out=$1
mkdir -p "$out/pins"
run() { timeout 600 python3 -B "$@"; }
p=$s/SAME-WORKLOAD-ASPECT-COMPOSITION-01
run "$p/check.py" --raw "$out/parsed.json"
run "$p/compare.py" "$out/parsed.json" > "$out/publication"
run "$s/TYPED-CALLER-PUBLICATION-01/check.py" > "$out/caller"
p=$s/OWNED-EFFECT-ROLLBACK-01
run "$p/check.py" --checkout "$PWD" --cxx /usr/bin/g++ --observations "$out/raw.jsonl" > "$out/evidence.json"
run "$p/audit.py" "$out/raw.jsonl"
cmp "$p/observations.jsonl" "$out/raw.jsonl"
run "$s/MATCHED-BACKEND-VECTOR-JOINS-01/check.py" --readelf /usr/bin/readelf > "$out/backend"
p=$s/DESCRIPTOR-RENUMBER-INTERACTIONS-01
gzip -dc "$p/raw-observation.json.gz" > "$out/move.json"
run "$p/audit.py" "$out/move.json" > "$out/move"
p=$s/TYPED-DESCRIPTOR-PROVIDER-01
gzip -dc "$p/observations.json.gz" > "$out/typed.json"
run "$p/audit.py" "$out/typed.json" --checkout "$PWD" > "$out/typed"
p=$PWD/$s/CHECKED-READ-VECTOR-JOINS-01
run - "$p/preregister.json" "$out/pins" <<'PY'
import json,sys,subprocess,pathlib
for path,blob in json.load(open(sys.argv[1]))["pins"].items():
    target=pathlib.Path(sys.argv[2])/path
    target.parent.mkdir(parents=True,exist_ok=True)
    target.write_bytes(subprocess.check_output(["git","cat-file","blob",blob]))
PY
(cd "$out/pins"; run "$p/check.py" --protocol-stdin --ledger < "$p/preregister.json" > "$out/read.csv")
