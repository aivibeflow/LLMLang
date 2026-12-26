# Cold replay from the registered release

Use the [release instructions](../REPRODUCE.md) for the pinned trees,
workbench layer, Python and native tools. Use Python 3.12. In this run
the extracted Isabelle tree, image JSON files and tools live in
`/workspace/exp`. Set `study` to the absolute path of this split-02
directory in a clean checkout. Run the following with Bash, starting
with an empty home and the two listed source checkouts. Keep the exact
source path because C preprocessor line markers affect the raw digest.

```bash
set -euo pipefail
cd /workspace/exp
bash "$study/../controls.sh" >controls-summary.log 2>&1
export PATH="$PWD/python-venv/bin:$PWD/native-tools/usr/bin:$PWD/mlton-bin/bin:$PATH"
export LD_LIBRARY_PATH="$PWD/native-tools/usr/lib/x86_64-linux-gnu"
export PYTHONPATH="$PWD/python-venv/lib/python3.12/site-packages"
export USER_HOME="$PWD/fresh" L4V_ARCH=X64 LC_ALL=C.UTF-8
mkdir "$USER_HOME"
mkdir -p "$USER_HOME/.isabelle/etc"
cp "$study/../retry-isabelle-preferences" "$USER_HOME/.isabelle/etc/preferences"
settings="$USER_HOME/.isabelle/etc/settings"
cp "$study/../refine-retry-isabelle-settings" "$settings"
echo 'export PATH="/workspace/exp/python-venv/bin:/workspace/exp/native-tools/usr/bin:$PATH"' >> "$settings"
cat "$study/../c-file-symbolic-probe-isabelle-settings" >> "$settings"
cd /workspace/scratch/x64-m0-full-refinement-wave
ln -s /workspace/exp/Isabelle isabelle
make -C l4v/spec design-spec ASpec-files c-kernel >prep.log 2>&1
python3 -B "$study/sessions.py" prep.log >prep.json
cat >>"$settings" <<'SETTINGS'
export RT38_PARSER_INPUT_DIR="/workspace/scratch/x64-m0-full-refinement-wave/l4v/tools/c-parser/umm_heap/X64"
isabelle_directory '$RT38_PARSER_INPUT_DIR'
SETTINGS
isabelle/bin/isabelle build -c -b -v -j 1 -d "$PWD/l4v" CParser >parser.log 2>&1
python3 -B "$study/parser-check.py" >parser.json
! grep -E 'Missing session sources entry|Consumer thread failure' parser.log || exit 1
mv l4v/spec/cspec/c/build/X64/umm_types.txt first-umm.txt
make -C l4v/spec c-kernel >regenerate.log 2>&1
cmp first-umm.txt l4v/spec/cspec/c/build/X64/umm_types.txt
python3 -B "$study/sessions.py" regenerate.log >regenerate.json
bash "$study/replay.sh"
```

The first parser run reproduces the diagnostics. For a fresh proof-only
attempt install both directory aliases before the first make instead.
Keep the parser and UMM logs. Record incomplete progress traces separately. Require parser heap readback, zero
database results and no source diagnostic before relying on them.
The script creates a new overlay, checks the release inputs, compares
both resolver graphs and runs the actual build. Keep dry.log, build.log,
memory.csv and termination.json even on interruption. Use
`python3 -B "$study/sessions.py" build.log` before discarding the home.
The database and heap digests identify that run and can vary across builds.
Check the four named objects with [the existing witness](../split-01/witness)
only after all required session verdicts.

For offline readback run in split-02 without the proof home.

```bash
python3 -B check.py graph.tsv
python3 -B coverage.py | cmp - prior-coverage.json
```

The measured replay stopped at a new OOM. Before discarding the home,
record `python3 -B "$study/sessions.py" build.log >build.json` and run
`isabelle/bin/isabelle build -b -v -j 1 -d "$PWD/overlay" -n RT38_PC99_Design`.
Expect exit 1 and only Design unfinished for the observed prefix.
Offline, run `python3 -B audit.py | cmp - audit.log` in split-02.

## Bounded retry from the same private home

After the observed Design failure and the post-run preflight, run
`bash "$study/followup/run.sh"` in the same working directory.
This archives the initial logs and partial database under prior,
checks the five saved predecessor heaps and databases against build.json
and inserts only [these cut requests](followup/cuts.json). The script
refuses a changed predecessor, changed ROOT or unexpected dry-run roster.
The measured private heaps are unavailable in Git. For an independent
new run, prepare a separate checkout, reproduce the first attempt and
freeze its independently checked build.json in that checkout before
starting the bounded retry. Retain the original published evidence.
If the first outcome differs, report that difference separately.
Keep the overlay at the original path to retain the session identities.
Repeat the sessions.py readback on the new log. Offline, run
`python3 -B check.py followup/graph.tsv followup/cuts.json`.

After the measured interruption, the postflight targeted
`RT38_PC99_CNode` with the same dry-run options. The archived raw
trace and samples can be checked without Isabelle by running
`python3 -B retry-audit.py | cmp - followup/audit.log` in split-02.
Offline checks cannot reopen uncommitted heap or database bytes.
