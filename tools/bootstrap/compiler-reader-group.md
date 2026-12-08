# ADR-016 compiler and reader integration group

The group starts at the final candidate for [PR #985](https://github.com/aivibeflow/LLMLang/pull/985),
`3cffabb15c3cd1403d2761415031f04ffa71567a`. Its tree
`c5c5d6c6806e10803e423431599a115ba9669436` is byte-identical to the
tree of merge result `5b1f6a97edac5af38715d53ee8def26f4e804163`.
The group preserves the candidate's compiler kernel package, runtime
changes, and workflows.

| Source revision | Effective changes in this group |
| --- | --- |
| `851eda8e0f61ae4e672625e60d74cef6b50fd948` | Base of the Stage 0 executable-profile patch. The candidate already contains the scalar profile. |
| `3d330a16e29a0b6f2a520a3e8bf90b8ad67e5996` | Hosted executable bundle profile. |
| `364c533136f1a452878f960ae376a8f65f02a316` | Freestanding executable profile. The applied combined Stage 0 patch has stable patch ID `88c3f9788c27017f7bf8e067d796778385b5b38b`, matching the full source range from the scalar profile. |
| `68be636212204e1f2856c350455cbe9f260c07bd` | Typed SPG framing and frame-content checks, carried in the selected reader snapshot. |
| `4914fdf840dbc2c9103b901f6741043e4c7d3f92` | Ordered records and index checks, carried in the selected reader snapshot. |
| `d9bf2b67caa9ac0309c90213a798ab6bfd674571` | Selected declaration reader package and its dedicated native test, copied byte for byte. The package snapshot is `e18edcc5fd74553845f3f537af0795c3a76ea659b15511bb9a0cd5998c2ecc56`. |
| `5e4912aff9d1ff3a40b713cea1196500ec157f22` | Kernel conformance with pinned solver and binary stdin. |
| `7bf3d9158a9ffefc6395b3017870df20cd5e8ddf` | Combined clean seed suite. |
| `1a030bf3b7a168f089edd2e9525dea7879fc6afa` | Canonical one-interface replay fixture and runner. |
| `7c2b523054044a2dd3251b9696fe2255ff7b861d` | Replay through the real reader's indexed mode. |
| `0a9671e2be34ea9846b9e0eb980ef13c57133b69` | Native source conformance boundary and independent component controls. The selected harness paths match this revision byte for byte. |

The clean seed suite still archives the LS1 kernel fixture from
`d8f9469c1db0ce75eeadaacbd3d6de25c9e7df41` and the freestanding
framing fixture from `aae7e37715a2cf23c7a82fc8dbd32a8fa4637448`.
For the component check, archive the LSC kernel package from
`f2d398a33bffc08c92998188fede858926249b6e`. These three fixture packages
are external Git inputs to the checks. The LSC implementation and the
call projector at `d450e4ee9ab83378658219206beab00f428dc7cf` remain
separate changes. This group also leaves the binding reader at
`5dd63805d41ffc5ca94855cc1a4b1bfcac4bac01` for separate integration.

## Reproduce the checks

From a clean group checkout with the pinned Git objects, run the
[clean seed suite](README.md#reproduce-the-seed-built-kernel-and-reader-together).
Its artifact directory is `suite` in the commands below. Fetch the
three fixture commits above and the pinned Stage 0 commit before the
offline build if they are missing locally.

Build the group's Stage 0 from its own sources into a separate fresh
target. Use the same Rust 1.85.1 bin directory, prepared Cargo home,
Z3 4.13.3 executable, and SHA-256-pinned linker driver as the seed suite.
Set `work` to an existing fresh directory, `rust_bin` to the toolchain's
bin directory, `bootstrap_linker` to the absolute linker path, and export
`CARGO_HOME` and `Z3`.

```sh
export RUSTC="$rust_bin/rustc"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$bootstrap_linker"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER=""
"$rust_bin/cargo" build --locked --offline --manifest-path draft/build/server/Cargo.toml \
  --target x86_64-unknown-linux-gnu --target-dir "$work/group-target" --bin llmlang-stage0

mkdir "$work/lsc-source"
git archive f2d398a33bffc08c92998188fede858926249b6e draft/packages/bootstrap_scalar |
  tar -x -C "$work/lsc-source"
PYTHONPATH="$PWD/draft/build/server/tests" python3 -B - "$work" <<'PY'
import json
from pathlib import Path
import sys
from stage0_kernel_e2e import prepare_bundle

work = Path(sys.argv[1]).resolve()
for name, package in (
    ("declarations", Path("draft/packages/bootstrap_spg_framing").resolve()),
    ("lsc", work / "lsc-source/draft/packages/bootstrap_scalar"),
):
    bundle = work / f"{name}-bundle"
    index = prepare_bundle(bundle, package)
    (bundle / "stage0-bundle.json").write_text(json.dumps(index) + "\n", encoding="utf-8")
PY

seed="$work/group-target/x86_64-unknown-linux-gnu/debug/llmlang-stage0"
for name in declarations lsc; do
  "$seed" "$work/$name-bundle" > "$work/$name.rs"
  "$seed" "$work/$name-bundle" > "$work/$name-repeat.rs"
  cmp "$work/$name.rs" "$work/$name-repeat.rs"
  "$RUSTC" --edition=2021 --target x86_64-unknown-linux-gnu -C overflow-checks=yes \
    -C "linker=$bootstrap_linker" "$work/$name.rs" -o "$work/$name"
done

package="$suite/kernel-bundle/bootstrap_scalar"
"$work/declarations" package "$package" c95714c74986c4e26be49b15fcc712f501fdf3ca4eb3dc4f6c0d6d2dceac3fae
status=0
"$work/declarations" package "$package" "$(printf '%064d' 0)" || status=$?
test "$status" -eq 1

python3 -B tools/bootstrap_package_replay_e2e.py --reader "$work/declarations" \
  --kernel "$suite/kernel" --rustc "$RUSTC" --linker "$bootstrap_linker" --output "$work/replay"
PYTHONPATH=tools python3 -B -m bootstrap.native_source_e2e --reader "$work/declarations" \
  --kernel "$work/lsc" --rustc "$RUSTC" --linker "$bootstrap_linker" \
  --interface scalar_call_fixture.compute --output "$work/native-components" --components-only
python3 -B -m unittest discover -s tools
```

Rerun the last conformance command without `--components-only` and
with a new output path to check the missing-capability gate. With no
native selector and projector, it must exit 1, emit no stdout, and
create no evidence directory. The three successful receipts qualify
seed-built components and pinned replay. Native selection, full
package-to-Rust conformance, and Stage 2 remain separate milestones.

## Verified run

The clean source tree
`fbb4a3dc6eaf6b1a35199797061e7d565a571fd5` passed all 61 tool tests.
The fresh group-built Stage 0 emitted byte-identical Rust on the repeated
declaration-reader and LSC-kernel runs. The declaration reader accepted
the pinned manifest and snapshot declaration with empty stdout and
stderr. The false snapshot ID returned 1 with both streams empty.

| Successful evidence scope | SHA-256 of the recorded receipt |
| --- | --- |
| `seed-built-kernel-and-reader-conformance` | `daf2ad06e6337d6bac97b595bb3030b9a30d0852e376622650aac4fc820ab8e6` |
| `pinned-package-replay` | `c8044ddf86fb54f676bb95dce916fef6e818bb58c2d709310fb68a718483c0a7` |
| `native-source-components-only` | `f888dc28336870be30309fc077fd437936d2681c51acc8a8882846ab1cee6a9b` |

The full native-source invocation exited 1 with
`MissingNativeCapability`, empty stdout, and no evidence directory.
