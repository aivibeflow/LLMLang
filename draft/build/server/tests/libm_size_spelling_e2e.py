"""Run the shipped libm controls through HTTP and pin its first unified type refusal."""
import argparse
from fractions import Fraction
from math import floor
import os
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, local, scope
from native_build_e2e import check_library_cases
from unified_duplicates_e2e import create, session


BUILTIN = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f"
LIBM = "0f114326d0c4d601298b6083612279e7232c2c0b34e98f2e974a88cb1daef253"
FLOOR = "00bc4640f1dd9fccd2440d7d7896606d5b505c82aed5d0cd376eea6493dbc5e8"


def e4m3fn_floor_table():
    """Decode E4M3FN as rationals and look up the exact encoding of each floor."""
    def decode(bits):
        exponent = (bits >> 3) & 15
        fraction = (bits & 7) + (8 if exponent else 0)
        sign = -1 if bits & 128 else 1
        return sign * Fraction(fraction, 8) * Fraction(2) ** (max(exponent, 1) - 7)

    special = {0x00, 0x80, 0x7F, 0xFF}
    encodings = {decode(bits): bits for bits in range(256) if bits not in special}
    encodings[0] = 0
    return [bits if bits in special else encodings[floor(decode(bits))]
            for bits in range(256)]


def check_native(built, work):
    names = ("simd_load_i32x4", "simd_store_i32x4", "simd_shuffle_i32x4",
             "simd_shufps_bits_i32x4", "floor_e4m3fn")
    imports = "\n".join(f"use llmlang_native::{built['exports'][f'libm.{name}']} as {name};"
                        for name in names)
    floor_values = repr(e4m3fn_floor_table())
    check_library_cases(built["artifact"], imports + f"""
        let floors: [u8; 256] = {floor_values};
        let left = [i32::MIN, -29, i32::MAX, 7];
        let right = [-11, 13, 32, -83];
        let mut got = [0; 4];
        for control in 0..=u8::MAX {{
            let read = |lanes: &[i32; 4], i| lanes[((control >> (2 * i)) & 3u8) as usize];
            let a = simd_load_i32x4(&left);
            let b = simd_load_i32x4(&right);
            simd_store_i32x4(&mut got, simd_shuffle_i32x4(a, control));
            assert_eq!(got, std::array::from_fn(|i| read(&left, i)), "shuffle {{control}}");
            simd_store_i32x4(&mut got, simd_shufps_bits_i32x4(a, b, control));
            assert_eq!(got, std::array::from_fn(|i| read(if i < 2 {{ &left }} else {{ &right }}, i)),
                       "pair {{control}}");
            let value = llmlang_native::F8E4M3FN::from_bits(control);
            assert_eq!(floor_e4m3fn(value).to_bits(), floors[control as usize], "floor {{control}}");
        }}
    """, work, "libm-size-spelling")


def exercise(binary):
    with TemporaryDirectory(prefix="llmlang-libm-size-") as temporary:
        work = Path(temporary)
        with session(binary, work / "store") as client:
            paths = DRAFT / "packages"
            libm = {"path": str(paths / "libm")}
            missing = client.call("import_package", libm, succeeds=False)
            assert missing["code"] == "MissingDependency" and "builtin" in missing["message"], missing
            assert client.call("import_package", {"path": str(paths / "builtin")})["snapshot_id"] == BUILTIN
            assert client.call("import_package", libm)["snapshot_id"] == LIBM
            graph = client.call("inspect_spg", {"snapshot_id": LIBM, "mode": "raw"})
            assert graph["manifest"]["dependencies"] == {"builtin": "0.4.32"}
            tables = graph["tables"]
            floor = tables["functions"][FLOOR]
            signature = tables["function_signatures"][floor["functionSignatureHash"]]["functionSignatureContent"]
            assert signature == "(value: F8E4M3FN) -> F8E4M3FN"
            built = client.call("build_package", {"snapshot_id": LIBM, "target": "linux-x86_64"})
            check_native(built, work)

            workspace = create(client, "libm")
            refused = client.call("apply_change_set", {
                **scope(workspace), "idempotency_key": "floor-from-published-libm",
                "operations": [
                    {"op": "put_contract", "id": "plain", "rules": []},
                    {"op": "put_function", "id": "floor", "signature": signature,
                     "canonical_body": floor["canonicalBody"], "provided_contract": local("plain")},
                ],
            }, succeeds=False)
            assert refused["code"] == "InvalidArguments", refused
            assert refused["message"] == "the unified profile does not admit the F8E4M3FN type", refused
            after = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
            assert after["revision"] == 0, after
    print("Shipped native libm: 512 lane-selection results and 256 exact E4M3FN floor results.")
    print("Unified floor authoring refused F8E4M3FN and left revision 0.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="unified-conformance server")
    args = parser.parse_args()
    rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
    if rustc is None and "LLMLANG_REAL_RUSTC" not in os.environ:
        parser.error("Rust is required to link the native libm harness")
    if rustc:
        os.environ.setdefault("LLMLANG_REAL_RUSTC", rustc)
    exercise(args.server.resolve(strict=True))
