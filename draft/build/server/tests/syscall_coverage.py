"""Check the Linux v6.12 x86-64 syscall contract inventory and exact SPG pins."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re

DRAFT = Path(__file__).resolve().parents[3]
PACKAGE = DRAFT / "packages/syscalls"
CONTRACT_RULES = PACKAGE / "contract_rules.json"
KERNEL = "adc218676eef25575469234709c2d87185ca223a"
KERNEL_TABLE_SHA256 = "980ce3115028c71c5618e7864d262017bde8103bcfe7b413147a14fd312c92ac"
CONTINUATIONS = {
    15: ("rt_sigreturn", "restore_signal_context"),
    58: ("vfork", "shared_stack_child"),
    335: ("uretprobe", "return_probe_trampoline"),
}
PINNED_SOURCE = re.compile(r"https://.+(?:/[0-9a-f]{40}/|[?&]id=[0-9a-f]{40}).*#(?:L|n)\d")


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key!r}")
        result[key] = value
    return result


def load(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_object)


def load_registry():
    """Read the logical syscall model from the package's SPG ProtoJSON."""
    def logical(value):
        if isinstance(value, list):
            return [logical(item) for item in value]
        if not isinstance(value, dict):
            return value
        result = {}
        for key, item in value.items():
            name = re.sub(r"(?<!^)(?=[A-Z])", "_", key).lower()
            if name in ("min_success", "max_success"):
                result[name] = int(item)
            elif name in ("commands", "legacy_builtin_implementations"):
                result[name] = item
            else:
                result[name] = logical(item)
        return result

    shared = {}
    wrappers = {}
    for row in load(CONTRACT_RULES):
        if row["kind"] != "syscall_boundary":
            continue
        fact = logical(row["predicate"]["syscallBoundary"])
        implementation = fact.pop("implementation_hash")
        (state, entry), = fact.pop("entry").items()
        entry["state"] = state
        if state == "recorded":
            entry.setdefault("number", 0)
            outcome = entry["outcome"]
            if "continuation" in outcome:
                outcome["mode"] = outcome.pop("continuation")
        if shared and shared != fact:
            raise ValueError("inconsistent syscall contract context")
        if implementation in wrappers:
            raise ValueError(f"duplicate syscall contract for {implementation}")
        shared = fact
        wrappers[implementation] = entry
    return {"schema": "llmlang-linux-syscall-contracts/v3", **shared, "wrappers": wrappers}


def index(rows, field):
    return unique_object((row[field], row) for row in rows)


def check_sources(sources, label):
    versioned_libaio = "https://sources.debian.org/src/libaio/0.3.113-8/"
    if not sources or any(
        not (PINNED_SOURCE.match(source)
             or source.startswith(versioned_libaio) and re.search(r"#L\d+$", source)
             or re.fullmatch(r"https://github\.com/torvalds/linux/commit/[0-9a-f]{40}#:~:text=.+", source))
        for source in sources
    ):
        raise ValueError(f"{label}: source must have an immutable commit and line anchor")


def check_declaration(declaration, name):
    errors = declaration["errors"]
    if errors["kind"] not in {"none", "documented", "open", "exceptional"}:
        raise ValueError(f"{name}: unknown error policy")
    for clause in (
        declaration["conditions"],
        declaration["success"],
        errors["clause"],
        declaration["observable_effects"],
        *declaration.get("qualifications", []),
    ):
        if not clause["text"].strip() or re.search(r"\b(?:TODO|TBD|UNMODELED)\b", clause["text"]):
            raise ValueError(f"{name}: incomplete declaration")
        check_sources(clause["sources"], name)


def check_outcome(entry, name, number):
    outcome = entry["outcome"]
    kind = outcome["kind"]
    if number in CONTINUATIONS:
        if (kind, outcome.get("availability"), outcome.get("mode", {}).get("kind")) != (
            "dedicated_continuation", "unavailable_in_generic_adapter", CONTINUATIONS[number][1],
        ):
            raise ValueError(f"{name}: wrong continuation mode")
        check_sources(outcome["evidence"], name)
    elif kind == "dedicated_continuation":
        raise ValueError(f"{name}: unexpected dedicated continuation")
    command_selectors = {
        "arch_prctl": "option", "bpf": "cmd", "fcntl": "cmd", "futex": "op",
        "ioctl": "cmd", "io_uring_register": "opcode", "keyctl": "option",
        "membarrier": "cmd", "prctl": "option", "ptrace": "request", "seccomp": "op",
    }
    if name in command_selectors and (
        kind != "profiled_commands" or outcome.get("selector") != command_selectors[name]
    ):
        raise ValueError(f"{name}: matching command profile required")
    if kind == "error_only":
        errors = outcome["errno"]
        if not errors or len(errors) != len(set(errors)) or not all(1 <= n <= 4095 for n in errors):
            raise ValueError(f"{name}: invalid finite error domain")
    if kind == "profiled_commands":
        if outcome["outside_profile"] != "unsupported_for_verification" or not outcome["groups"]:
            raise ValueError(f"{name}: command profile or exclusion missing")
        names = set()
        values = set()
        for group in outcome["groups"]:
            commands = group["commands"]
            if not commands or names.intersection(commands) or (
                values.intersection(commands.values()) or len(set(commands.values())) != len(commands)
            ):
                raise ValueError(f"{name}: empty group or duplicate command selector")
            names.update(commands)
            values.update(commands.values())
            check_declaration(group["declaration"], name)


def kernel_inventory(path):
    content = path.read_bytes()
    if hashlib.sha256(content).hexdigest() != KERNEL_TABLE_SHA256:
        raise ValueError("syscall table differs from the pinned Linux v6.12 source")
    result = {}
    for line, text in enumerate(content.decode().splitlines(), start=1):
        fields = text.split()
        if len(fields) >= 4 and fields[0].isdecimal() and fields[1] in {"64", "common"}:
            result[int(fields[0])] = (fields[2], line)
    return result


def check_coverage(registry, kernel_table=None):
    if registry["kernel_commit"] != KERNEL:
        raise ValueError("registry targets a different kernel catalog")

    check_sources(registry["abi_call_sources"], "native syscall ABI")
    check_sources(registry["abi_error_sources"], "raw errno ABI")
    functions = index(load(PACKAGE / "functions.json"), "implHash")
    bindings = index(load(PACKAGE / "bindings.json"), "implHash")
    interfaces = index(load(PACKAGE / "interfaces.json"), "interfaceHash")
    primitives = index(load(DRAFT / "packages/builtin/functions.json"), "implHash")
    if len(functions) != 358 or len(bindings) != 355 or bindings.keys() - functions.keys():
        raise ValueError("Linux v6.12 x86-64 catalog must contain 358 wrappers and 355 bindings")

    outgoing = defaultdict(list)
    for call in load(PACKAGE / "verification_obligations.json"):
        if call["kind"] == "call_compatibility":
            outgoing[call["callerImplHash"]].append(call)

    numbers = {}
    names = {}
    missing = []
    counts = Counter()
    entries = registry["wrappers"]
    for impl, function in functions.items():
        if (function["arch"], function["os"]) != ("x86_64", "linux"):
            raise ValueError(f"{impl}: wrong target")
        body = function["canonicalBody"]
        match = re.match(r"\{\s*builtin::syscall\((\d+)(?:,|\))", body)
        if not match:
            raise ValueError(f"{impl}: no literal syscall number")
        number = int(match[1])
        binding = bindings.get(impl)
        if (number in CONTINUATIONS) != (binding is None):
            raise ValueError(f"{impl}: wrong continuation binding")
        if binding is None:
            name = CONTINUATIONS[number][0]
        else:
            if (binding["arch"], binding["os"]) != ("x86_64", "linux"):
                raise ValueError(f"{impl}: wrong binding target")
            interface = interfaces[binding["interfaceHash"]]["name"]
            if not interface.startswith("syscalls."):
                raise ValueError(f"{impl}: wrong interface owner")
            name = interface.removeprefix("syscalls.")
        if number in numbers or name in names:
            raise ValueError(f"{name}: duplicate catalog name or number {number}")
        numbers[number] = impl
        names[name] = impl

        entry = entries.get(impl)
        if entry is None or entry["state"] == "revoked":
            missing.append(name)
            continue
        if entry["state"] != "recorded":
            raise ValueError(f"{name}: invalid registry state")
        if (entry["syscall"], entry["number"], entry["provided_contract_hash"]) != (
            name, number, function["providedContractHash"],
        ):
            raise ValueError(f"{name}: stale or mismatched wrapper identity")
        raw_impl = entry["primitive_implementation_hash"]
        raw = primitives.get(raw_impl)
        raw_calls = [call for call in outgoing[impl] if call["calleeImplHash"] == raw_impl]
        if (
            raw is None
            or not re.search(r"\bbuiltin__syscall\(", raw["canonicalBody"])
            or len(raw_calls) != 1
            or raw_calls[0]["callerRequiredContractHash"] != raw["providedContractHash"]
        ):
            raise ValueError(f"{name}: stale or mismatched primitive pin")
        expected_provenance = f"/{KERNEL}/arch/x86/entry/syscalls/syscall_64.tbl#L"
        if kernel_table is not None:
            expected_name, line = kernel_table[number]
            if expected_name != name:
                raise ValueError(f"{name}: kernel labels syscall {number} as {expected_name}")
            expected_provenance += str(line)
            if not any(source.endswith(expected_provenance) for source in entry["sources"]):
                raise ValueError(f"{name}: stale kernel syscall table reference")
        if not any(expected_provenance in source for source in entry["sources"]):
            raise ValueError(f"{name}: missing pinned native syscall table reference")
        if not any(expected_provenance not in source for source in entry["sources"]):
            raise ValueError(f"{name}: missing operation-specific declaration")
        check_sources(entry["sources"], name)
        check_declaration(entry["declaration"], name)
        check_outcome(entry, name, number)
        counts[entry["outcome"]["kind"]] += 1

    for impl in entries.keys() - functions.keys():
        if entries[impl]["state"] != "revoked":
            raise ValueError(f"{impl}: recorded pin is absent from the catalog")
    return counts, sorted(missing)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel-table", type=Path, help="also check every table row against v6.12 syscall_64.tbl")
    args = parser.parse_args()
    try:
        kernel_table = kernel_inventory(args.kernel_table) if args.kernel_table else None
        counts, missing = check_coverage(load_registry(), kernel_table)
    except (KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")
    print(f"{sum(counts.values())}/358 recorded ({', '.join(f'{key}: {counts[key]}' for key in sorted(counts))})")
    if missing:
        print(f"Missing or revoked ({len(missing)}): {', '.join(missing)}")
    return int(bool(missing))


if __name__ == "__main__":
    raise SystemExit(main())
