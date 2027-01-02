"""Compare bounded two-core TSO handoff traces with a separate event-order oracle."""

import argparse
from collections import deque
from dataclasses import dataclass, replace
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import subprocess
import tarfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
BASE = "03bcf0f08fd191f2eb0a2ce35d9a08c858637fa3"
SEL4 = "62e345c240a15671484530b4e6e069ce266c28d7"
SOURCES = ("src/smp/ipi.c", "src/arch/x86/smp/ipi.c", "src/arch/x86/64/smp/ipi.c",
           "include/smp/lock.h", "include/arch/x86/arch/64/mode/kernel/tlb.h",
           "include/arch/x86/arch/kernel/xapic.h", "include/arch/x86/arch/kernel/x2apic.h")
PUBLISHED = ("research/runtime-and-systems/RT-38/SCOPED-SMP-DMA-REUSE-01/Reuse.lean",
             "research/runtime-and-systems/RT-38/SEL4-X64-PC99-PAGE-WALK-01/evidence.json",
             "draft/adr/052-ownership-and-memory-model.md")
PAYLOAD, FLAG, DONE, SENSE = range(4)
EVENTS = ("payload", "flag", "completion", "sense")
READ = ("observe-flag", "read-payload")
JOIN = ("arrive", "wait")
SEND = ("write-payload", "write-flag", "arrive")
CASES = {
    "correct": (SEND + ("wait", "reuse"), READ + ("complete",) + JOIN),
    "omit-sender-wait": (SEND + ("reuse",), READ + ("complete",) + JOIN),
    "ack-before-completion": (SEND + ("wait", "reuse"), READ + JOIN + ("complete",)),
    "lost-remote": (SEND + ("wait", "reuse"), ()),
    "lost-remote-and-omit-wait": (SEND + ("reuse",), ()),
    "publish-flag-first": (("write-flag", "write-payload", "arrive", "wait", "reuse"),
                           READ + ("complete",) + JOIN),
}


@dataclass(frozen=True)
class Machine:
    """Two local instruction indices, ordinary shared RAM and FIFO store buffers."""

    pc: tuple = (0, 0)
    ram: tuple = (0, 0, 0, 0)
    buffers: tuple = ((), ())
    arrival_count: int = 0
    observed: int = 0
    checkpoint: tuple | None = None


def update(items, index, value):
    """Replace one member of an immutable heterogeneous tuple."""
    return items[:index] + (value,) + items[index + 1:]


def load(machine, cpu, address):
    """Read the youngest buffered local store, otherwise shared memory."""
    return next((value for loc, value in reversed(machine.buffers[cpu]) if loc == address), machine.ram[address])


def issue(machine, cpu, address, value):
    """Append an ordinary store to the selected CPU FIFO."""
    return replace(machine, buffers=update(machine.buffers, cpu, machine.buffers[cpu] + ((address, value),)))


def steps(machine, program):
    """Explore one issue or drain step, emitting an observable event when applicable."""
    for cpu, thread in enumerate(program):
        buffer = machine.buffers[cpu]
        if buffer:
            (loc, value), *tail = buffer
            drained = replace(machine, buffers=update(machine.buffers, cpu, tuple(tail)),
                              ram=update(machine.ram, loc, value))
            yield EVENTS[loc], drained
        pc = machine.pc[cpu]
        if pc == len(thread):
            continue
        op = thread[pc]
        successor = replace(machine, pc=update(machine.pc, cpu, pc + 1))
        event = ""
        if op == "write-payload":
            successor = issue(successor, cpu, PAYLOAD, 1)
        elif op == "write-flag":
            successor = issue(successor, cpu, FLAG, 1)
        elif op == "observe-flag":
            if not load(machine, cpu, FLAG):
                continue
            event = "observe-flag"
        elif op == "read-payload":
            successor = replace(successor, observed=load(machine, cpu, PAYLOAD))
            event = "read-payload"
        elif op == "complete":
            successor = issue(successor, cpu, DONE, machine.observed)
        elif op == "arrive":
            if buffer:
                continue
            assert machine.arrival_count < 2
            successor = replace(successor, arrival_count=machine.arrival_count + 1)
            if machine.arrival_count == 1:
                successor = issue(successor, cpu, SENSE, 1)
            event = f"arrive-{cpu}"
        elif op == "wait":
            if not load(machine, cpu, SENSE):
                continue
        else:
            assert op == "reuse" and cpu == 0
            event = "reuse"
            successor = replace(successor, checkpoint=(machine.ram[DONE] == 1, machine.ram[SENSE] == 1))
        yield event, successor


def operational(program):
    """Enumerate reachable projected traces, including finite blocked endpoints."""
    queue = deque([(Machine(), ())])
    visited, results = set(), set()
    while queue:
        machine, trace = queue.popleft()
        if (machine, trace) in visited:
            continue
        visited.add((machine, trace))
        choices = list(steps(machine, program))
        if not choices:
            results.add((trace, machine.checkpoint))
        for event, successor in choices:
            queue.append((successor, trace + ((event,) if event else ())))
    return results, len(visited)


def linearizations(nodes, edges, prefix=()):
    """Enumerate all event orders satisfying the supplied partial order."""
    if not nodes:
        yield prefix
    for event in sorted(nodes):
        if not any(after == event and before in nodes for before, after in edges):
            yield from linearizations(nodes - {event}, edges, prefix + (event,))


def reference(case):
    """Specify constraints on committed events independently of the FIFO transitions."""
    lost = case.startswith("lost-")
    no_wait = "omit" in case
    late = case == "ack-before-completion"
    shared = {"payload", "flag", "arrive-0"}
    edges = [("payload", "arrive-0"), ("flag", "arrive-0")]
    edges.append(("flag", "payload") if case == "publish-flag-first" else ("payload", "flag"))
    if lost:
        if no_wait:
            shared.add("reuse")
            edges.append(("arrive-0", "reuse"))
        orders = list(linearizations(shared, edges))
    else:
        shared |= {"observe-flag", "read-payload", "completion", "arrive-1", "sense", "reuse"}
        edges += [("flag", "observe-flag"), ("observe-flag", "read-payload"), ("read-payload", "completion"),
                  ("read-payload", "arrive-1"), ("arrive-0", "sense"), ("arrive-1", "sense"), ("arrive-0", "reuse")]
        edges.append(("arrive-1", "completion") if late else ("completion", "arrive-1"))
        if late:
            edges.append(("sense", "completion"))
        sender_last = edges + [("arrive-1", "arrive-0")]
        receiver_last = edges + [("arrive-0", "arrive-1")]
        if not no_wait:
            receiver_last.append(("sense", "reuse"))
        orders = list(linearizations(shared, sender_last)) + list(linearizations(shared, receiver_last))

    def result(trace):
        """Derive what can be visible at the checkpoint from ordered publications."""
        if "reuse" not in trace:
            return None
        before_reuse = trace[:trace.index("reuse")]
        matching = ("completion" in before_reuse and trace.index("payload") < trace.index("read-payload"))
        return matching, "sense" in before_reuse

    return {(trace, result(trace)) for trace in orders}


def summarize(cases):
    """Compare both oracles and retain representative actual traces for each case."""
    results = {}
    for name, program in cases.items():
        observed, states = operational(program)
        expected = reference(name)
        assert observed == expected, (name, observed - expected, expected - observed)
        buckets = {}
        for trace, outcome in sorted(observed):
            key = ("blocked" if outcome is None else
                   f"match={str(outcome[0]).lower()},sense={str(outcome[1]).lower()}")
            group = buckets.setdefault(key, {"count": 0, "witness": list(trace)})
            group["count"] += 1
        results[name] = {"projected_traces": len(observed), "reachable_state_trace_pairs": states, "buckets": buckets}
    assert set(results["correct"]["buckets"]) == {"match=true,sense=false", "match=true,sense=true"}
    assert set(results["lost-remote"]["buckets"]) == {"blocked"}
    assert set(results["lost-remote-and-omit-wait"]["buckets"]) == {"match=false,sense=false"}
    for mutation in ("omit-sender-wait", "ack-before-completion", "publish-flag-first"):
        assert any(key.startswith("match=false") for key in results[mutation]["buckets"])
    return results


def source_order(archive, tree_path):
    """Check exact upstream blobs and record source markers without assuming lowering or hardware effects."""
    tree = json.loads(tree_path.read_text())
    assert tree["sha"] == SEL4 and not tree["truncated"]
    git_blobs = {row["path"]: row["sha"] for row in tree["tree"] if row["path"] in SOURCES}
    bindings, code = {}, {}
    with tarfile.open(archive, "r|gz") as bundle:
        for member in bundle:
            _, _, name = member.name.partition("/")
            if name not in SOURCES:
                continue
            body = bundle.extractfile(member).read()
            blob = sha1(f"blob {len(body)}\0".encode() + body).hexdigest()
            assert blob == git_blobs[name]
            bindings[name] = {"git_blob": blob, "sha256": sha256(body).hexdigest()}
            code[name] = body.decode()
    assert code.keys() == set(SOURCES)
    markers = {
        "blocking_dispatch": (SOURCES[0], "void doRemoteMaskOp", ("init_ipi_args(", "ipi_send_mask(", "ipi_wait();")),
        "publish_flag": (SOURCES[0], "void generic_ipi_send_mask",
                         ("__atomic_store_n(", "__ATOMIC_RELEASE", "if (nr_target_cores > 0)",
                          "IPI_MEM_BARRIER;", "ipi_send_target(")),
        "sense_barrier": (SOURCES[0], "void ipi_wait", ("ipi->globalsense", "__atomic_fetch_add(",
                                                       "__ATOMIC_ACQ_REL", "ipi->globalsense++", "__ATOMIC_RELEASE",
                                                       "while (localsense == ipi->globalsense)", "__ATOMIC_ACQUIRE")),
        "complete_before_join": (SOURCES[1], "void handleRemoteCall",
                                 ("clh_is_ipi_pending(", "Mode_handleRemoteCall(", ".ipi = 0", "ipi_wait();")),
        "dispatch_profiles": (SOURCES[1], "void ipi_send_mask",
                              ("#ifdef CONFIG_USE_LOGICAL_IDS", "x86_ipi_send_mask(",
                               "#else", "generic_ipi_send_mask(")),
        "pcid_dispatch": (SOURCES[2], "void Mode_handleRemoteCall",
                          ("case IpiRemoteCall_InvalidatePCID:", "invalidateLocalPCID(")),
        "flag_observe": (SOURCES[3], "static inline bool_t FORCE_INLINE clh_is_ipi_pending",
                         ("__atomic_load_n(", "__ATOMIC_ACQUIRE")),
        "local_then_remote": (SOURCES[4], "static inline void invalidatePCID",
                              ("invalidateLocalPCID(", "doRemoteInvalidatePCID(")),
    }

    def source_lines(path, start, sequence):
        """Locate ordered code markers and retain their original source lines."""
        text = code[path]
        position = text.index(start)
        lines = {}
        for marker in sequence:
            position = text.index(marker, position)
            lines[marker] = text.count("\n", 0, position) + 1
            position += len(marker)
        return lines

    records = {key: {"source": path, "markers": source_lines(path, start, sequence)}
               for key, (path, start, sequence) in markers.items()}
    apic = {}
    for path in SOURCES[-2:]:
        pattern = re.search(r"^#define IPI_ICR_BARRIER\s+(.*)$", code[path], re.MULTILINE)
        apic[path] = pattern[1]
    assert 'mfence' in apic[SOURCES[-1]] and 'mfence' not in apic[SOURCES[-2]]
    return {"revision": SEL4, "files": bindings, "ordered_source_markers": records, "apic_barriers": apic}


def main():
    """Replay the two finite oracles, independent Lean lemmas and pinned source boundary."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("tree_json", type=Path)
    parser.add_argument("lean", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    prior = {}
    for path in PUBLISHED:
        data = subprocess.check_output(["git", "show", f"{BASE}:{path}"], cwd=REPO)
        assert (REPO / path).read_bytes() == data, path
        prior[path] = sha256(data).hexdigest()
    lean_source = HERE / "Ordering.lean"
    audit = subprocess.check_output([args.lean, lean_source], text=True, cwd=REPO).splitlines()
    assert len(audit) == 3
    for line, name in zip(audit, ("publishedPayloadBeforeRead", "remoteCompletionBeforeReuse",
                                  "forwardedSenseExample"), strict=True):
        assert line.startswith(f"'{name}' "), line
        assert line.endswith(("depends on axioms: [propext, Quot.sound]", "does not depend on any axioms")), line
    proof = {"input_sha256": sha256(lean_source.read_bytes()).hexdigest(), "axiom_reports": audit,
             "tool_version": subprocess.check_output([args.lean, "--version"], text=True).strip(),
             "tool_sha256": sha256(args.lean.read_bytes()).hexdigest()}
    result = {"llmlang_base": BASE, "prior_inputs": prior, "python": platform.python_version(),
              "upstream_source": source_order(args.archive, args.tree_json), "conditional_lean": proof,
              "programs": CASES, "cases": summarize(CASES)}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
