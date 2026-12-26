"""Group independently replayed refusals and derive a non-authoritative descriptor proposal."""
import argparse
from collections import defaultdict
import json
from pathlib import Path

import review_linux_providers as review
from review_linux_providers import io, old
import check_libc_decisions as decisions

DESCRIPTORS = {"dup", "dup3", "fchmod", "fsync", "ftruncate"}
# An integer register can describe an address or an operation on the address space.
ADDRESS = set("""msync map_shadow_stack munmap mremap madvise pkey_mprotect mmap mlock2
munlock mlockall munlockall mseal mlock mprotect remap_file_pages brk set_mempolicy_home_node
sysfs semctl io_destroy kcmp""".split())


def partition(row):
    outcome = row["outcome_class"]
    name = row["name"]
    if outcome not in ("value_range", "error_only"):
        return outcome
    words = row["projection"]["words"]
    kinds = {w["kind"] for w in words} - {"integer", "zero"}
    if "buffer" in kinds:
        extent, = [w["length_parameter"] for w in words if w["kind"] == "buffer"]
        if words[extent]["source"] != "usize":
            return "buffer_non_size_count"
        return "buffer_with_other_addresses" if len(kinds) > 1 else "buffer_other_operation"
    if "pointer" in kinds:
        return "pointer_and_path" if "c_string" in kinds else "pointer"
    if kinds:
        assert kinds == {"c_string"}
        return "path"
    if name in ADDRESS:
        return "integer_address_or_context"
    return "scalar_descriptor" if name in DESCRIPTORS else "other_scalar"


def literal(n):
    return dict(kind="integer", ty="usize", value=str(n))


def returning(manifest, builtin, row):
    # The ordinary wire shape is cross-checked against three reviewed instances.
    # These are proposed preimages only. They never feed the authority table.
    assert row["name"] in {"close", "lseek", "fcntl"} or partition(row) in ("scalar_descriptor", "other_scalar")
    call = row["projection"]["call"]
    args, params, abi = [literal(row["number"])], [], ["word"]
    widths = dict(u16="zero_extend_u16", u32="zero_extend_u32", i32="sign_extend_i32",
                  i64="word", u64="word", usize="word")
    for i, word in enumerate(row["projection"]["words"]):
        if word["kind"] == "zero":
            args.append(literal(0))
            abi.append("word")
        else:
            assert word["kind"] == "integer" and word["parameter"] == i == len(params)
            params.append(word["source"])
            abi.append(widths[word["source"]])
            args.append(dict(kind="binding", id=i))
    assert len(args) == 7 and row["projection"]["transfer"] == {"kind": "return"}
    assert row["prototype"].endswith(" -> I64")
    assert params == [v.split(": ")[1].lower() for v in row["prototype"].split(")")[0][1:].split(", ") if v]
    value = dict(kind="package_call", reference=call, arguments=args,
                 signature=dict(abi_operands=[dict(kind=k) for k in abi], result="i64"))
    ast = dict(encoding_version=1, body=dict(parameters=params, result="i64",
               statements=[dict(kind="return", value=value)]))
    fn = dict(io.TARGET, functionSignatureHash=row["signature"], providedContractHash=row["contract"])
    identity = old.semantic_identity(fn, ast)
    interface = dict(name="builtin.syscall", version_hash=builtin["version_hash"],
                     interface_hash=call["required_interface_hash"],
                     required_contract_hash=call["required_contract_hash"])
    edge = old.call_obligation(manifest, identity["impl_hash"], row["contract"],
                               builtin["implementations"]["builtin.syscall"], call["required_contract_hash"],
                               io.TARGET, interface, provider_inputs_hash=builtin["provider_inputs_hash"])
    return dict(**identity, interface_hash=old.interface_hash("syscalls."+row["name"], row["contract"],
                row["signature"]), obligation_hash=edge["obligation_hash"], ast=ast)


def packet(projection, replay, libc, combined):
    source = review.candidate(projection)
    assert replay["summary"] == old.read(review.SUMMARY)
    assert old.digest(source) == replay["summary"]["packet_digest"] and source == replay["comparison"]
    assert not source["admission"]
    manifest = review.table("manifest")
    groups = defaultdict(list)
    proposals, subset, scalars = {}, {}, {}
    controls = old.read(io.REVIEW.with_name("implementation-073-075-linux-io-replay.json"))["syscall_implementations"]
    for pin, row in source["rows"].items():
        name = row["name"]
        if name not in review.ACTIVE and partition(row) == "other_scalar":
            scalars[name] = returning(manifest, source["builtin"], row)
        if name in DESCRIPTORS | {"close", "fcntl", "lseek"}:
            candidate = returning(manifest, source["builtin"], row)
            if name in ("close", "fcntl"):
                control = controls[name]
                assert control["implementation_hash"] == candidate["impl_hash"]
                assert all(control[k] == candidate[k] for k in ("interface_hash", "obligation_hash"))
            elif name == "lseek":
                control = old.read(io.LSEEK_REVIEW)["wrapper"]["ordinary"]
                assert candidate["ast"] == control["canonical_ast"] and candidate["impl_hash"] == control["impl_hash"]
                assert candidate["obligation_hash"] == control["primitive_obligation"]["obligation_hash"]
            else:
                key = row["comparison"]["impl_hash"]
                subset[key] = source["catalog"]["wrappers"][key]
                assert subset[key]["syscall"] == name and subset[key]["number"] == row["number"]
                outcome = subset[key]["outcome"]
                descriptor = name in ("dup", "dup3")
                assert outcome == dict(kind="value_range", min_success=0, can_fail=True,
                                       max_success=2147483647 if descriptor else 0,
                                       meaning="file_descriptor" if descriptor else "status")
                candidate.pop("ast")
                proposals[name] = dict(historical=pin, comparison=key, signature=row["prototype"],
                                       signature_hash=row["signature"], number=row["number"], proposed=candidate)
        if name not in review.ACTIVE:
            assert replay["refusals"][name]["code"] in ("ValidationFailed", "InvalidArguments")
            groups[partition(row)].append(name)
    assert set(proposals) == DESCRIPTORS and set(scalars) == set(groups["other_scalar"])
    assert len({r["impl_hash"] for r in scalars.values()}) == len(scalars)
    remaining = [n for group in groups.values() for n in group]
    assert len(remaining) == len(set(remaining)) == 349 and set(remaining) == set(replay["refusals"])
    for names in groups.values():
        names.sort()
    bound = {b["implHash"]: b["interfaceHash"] for b in decisions.table("bindings")}
    names = {i["interfaceHash"]: i["name"] for i in decisions.table("interfaces")}
    private = {r["implHash"] for r in decisions.table("functions")} - bound.keys()
    assert private == set(decisions.PINS.values()) and len(bound) == 20
    missing = dict(scalar=sorted(DESCRIPTORS), loans=sorted(libc["loans"]),
                   additional_addresses=["pipe2", "pread", "pwrite", "truncate"],
                   thread_protocol=["pthread_create", "pthread_join"])
    assert {names[i] for i in bound.values()} == {n for g in missing.values() for n in g} | {
        "close", "lseek", "libc.errno_message", "errno_get", "errno_set", "errno_location"}
    prior = old.read(io.REVIEW.with_name("implementation-080-memory-native.json"))["combined_sqlite"]
    assert combined.keys() == prior.keys() and len(combined) == 13
    for name, row in combined.items():
        baseline = prior[name]
        assert row["version_hash"] == baseline["version"] and row["imports"] == baseline["imports"]
        assert len(row["selected"]) == baseline["selected"] and row["verification_status"] == "unchecked"
        assert len(row["implementations"]) == baseline["implementations"] + (3 if name == "libc" else 0)
        assert old.digest(row["build_inputs"]) == baseline["build_inputs"]
    current = combined["libc"]
    assert current["version_hash"] == libc["version"] and current["imports"] == libc["imports"]
    assert set(current["implementations"]) - set(current["selected"]) == set(libc["private"].values())
    assert all(libc[store]["selected"] == current["selected"]
               and libc[store]["inputs"] == old.digest(current["build_inputs"]) for store in ("file", "sqlite"))
    counts = dict(implementations=sum(len(r["implementations"]) for r in combined.values()),
                  selected=sum(len(r["selected"]) for r in combined.values()), packages=len(combined))
    assert counts == dict(implementations=274, selected=262, packages=13)
    return dict(comparison_packet=old.digest(source), syscall_groups=dict(groups), libc=libc,
                historical_private=decisions.PINS, libc_remaining=missing, builtin=source["builtin"],
                pending=dict(admission=False, other_scalar_preimages=old.digest(scalars),
                             comparison_catalog=old.digest(dict(source["catalog"], wrappers=subset)),
                             wrappers=proposals), composed=dict(**counts,
                             libc_files=current["semantic_files_sha256"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("projection", "replay", "libc", "combined", "output"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    result = packet(*(old.read(path) for path in (args.projection, args.replay, args.libc, args.combined)))
    args.output.write_text(json.dumps(result, sort_keys=True, indent=2)+"\n")
