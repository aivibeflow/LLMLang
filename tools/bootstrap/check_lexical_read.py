"""Ordinary MCP refusal of a locally closed File caller with unknown environment."""
from hashlib import sha256

from check_linux_loans import check_digest
import regenerate_linux_io as io


LEXICAL_READ_SOURCE = """{
    let options = Record_2a72ee77f894887df7b026e17b95d70c14a0e456b1bff0b4c8f8a1b051832f5d {
        access: Constant_04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b::ReadOnly,
        creation: Constant_62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b::OpenExisting,
        truncate: false,
        append: false,
    };
    let mut input = match stdlib::io::open(path, options) {
        Ok(opened) => opened,
        Err(cause) => return Err(Record_352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd { cause, transferred: 0u64 }),
    };
    let mut storage = [0u8; 6];
    let dst = &mut storage[..];
    let file = &mut input;
    let mut transferred = 0u64;
    let length = slice::len(dst) as U64;
    while transferred < length {
        match stdlib::io::read(file, &mut dst[transferred as USize..]) {
            Ok(Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47::Bytes(count)) => transferred += count,
            Ok(Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47::Eof | Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47::EmptyRequest) =>
                return Err(Record_352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd { cause: Constant_1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7::UnexpectedEof, transferred, }),
            Err(Constant_1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7::Interrupted) => continue,
            Err(cause) => return Err(Record_352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd { cause, transferred }),
        }
    }
    Ok(())
}
"""


def scoped_read(client, ws, generic):
    source = LEXICAL_READ_SOURCE
    signature = 'safe (path: ByteSlice) -> {"result":["Unit",{"struct_impl_hash":"352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd"}]}'
    operations = io.linux_function("stdlib", "lexical_read", signature, source)
    plain = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
    operations[0]["provided_contract"] = operations[1]["public_contract"] = plain
    error = io.apply(client, ws, "scoped-read", operations, succeeds=False)
    assert error["message"] == "scoped read lacks a verified closed process entry through disposal", error
    assert error["code"] == "ValidationFailed"
    evidence = error["verification"]
    check = evidence["lexical_check"]
    assert check["status"] == "REFUSED" and check["admitted"] is False, check
    check_digest("adr060/scoped-read-refusal/v1", check)
    for key, field in (("caller_composition", "caller"), ("site", "site"), ("returning_frame", "frame")):
        assert evidence[key] == generic[field]
    assert check["composition"] == generic["caller"]["query_hash"]
    assert check["source"]["loop_site"] == generic["site"]["query_hash"]
    assert check["source"]["initialized_array"] == dict(element="U8", length=6, value=0)
    assert check["source"]["local_types"] == generic["site"]["signature"]["parameters"]
    for key in ["local_extent", "retry", "stable_scope"]:
        assert check["checks"][key]["result"] == "unsat"
    for key in ["closed", "same_number_rebound", "changed_mode"]:
        assert check["checks"][key]["result"] == "sat"
    interval = evidence["interval"]
    assert interval["status"] == "PROVIDER_SLICES_ONLY", interval
    check_digest("adr060/read-slices/v1", interval)
    check_digest("adr052/closed-process-fd/v1", {**interval["environment"], "query_hash": interval["environment_hash"]})
    assert interval["scope"] == check["query_hash"] and interval["entry_point"] is None
    assert not interval["admitted"] and not interval["environment_applied"]
    assert not interval["process_closure_established"] and interval["environment"]["status"] == "ASSUMED"
    for root, count, edges in [("open", 11, 9), ("reader", 5, 4), ("cleanup", 3, 2)]:
        item = interval["slices"][root]
        assert item["root"] == generic["caller"][root]
        assert len(item["members"]) == count and len(item["links"]) == edges
        assert ["stdlib", generic["caller"]["cleanup"]] in item["members"]
        assert item["incomplete_feature_rows"] > 0
    controls = {}
    for name, old, new in [
        ("write_only", "ReadOnly", "WriteOnly"),
        ("create", "OpenExisting", "OpenOrCreate"),
        ("truncate", "truncate: false", "truncate: true"),
        ("forged_success", "=> opened,", "=> other,"),
        ("open_progress", "transferred: 0u64", "transferred: 1u64"),
        ("no_initializer", " = [0u8; 6]", ""),
        ("wrong_range", "storage[..]", "storage[1..]"),
        ("shared", "&mut input", "&input"),
        ("alias", "let dst", "let alias = &mut storage[..]; let dst"),
        ("consume", "let file", "stdlib::io::close(input); let file"),
        ("suffix", "transferred as USize", "0 as USize"),
        ("early_release", "continue", "{ stdlib::io::close(input); continue }"),
        ("retry_advance", "continue", "transferred += 1u64"),
        ("replace", "continue", "{ syscalls::dup3(1, 2, 0); continue }"),
        ("mode", "continue", "{ syscalls::fcntl(1, 4, 0); continue }"),
        ("sharing", "continue", "{ syscalls::clone(0); continue }"),
        ("opaque", "continue", "{ callback(input); continue }"),
        ("escape", "continue", "{ leak(&mut input); continue }"),
        ("wrong_receiver", "read(file,", "read(other,"),
    ]:
        assert source.count(old) == 1
        bad = dict(operations[0], canonical_body=source.replace(old, new))
        failure = io.apply(client, ws, f"lex-{name}", [bad], succeeds=False)
        assert failure["code"] == "ValidationFailed" and "verification" not in failure, failure
        assert failure["message"] in [
            "invalid scoped read acquisition, destination or exclusive loans",
            "File read_exact changed its exclusive suffix, progress update or outcome branches",
        ], failure
        controls[name] = failure["message"]
    assert client.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    return dict(source_sha256=sha256(source.encode()).hexdigest(), check=check, controls=controls, interval=interval)
