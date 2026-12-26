"""Check proposed descriptor tails through ordinary refusal. Never register new assumptions."""
import argparse
from hashlib import sha1
import json
from pathlib import Path
import re

from active_size_closure import frames
import linux_scalar_contracts as contracts
from review_linux_providers import candidate, io, old, sources
from review_linux_residuals import DESCRIPTORS, returning

PRIOR = old.read(io.REVIEW.with_name("implementation-080-linux-residuals.json"))
KERNEL = "adc218676eef25575469234709c2d87185ca223a"


def check_call(evidence, row, ordinary, builtin):
    assert evidence["status"] == "ABI_PROJECTION_CHECKED"
    assert evidence["target"] == io.TARGET and evidence["builtin_version_hash"] == builtin["version_hash"]
    assert evidence["builtin_impl_hash"] == builtin["implementations"]["builtin.syscall"]
    assert evidence["caller_impl_hash"] == row["comparison"]["impl_hash"]
    assert evidence["comparison_body_hash"] == row["comparison"]["body_hash"]
    assert "matching_reviewed_catalog" not in evidence
    active = evidence["ordinary_candidate"]
    assert "reviewed_correspondence" not in active
    assert active["body"] == ordinary["ast"] and active["body_hash"] == ordinary["body_hash"]
    assert active["implementation_hash"] == ordinary["impl_hash"]
    edge = active["call_compatibility"]
    assert edge["obligation_hash"] == ordinary["obligation_hash"]
    assert edge["caller_impl_hash"] == ordinary["impl_hash"]
    assert edge["callee_impl_hash"] == evidence["builtin_impl_hash"]
    assert edge["caller_required_contract_hash"] == row["projection"]["call"]["required_contract_hash"]
    assert old.digest(["llmlang-dependent-syscall-abi/v1", {k:v for k,v in evidence.items()
                                                           if k != "projection_hash"}]) == evidence["projection_hash"]


def refused(client, ws, row, source, builtin):
    name = row["name"]
    fn, api, binding = io.linux_function("syscalls", name, row["prototype"], source)
    def reject(label, change):
        failure = io.apply(client, ws, name + label, [io.PLAIN, change, api, binding], succeeds=False)
        assert failure["code"] in ("ValidationFailed", "InvalidArguments"), failure
        return failure
    failure = reject("exact", fn)
    assert failure["code"] == "ValidationFailed" and "reviewed builtin publication" in failure["message"], failure
    evidence = failure["verification"]["dependent_syscall_abi"]
    ordinary = returning(old.read(old.PACKAGES / "syscalls/manifest.json"), builtin, row)
    assert {k:v for k,v in ordinary.items() if k != "ast"} == PRIOR["pending"]["wrappers"][name]["proposed"]
    check_call(evidence, row, ordinary, builtin)
    for key in ("caller_impl_hash", "builtin_version_hash", "builtin_impl_hash", "comparison_body_hash"):
        changed = dict(evidence, **{key: "0"*64})
        # Rehash to ensure the independent binding comparison catches the substitution.
        changed.pop("projection_hash")
        changed["projection_hash"] = old.digest(["llmlang-dependent-syscall-abi/v1", changed])
        try:
            check_call(changed, row, ordinary, builtin)
        except AssertionError:
            continue
        raise AssertionError(key)
    for label, bad in (
        ("target", dict(fn, arch="i686")),
        ("width", dict(fn, signature=row["prototype"].replace("U32", "I32", 1))),
        ("order", dict(fn, canonical_body=source.replace("oldfd, newfd", "newfd, oldfd") if name == "dup3"
                       else re.sub(r", \w+\)", ", unknown)", source))),
    ):
        assert bad != fn
        assert "dependent_syscall_abi" not in reject(label, bad).get("verification", {})
    return evidence["projection_hash"], evidence["ordinary_candidate"]


def exercise(server, work, catalog):
    assert old.digest(catalog) == PRIOR["comparison_packet"]
    builtin = catalog["builtin"]
    functions = sources()
    hashes, candidates = {}, {}
    with frames.graph_session(server, work, "file") as client:
        pub = io.author_builtin(client, old.read(io.REVIEW)["descriptor_catalog"])
        assert pub["version_hash"] == builtin["version_hash"]
        ws = io.apply(client, io.create(client, "syscalls"), "links", [
            io.PLAIN, dict(op="put_import", library="builtin", type="native_package", version=pub["version_hash"]),
            dict(op="put_interface", id="raw", name="builtin.syscall", signature=io.SIGNATURE,
                 public_contract=io.local("plain"))])
        for pin, row in catalog["rows"].items():
            if row["name"] in DESCRIPTORS:
                name = row["name"]
                hashes[name], candidates[name] = refused(client, ws, row, functions[pin]["canonicalBody"], builtin)
        assert hashes.keys() == DESCRIPTORS
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    return hashes, candidates


def sources_at(root, man, rows):
    """Compare x86-64 dispatch and native SYSCALL_DEFINE parameter types, including alternate configs."""
    files = """
    arch/x86/entry/common.c arch/x86/entry/entry_64.S arch/x86/entry/syscalls/syscall_64.tbl
    arch/x86/include/asm/syscall_wrapper.h arch/x86/kernel/ioport.c arch/x86/kernel/signal.c
    block/ioprio.c fs/attr.c fs/eventfd.c fs/eventpoll.c fs/ext4/fsync.c fs/file.c fs/locks.c
    fs/namespace.c fs/notify/fanotify/fanotify_user.c fs/notify/inotify/inotify_user.c
    fs/open.c fs/splice.c fs/sync.c fs/timerfd.c fs/userfaultfd.c include/linux/err.h
    include/linux/syscalls.h include/linux/types.h include/uapi/asm-generic/posix_types.h
    include/uapi/asm-generic/fcntl.h ipc/msg.c ipc/sem.c ipc/shm.c kernel/exec_domain.c
    kernel/fork.c kernel/nsproxy.c kernel/pid.c kernel/sched/syscalls.c kernel/signal.c
    kernel/sys.c kernel/time/itimer.c kernel/time/posix-timers.c mm/fadvise.c mm/mprotect.c
    mm/oom_kill.c mm/readahead.c mm/secretmem.c net/socket.c security/landlock/syscalls.c
    """.split()
    blobs, definitions = {}, {}
    types = {"unsigned int":"U32", "unsigned long":"U64", "int":"I32", "off_t":"I64",
             "loff_t":"I64", "umode_t":"U16", "pid_t":"I32", "uid_t":"U32", "gid_t":"U32",
             "key_t":"I32", "timer_t":"I32", "size_t":"USize", "__u32":"U32", "__s32":"I32"}
    for path in files + ["man2/"+name+".2" for name in ("dup", "chmod", "fsync", "truncate")]:
        raw = ((man if path.startswith("man2/") else root) / path).read_bytes()
        blobs[path] = sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest()
        if not path.endswith(".c"):
            continue
        source = raw.decode()
        for match in re.finditer(r"(?m)^SYSCALL_DEFINE(\d)\((\w+)\b([^)]*)\)", source):
            name = match[2]
            if name not in rows:
                continue
            params = [v.strip().removeprefix("const ") for v in match[3].split(",")[1:]]
            assert len(params) == 2*int(match[1])
            expected = [types[t] for t in params[::2]]
            prototype = rows[name]["prototype"]
            assert expected == [p.split(": ")[1] for p in prototype.split(")")[0][1:].split(", ") if p], name
            definitions.setdefault(name, []).append(f"{path}#{source.count(chr(10),0,match.start())+1}")
    table = (root/"arch/x86/entry/syscalls/syscall_64.tbl").read_text()
    for name, row in rows.items():
        line, = (s for s in table.splitlines() if s.split()[:3] in
                 [[str(row["number"]), abi, name] for abi in ("common", "64")])
        assert line.split()[3] == "sys_"+name, line
    assert definitions.keys() == rows.keys() and len(rows) == 84
    return dict(kernel=KERNEL, man_pages="091fbf1fef4808f0ccfe0ff8c333aedf833b8782",
                blobs=blobs, definitions=definitions)


def audit(args):
    source = candidate(old.read(args.projection))
    assert source["catalog"]["kernel_commit"] == KERNEL and source["admission"] is False
    rows = {r["name"]: r for r in source["rows"].values()}
    selected = DESCRIPTORS | set(PRIOR["syscall_groups"]["other_scalar"])
    index = sources_at(args.kernel, args.man, {k:rows[k] for k in selected})
    groups, pairs, subset = {}, {}, {}
    wrappers = source["catalog"]["wrappers"]
    for name in sorted(selected):
        row = rows[name]
        key = row["comparison"]["impl_hash"]
        entry = wrappers[key]
        assert entry["number"] == row["number"] and entry["syscall"] == name
        if name not in DESCRIPTORS:
            outcome = entry["outcome"]
            groups.setdefault(outcome.get("meaning", outcome["kind"]), []).append(name)
            continue
        subset[key] = entry
        ordinary = returning(old.read(old.PACKAGES / "syscalls/manifest.json"), source["builtin"], row)
        pairs[name] = (ordinary["ast"], entry)
    catalog = dict(source["catalog"], wrappers=subset)
    digest = old.digest(catalog)
    assert digest == PRIOR["pending"]["comparison_catalog"]
    assert DESCRIPTORS == contracts.TAILS.keys()
    proof = contracts.run(pairs)
    hashes, candidates = exercise(args.server.resolve(), args.work.resolve(), source)
    rules = old.boundary_rows(old.read(old.PACKAGES / "syscalls/manifest.json"), catalog)
    assert len(rules) == 5 and all(source["boundaries"][k] == v for k,v in rules.items())
    proposal = dict(admission=False, catalog=catalog, rules=rules, ordinary=candidates, builtin=source["builtin"])
    (args.work / "descriptor-proposal.json").write_text(json.dumps(proposal, sort_keys=True, indent=2) + "\n")
    return dict(admission=False, comparison_catalog=digest, builtin=source["builtin"],
                proposal=old.digest(proposal), rule_pairs=sorted(rules),
                projections=hashes, conditional=proof, sources=index, remaining_by_return=groups)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "projection", "kernel", "man", "work", "receipt"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    result = audit(args)
    assert result == old.read(args.receipt), "source, proposal or check changed"
