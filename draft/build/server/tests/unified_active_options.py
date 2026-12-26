"""Recover the selected portable libm integer Option providers through ordinary MCP."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_record_mutation import run_native_witness
from unified_first_block_e2e import stock_body
from unified_size_spelling_e2e import public_function
import unified_stdlib_byte_sequence_e2e as search
from unified_parameter_discovery import query, exact, LINUX, clean_git_package
from unified_cycle_e2e import session, create, publish, scope, verify
from unified_size_spelling_e2e import digest, apply

DRAFT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(DRAFT.parent / "tools/bootstrap"))
from active_size_closure import numerical_plan, floating

from bootstrap_current_unified_regenerate import io, first, OPEN_STDLIB, OPEN_SYSCALLS
from active_linux_metadata_e2e import author_open


def reject(c):
    ops, _, _, _, _, functions, names, _ = numerical_plan()
    op = functions[names["try_to_u8_f80"]]
    rule, = [o for o in ops if o.get("id") == op["provided_contract"]["local"]]
    bad = dict(op, canonical_body=op["canonical_body"].replace("Some(0u8)", "None"))
    api, = [o for o in ops if o.get("name") == "libm.try_to_u8_f80"]
    binding, = [o for o in ops if o["op"] == "bind" and o["interface"]["local"] == api["id"]]
    ws = apply(c, create(c, "libm"), "reject", [rule, bad, dict(api, signature=op["signature"]), binding])
    report = c.call("verify_workspace", scope(ws))["report"]
    check, = [r for r in report["report"]["floating_checks"] if r["kind"] == "body_conformance"]
    assert not report["ok"] and check["status"] == "REJECTED" and check["failed"] == "body-postcondition"
    assert check["counterexample"]["result"] == {"type": "Option<U8>", "variant": "None"}
    assert not query(c, scope(ws), [exact("F80")], runtime_profile="auto")["matches"]
    assert c.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"


def stage(c):
    ops, ids, _, _, _, functions, names, _ = numerical_plan()
    keep = {k for k, op in functions.items() if "Option<" in op["signature"]}
    assert len(keep) == 8
    bindings = [o for o in ops if o["op"] == "bind" and ids[o["implementation"]["local"]] in keep]
    interfaces = {o["interface"]["local"] for o in bindings}
    contracts = {functions[k]["provided_contract"]["local"] for k in keep}
    chosen = [o for o in ops if o.get("id") in interfaces | contracts] + bindings
    plan = chosen, ids, keep, keep, set(), {k: functions[k] for k in keep}, names, set()
    ws, pins = floating.stage(c, create(c, "libm"), plan)
    mapping = json.loads((DRAFT/"reports/implementation-073-075-libm-lane-b1ae6e0d.json").read_text())["implementations"]
    assert pins == {k: mapping[k] for k in keep}
    checks = verify(c, ws)["report"]["report"]["floating_checks"]
    assert len(checks) == 16
    assert {(r["implementation_hash"], r["kind"]) for r in checks} == {
        (pin, kind) for pin in pins.values() for kind in ("body_conformance", "public_refinement")}
    assert all(r["contract_hash"] == CONTRACT and r["status"] == "VERIFIED"
               and not r.get("primitive_assumptions") for r in checks)
    published = publish(c, ws)
    stored = floating.records(c)
    for old, pin in pins.items():
        row = stored[pin]
        assert row["providedContractHash"] == CONTRACT
        assert row["canonicalTextVersion"] == 1
        assert row["canonicalBody"].split() == functions[old]["canonical_body"].split()
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    return published


CONTRACT = "bf36047578ddeee54cfd8ad184fd7db45f08f640b2eabcadeb64f3d2fd5a5769"
FIRST = "fa38e20e0acf48d234b60979c9f7ffab78184c40e05ee18793e266caf2fac1fc"
FEATURES = ["lang.type.f80", "lang.type.i64", "lang.type.u64"]


def selected_stdlib(client):
    transfer = json.loads(io.REVIEW.read_text())
    seek = json.loads(io.LSEEK_REVIEW.read_text())
    seed = io.author_builtin(client, transfer["descriptor_catalog"])
    metadata = json.loads(io.METADATA_REVIEW.read_text())
    syscalls, implementations = io.author_syscalls(client, seed, transfer, seek, metadata=metadata)
    io.check_named_syscalls(client, implementations)
    io.author_stdio(client, syscalls, transfer)
    builtin, _, _, _ = first.author_providers(
        client, builtin=seed, stdlib_workspace=first.open_workspace(client, first.STDLIB),
    )
    first.author_stdlib(client)
    io.author_file_seek(client, seek)
    stdlib = author_open(client, builtin, transfer, metadata, providers_ready=True)
    assert stdlib["version_hash"] == OPEN_STDLIB and syscalls["version_hash"] == OPEN_SYSCALLS
    assert len(first.package_tables(client, "stdlib")["functions"]) == 25
    print("Selected Linux stdlib", OPEN_STDLIB)
    return [builtin, syscalls, stdlib]

def first_byte(c):
    original, signature, source = search.fixture("first_byte", search.ORIGINAL)
    operations = search.operations("first_byte", signature, source, search.SEARCH_RULE)
    base = create(c, "stdlib")
    sig, body, contract = stock_body("0f467c51")
    generic = public_function("stdlib", "result_ok", sig, body)
    for change in (generic[0], generic[2]):
        change.update(arch="x86_64", os="linux")
    plain = dict(op="put_contract", id="plain", rules=[])
    for key, bad in [("inactive", body.replace("None", "Some(item)")),
                     ("variant", body.replace("Ok(item)", "Other(item)")),
                     ("discard", body.replace("Some(item)", "None"))]:
        assert body != bad
        error = apply(c, base, key, [plain, dict(generic[0], canonical_body=bad)], succeeds=False)
        assert error["code"] in {"ValidationFailed","InvalidArguments"}
    ws = apply(c, base, "search", operations + [plain] + list(generic))
    assert ws["identities"]["plain"] == contract
    assert ws["identities"]["result_ok"] == "1947213cf368f2656ee0d83f25f0f9561395c974f29fdde9be3d48e35bcdfca6"
    assert ws["identities"]["first_byte"] == FIRST
    report = verify(c, ws)["report"]["report"]
    checks = report["sequence_checks"]
    assert {r["kind"] for r in checks} == {"body_conformance", "public_refinement"}
    assert all(r["status"] == "VERIFIED" and r["implementation_hash"] == FIRST for r in checks)
    pub = publish(c, ws)
    search.inspect(c, FIRST, original)
    return pub


def discover(c, selection):
    params = [exact("F80")]
    rows = query(c, selection, params, runtime_profile="auto", only_features=FEATURES)["matches"]
    assert len(rows) == 8, rows
    for row in rows:
        ty = row["interface_name"].removeprefix("libm.try_to_").removesuffix("_f80")
        assert row["function_signature_content"] == f"(value: F80) -> Option<{ty.upper()}>"
        assert row["binding_target"] == {"arch": "", "os": ""}
        assert row["contract_hash"] == CONTRACT
        assert row["eligibility"]["required_features"] == [f for f in FEATURES if ty == "i64" or f != "lang.type.i64"]
    for missing in ("lang.type.f80", "lang.type.u64"):
        assert not query(c, selection, params, runtime_profile="auto",
                         only_features=[f for f in FEATURES if f != missing])["matches"]
    found = query(c, selection, [exact("U8"), exact("ByteSlice")])["matches"]
    first, = [r for r in found if "interface_name" in r]
    assert first["version_hash"] == OPEN_STDLIB
    assert first["impl_hash"] == FIRST and first["interface_name"] == "stdlib.first_byte"
    assert first["function_signature_content"] == "(bytes: ByteSlice, needle: U8) -> Option<USize>"
    assert first["interface_hash"] == "55aa115f24d8222fd03f9cd71c241518b30d6ae6c01b792f3b86b4a883bcad66"
    assert not query(c, selection, [exact("Result<Bool, I32>")])["matches"]
    selected = [exact("ByteSlice"), exact("U8")]
    assert not query(c, selection, selected, runtime_profile="auto", only_features=[])["matches"]
    available, = query(c, selection, selected[::-1], runtime_profile="auto",
                       only_features=["lang.type.u64"])["matches"]
    assert available["eligibility"]["required_features"] == ["lang.type.u64"]
    assert available == dict(first, eligibility=available["eligibility"])
    return rows, available


def native(c, work, level, rows, first):
    def build(row):
        return c.call("build_package", dict(package_name=row["package_name"], target=LINUX,
                      expected_version_hash=row["version_hash"], optimize=bool(level)))
    built = build(rows[0])
    # These are the integral provider leaves. The language-level conversion
    # caller is required to truncate its input before passing it to this leaf.
    calls = []
    for row in rows:
        symbol = built["exports"][row["interface_name"]]
        ty = row["function_signature_content"].split("<")[1][:-1].lower()
        calls.append(f"assert_eq!(llmlang_native::{symbol}(x), value.and_then(|v| {ty}::try_from(v).ok()));")
    run_native_witness(work, built, level, "integral", """
fn main() {
    for sign in [0u16, 0x8000] {
        for e in [-16383i32, -1, 0, 1, 6, 7, 8, 14, 15, 16, 30, 31, 32, 62, 63, 64, 16384] {
            for mantissa in [1u64<<63, (1<<63)+1, 3<<62, u64::MAX] {
                let m = if e == -16383 { mantissa & !(1<<63) } else { mantissa };
                let head = sign | ((e+16383) as u16);
                let mut raw = [0u8;10];
                raw[..8].copy_from_slice(&m.to_le_bytes());
                raw[8..].copy_from_slice(&head.to_le_bytes());
                let x = unsafe { core::mem::transmute::<[u8;10],llmlang_native::F80>(raw) };
                let value = if m == 0 { Some(0i128) }
                    else if !(0..=63).contains(&e) || m.trailing_zeros() < (63-e) as u32 { None }
                    else { Some((m >> (63-e)) as i128 * if sign == 0 {1} else {-1}) };
""" + "\n".join(calls) + "\n}}}}")
    built = build(first)
    symbol = built["exports"][first["interface_name"]]
    generic = built["exports"]["stdlib.result_ok"]
    run_native_witness(work, built, level, "first", f"use llmlang_native::{{{symbol} as first,{generic} as ok}};" + """
fn main() {
    assert_eq!(ok::<bool,i32>(Ok(false)), Some(false));
    assert_eq!(ok::<bool,i32>(Ok(true)), Some(true));
    assert_eq!(ok::<bool,i32>(Err(i32::MIN)), None);
    for byte in 0..=255u8 {
        let other = byte.wrapping_add(1);
        assert_eq!(first(&[other,byte,byte],byte).unwrap(), Some(1u64));
        assert_eq!(first(&[other],byte).unwrap(), None);
    }
}""")


def consumer(c, packages):
    base = create(c, "client")
    imports = [dict(op="put_import", type="native_package", library=p["package_name"], version=p["version_hash"])
               for p in (packages[0],packages[-1])]
    wrong = apply(c, base, "missing", [dict(imports[0], version="0"*64)], succeeds=False)
    assert "unavailable unified package" in wrong["message"], wrong
    return apply(c, base, "pins", imports)


def run(server, work):
    with session(server, work/"refused") as c:
        reject(c)
        first_byte(c)
    with session(server, work/"author") as c:
        packages = [stage(c), *selected_stdlib(c)]
        ws = consumer(c, packages)
        before = c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})
        rows, first = discover(c, scope(ws))
        assert before == c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})
        assert {r["impl_hash"] for r in rows} == set(floating.records(c))
        raw = {p["package_name"]: floating.records(c,p["package_name"]) for p in (packages[0], packages[-1])}
        print("discovery", len(rows), first["impl_hash"])
        paths = [clean_git_package(work/p["package_name"], p) for p in packages]
    for store in ("file", "sqlite"):
        with session(server, work/store, store) as c:
            for path, pub in zip(paths, packages):
                assert c.call("import_package", {"path": str(path)})["version_hash"] == pub["version_hash"]
            for name, expected in raw.items():
                assert floating.records(c, name) == expected
            ws = consumer(c, packages)
            actual = discover(c, scope(ws))
            assert actual == (rows, first), (actual[0][0], rows[0])
            for level in (0, 3):
                native(c, work, level, rows, first)
                print(store, level, "1603 observations")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(), Path(tmp))
