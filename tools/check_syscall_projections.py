"""Cross-check U124 test output with the published, independent JSON dumps.

The reviewed digest covers the original projections, outcomes and converted
provider selection. Recompute the identities, candidate catalog, target-specific
call obligations and offline selection. This check grants no release or syscall
authorization.
"""
import argparse
from collections import Counter
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from draft.build.server.tests.syscall_coverage import load_registry

PACKAGES = ROOT / "draft" / "packages"
SCHEMA = "llmlang-syscall-consumer-projection/v1"
REVIEWED = "428b73d0c2b46799997cb7db8a3c866121fea9415be396cab50bbe92391ac2c0"
REVIEWED_IDENTITIES = "fa3138c5eb777f8606cc59af32f21b6660677c2fac0a377d5eeac8dfbc05376e"
REVIEWED_CLOSURE = "f9c52490f326c0907f88d359b000abee719abc903ea7aa1140338f936b0bcacf"
LSEEK_IMPLEMENTATION = "56adfcfbc610b734123b587eb3fb78282a89952f48e0f524e094be86da5e8263"
LSEEK_RULE = "b22cda916723b411f8b67158826d5bd7b80df85ef8bd942450c1e14acb122fc4"


def digest(value, *, domain=None):
    encoded = json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    prefix = b"" if domain is None else domain.encode() + b"\0"
    return hashlib.sha256(prefix + encoded.encode()).hexdigest()


def unique(entries):
    rows = {}
    for key, value in entries:
        if key in rows:
            raise ValueError(f"duplicate key {key}")
        rows[key] = value
    return rows


def read(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)


def canonical_identity(function, projection):
    """Reconstruct both domain-separated preimages from their original inputs."""
    if "kind" in projection:
        raise ValueError("the projection cannot override the adapter kind")
    envelope = {"encoding_version": 1, "body": {"kind": "syscall_adapter", **projection}}
    return semantic_identity(function, envelope)


def semantic_identity(function, envelope):
    body_hash = digest(envelope, domain="llmlang-semantic-ast/v1")
    implementation = {
        "function_signature_hash": function["functionSignatureHash"],
        "body_hash": body_hash,
        "provided_contract_hash": function["providedContractHash"],
    }
    if function["arch"] or function["os"]:
        implementation.update(arch=function["arch"], os=function["os"])
    return {
        "body_hash": body_hash,
        "impl_hash": digest(implementation, domain="llmlang-implementation/v2"),
    }


def candidate_catalog(registry, identities, selected):
    """Re-key the historical ADR-059 facts without modifying the source registry."""
    candidate = deepcopy(registry)
    candidate["legacy_builtin_implementations"] = {}
    wrappers = candidate.pop("wrappers")
    for entry in wrappers.values():
        entry["primitive_implementation_hash"] = selected["builtin.syscall"]
        mode = entry["outcome"].get("mode")
        if isinstance(mode, dict) and "trap_implementation_hash" in mode:
            mode["trap_implementation_hash"] = selected["builtin.trap"]
    candidate["wrappers"] = unique(
        (identities[key]["impl_hash"], entry) for key, entry in wrappers.items()
    )
    return candidate


def check_candidates(rows, functions, registry, selected, identities, candidate):
    if not isinstance(identities, dict) or identities.keys() != rows.keys():
        raise ValueError("canonical identities must cover exactly the projected implementations")
    for key, row in rows.items():
        if identities[key] != canonical_identity(functions[key], row["projection"]):
            raise ValueError(f"{row['name']}: canonical BodyHash or ImplHash mismatch")
    catalog = candidate_catalog(registry, identities, selected)
    if candidate != digest(catalog):
        raise ValueError("candidate syscall catalog digest mismatch")
    return catalog


def interface_hash(name, contract, signature):
    return digest({"name": name, "public_contract_hash": contract, "function_signature_hash": signature},
                  domain="llmlang-server-interface-v2")


def references(projection):
    yield projection["call"]
    if "on_return" in projection["transfer"]:
        yield projection["transfer"]["on_return"]


def spg_hash(key, content):
    return digest({"key": key, "content": content}, domain="llmlang-spg-content/v1")


def function_contract(manifest, rules):
    return spg_hash("llmlang-server-contract-v3", {
        "kind": "function", "state_signature": None, "rules": rules,
        "language_version": manifest["language_version"],
        "language_component_registry_digest": "sha256:" + manifest["language_component_registry_digest"],
    })


def boundary_hashes(manifest, catalog):
    """Each ADR-059 declaration belongs to one function contract with one rule."""
    header = {k: v for k, v in catalog.items() if k not in ("schema", "wrappers")}
    pairs = {}
    for impl, entry in catalog["wrappers"].items():
        fact = dict(header, implementation_hash=impl, entry=entry)
        rule = spg_hash("llmlang-server-rule-v1", {
            "kind": "syscall_boundary", "predicate": {"syscall_boundary": fact},
        })
        pairs[impl] = {"rule_hash": rule, "contract_hash": function_contract(manifest, [rule])}
    return pairs


def boundary_rows(manifest, catalog):
    """Rebuild canonical rows for the approved catalog packet."""
    header = {key: value for key, value in catalog.items() if key not in ("schema", "wrappers")}
    return {
        f"{pair['contract_hash']}:{pair['rule_hash']}": {
            **pair, "kind": "syscall_boundary",
            "predicate": {"syscall_boundary": dict(header, implementation_hash=impl, entry=catalog["wrappers"][impl])},
        }
        for impl, pair in boundary_hashes(manifest, catalog).items()
    }


def selected_manifest(report, table, registry, candidate):
    """Rebuild the ADR-075 projection from exact historical membership and checked adapter pins."""
    manifest = table("manifest")
    source = boundary_hashes(manifest, registry)
    stored = unique((r["predicate"]["syscallBoundary"]["implementationHash"],
                     {"rule_hash": r["ruleHash"], "contract_hash": r["contractHash"]})
                    for r in table("contract_rules"))
    if stored != source:
        raise ValueError("historical syscall rule or contract identity mismatch")
    current = boundary_hashes(manifest, candidate)
    identities = report["canonical_identities"]
    # The provided contract is common to the wrappers and their retained
    # builtin requirements. Only the boundary contracts are explicit roots.
    ordinary = function_contract(manifest, [])
    replacements = unique((pair["contract_hash"], current[identities[old]["impl_hash"]]["contract_hash"])
                          for old, pair in source.items())
    contracts = unique((c["contractHash"], c) for c in table("contracts"))
    if contracts.keys() != set(replacements) | {ordinary} or any(
        c["contractKind"] != "function" for c in contracts.values()
    ):
        raise ValueError("unexpected historical syscall contract membership")
    requests = unique((replacements.get(key, key), sorted(set(c.get("userRequestTexts", []))))
                      for key, c in contracts.items())
    interfaces = unique((r["interfaceHash"], r) for r in table("interfaces"))
    selected = set()
    bindings = []
    for binding in table("bindings"):
        previous = binding["implHash"]
        row = report["rows"][previous]
        interface = interfaces.pop(binding["interfaceHash"])
        if (row["mode"] != "ordinary" or interface["publicContractHash"] != ordinary
                or (binding["arch"], binding["os"]) != ("x86_64", "linux")):
            raise ValueError(f"{row['name']}: unexpected binding in syscall selection")
        key = interface_hash(interface["name"], ordinary, row["signature"])
        selected.add(key)
        bindings.append({"interface_hash": key, "arch": binding["arch"], "os": binding["os"],
                         "impl_hash": identities[previous]["impl_hash"]})
    if interfaces or len(bindings) != len(selected):
        raise ValueError("missing or duplicate syscall interface selection")
    for row in report["rows"].values():
        if row["contract"] != ordinary:
            raise ValueError("unexpected provided syscall contract")
        selected.update(ref["required_interface_hash"] for ref in references(row["projection"]))
    return {
        "profile": manifest["language_version"],
        "implementations": sorted(current), "interfaces": sorted(selected),
        "bindings": sorted(bindings, key=lambda b: (b["interface_hash"], b["arch"], b["os"])),
        "imports": [{"library": "builtin", "type": "native_package"}],
        "structure_bindings": [], "exports": [], "constants": [], "structures": [], "static_variables": [],
        "contract_requests": [{"contract_hash": k, "user_request_texts": v} for k, v in sorted(requests.items())],
        "roots": [{"kind": "contract_request", "contract_hash": k} for k in sorted(replacements.values())],
    }


def check_version(version, projection):
    expected = digest(projection, domain="llmlang-selected-publication/v1")
    if version != expected:
        raise ValueError(f"candidate syscall VersionHash mismatch, expected {expected}")


def call_obligation(manifest, caller, caller_contract, callee, callee_contract, binding, interface,
                    *, provider_inputs_hash=None):
    """Reconstruct the two ADR-029 hashes, including the selected binding's own scope."""
    context = {
        "language_version": manifest["language_version"],
        "language_component_registry_digest": manifest["language_component_registry_digest"],
        "caller_provided_contract_hash": caller_contract,
        "callee_provided_contract_hash": callee_contract,
        "binding": {
            "target_arch": "x86_64", "target_os": "linux",
            "binding_arch": binding["arch"], "binding_os": binding["os"],
            "interface": interface,
        },
    }
    if provider_inputs_hash is not None:
        context["binding"]["provider_inputs_hash"] = provider_inputs_hash
    row = {
        "kind": "call_compatibility", "caller_impl_hash": caller, "callee_impl_hash": callee,
        "caller_required_contract_hash": interface["required_contract_hash"],
        "verification_context_hash": digest(["llmlang-verification-context/v1", context]),
    }
    row["obligation_hash"] = digest(["llmlang-verification-obligation/v1", row])
    return row


def expected_closure(report, historical_calls):
    """Replay the published edges and rebind each to its exact v2 prototype."""
    manifest = read(PACKAGES / "syscalls" / "manifest.json")
    builtin = PACKAGES / "builtin"
    interfaces = unique((r["interfaceHash"], r) for r in read(builtin / "interfaces.json"))
    bindings = unique((interfaces[r["interfaceHash"]]["name"], r) for r in read(builtin / "bindings.json"))
    functions = unique((r["implHash"], r) for r in read(builtin / "functions.json"))
    signatures = unique((r["functionSignatureHash"], r["functionSignatureContent"])
                        for r in read(builtin / "function_signatures.json"))
    builtin_manifest = read(builtin / "manifest.json")
    existing = unique(((r["callerImplHash"], r["calleeImplHash"]), r)
                      for r in historical_calls if r["kind"] == "call_compatibility")
    obligations = []
    callers = {pin: [] for pin in report["selected_implementations"].values()}
    for previous, row in report["rows"].items():
        caller = report["canonical_identities"][previous]["impl_hash"]
        for ref in references(row["projection"]):
            name = ref["qualified_interface"]
            binding = bindings[name]
            old_pin = binding["implHash"]
            function = functions[old_pin]
            provided = function["providedContractHash"]
            required = interfaces[binding["interfaceHash"]]["publicContractHash"]
            interface = {
                "name": name, "version_hash": binding["versionHash"],
                "interface_hash": binding["interfaceHash"], "required_contract_hash": required,
            }
            old = call_obligation(manifest, previous, row["contract"], old_pin, provided, binding, interface)
            stored = existing.pop((previous, old_pin), None)
            if stored != {
                "kind": old["kind"], "callerImplHash": previous, "calleeImplHash": old_pin,
                "callerRequiredContractHash": required, "verificationContextHash": old["verification_context_hash"],
                "obligationHash": old["obligation_hash"],
            }:
                raise ValueError(f"{row['name']}: missing or stale historical call to {name}")

            # Preserve the required contract. Independently restamp the
            # active Linux syscall prototype from the archived declaration.
            signature = function["functionSignatureHash"]
            if name == "builtin.syscall":
                prefix, separator, result = signatures[signature].rpartition(" -> ")
                if result != "AbiResult" or (function["arch"], function["os"]) != ("x86_64", "linux"):
                    raise ValueError("wrong historical Linux syscall declaration")
                if prefix.count(": Usize") != 7:
                    raise ValueError("wrong historical raw syscall operand types")
                prefix = prefix.replace(": Usize", ": USize")
                signature = hashlib.sha256("\0".join((
                    "llmlang-function-signature/v2",
                    builtin_manifest["language_version"],
                    f"sha256:{builtin_manifest['language_component_registry_digest']}",
                    f"{prefix}{separator}I64",
                )).encode()).hexdigest()
            prototype = interface_hash(name, required, signature)
            if (ref["package_slot"] != "builtin" or ref["required_interface_hash"] != prototype
                    or ref["required_contract_hash"] != required or ref["function_signature_hash"] != signature):
                raise ValueError(f"{row['name']}: wrong retained prototype for {name}")
            interface.update(version_hash=report["provider_version"], interface_hash=prototype)
            callee = report["selected_implementations"][name]
            current = call_obligation(manifest, caller, row["contract"], callee, provided, binding, interface)
            obligations.append((current["obligation_hash"], current))
            callers[callee].append(caller)
    if existing:
        raise ValueError("unmatched historical syscall call obligations")
    return {"obligations": unique(obligations), "primitive_callers": {k: sorted(v) for k, v in callers.items()}}


def check_closure(report, historical_calls):
    expected = expected_closure(report, historical_calls)
    actual = report.get("provider_closure")
    if not isinstance(actual, dict) or actual.keys() != expected.keys():
        raise ValueError("missing or unexpected fields in syscall provider closure")
    for table, rows in expected.items():
        if not isinstance(actual[table], dict) or actual[table].keys() != rows.keys():
            raise ValueError(f"syscall provider closure has missing or extra {table} keys")
        for key, row in rows.items():
            if actual[table][key] != row:
                raise ValueError(f"syscall provider closure mismatch in {table} at {key}")
    return len(expected["obligations"])


def check_row(schema, function, entry, binding, row):
    body = row["projection"]
    name = entry["syscall"]
    # The Protobuf text dump omits the zero-valued syscall number for read.
    number = entry.get("number", 0)
    outcome = entry["outcome"]
    control = outcome["mode"] if outcome["kind"] == "dedicated_continuation" else None
    expected = {
        "name": name, "number": number, "mode": name if control else "ordinary",
        "signature": function["functionSignatureHash"], "contract": entry["provided_contract_hash"],
        "outcome_class": outcome["kind"], "outcome_digest": digest(outcome),
    }
    if any(row[key] != value for key, value in expected.items()):
        raise ValueError(f"{name}: declaration or outcome mismatch")
    if (function["arch"], function["os"], function["providedContractHash"]) != (
        "x86_64", "linux", expected["contract"]
    ):
        raise ValueError(f"{name}: target or provided contract mismatch")
    if binding != (None if control else f"syscalls.{name}"):
        raise ValueError(f"{name}: wrong ordinary or dedicated binding")
    if body["number_operand"] != number or body["call"]["qualified_interface"] != "builtin.syscall":
        raise ValueError(f"{name}: wrong builtin or number operand")
    transfer = body["transfer"]
    if transfer["kind"] != (control["kind"] if control else "return"):
        raise ValueError(f"{name}: wrong continuation")
    trap = transfer.get("on_return", {}).get("qualified_interface")
    if trap != ("builtin.trap" if control and "trap_implementation_hash" in control else None):
        raise ValueError(f"{name}: wrong fallback")
    if len(body["words"]) != 6 or digest([schema, body]) != row["projection_digest"]:
        raise ValueError(f"{name}: invalid word count or projection digest")


def check(report):
    if report["schema"] != SCHEMA:
        raise ValueError("unknown projection schema")
    for package, field in (("syscalls", "package_snapshot"), ("builtin", "historical_provider_snapshot")):
        if read(PACKAGES / package / "package.json")["snapshot_id"] != report[field]:
            raise ValueError(f"wrong original {package} snapshot")

    def table(name):
        return read(PACKAGES / "syscalls" / f"{name}.json")

    functions = unique((r["implHash"], r) for r in table("functions"))
    registry = load_registry()
    if report["historical_catalog"] != f"syscall catalog {digest(registry)}":
        raise ValueError("historical syscall catalog differs from package rules")
    entries = registry["wrappers"]
    names = unique((r["interfaceHash"], r["name"]) for r in table("interfaces"))
    bindings = unique((r["implHash"], names[r["interfaceHash"]]) for r in table("bindings"))
    rows = report["rows"]
    if not functions or functions.keys() != entries.keys() or functions.keys() != rows.keys():
        raise ValueError("functions, boundary declarations and projections must cover the same identities")
    for key, row in rows.items():
        check_row(SCHEMA, functions[key], entries[key], bindings.get(key), row)
    modes = Counter(row["mode"] for row in rows.values())
    if report["modes"] != modes or not bindings.keys() <= rows.keys():
        raise ValueError("invalid binding or continuation inventory")
    closure_report = report.copy()
    version = closure_report.pop("candidate_version_hash", None)
    extended = closure_report.copy()
    extended.pop("provider_closure", None)
    original = extended.copy()
    identities = original.pop("canonical_identities", None)
    candidate = original.pop("candidate_catalog_digest", None)
    if digest(original) != REVIEWED:
        raise ValueError("unexpected projection report digest, review the changed rows")
    catalog = check_candidates(rows, functions, registry, report["selected_implementations"], identities, candidate)
    if digest(extended) != REVIEWED_IDENTITIES:
        raise ValueError("unexpected canonical identities or catalog, review the changed rows")
    count = check_closure(report, table("verification_obligations"))
    if digest(closure_report) != REVIEWED_CLOSURE:
        raise ValueError("unexpected provider closure, review the changed rows")
    check_version(version, selected_manifest(report, table, registry, catalog))
    print(f"Checked {len(rows)} syscall projections and identities, {len(bindings)} bound interfaces "
          f"({REVIEWED}), {count} call obligations and their primitive callers, "
          f"candidate catalog {candidate}, consumer VersionHash {version}.")


def active_signature_hash(manifest, signature):
    """Derive the active v2 FunctionSignatureHash for an authored prototype."""
    return hashlib.sha256("\0".join((
        "llmlang-function-signature/v2", manifest["language_version"],
        "sha256:" + manifest["language_component_registry_digest"], signature,
    )).encode()).hexdigest()


def check_transfer_review(packet, report):
    """Recompute the owner's exact two approved assumptions and their adapter evidence."""
    if (packet["schema"] != "llmlang-linux-transfer-review/v3"
            or packet["target"] != "linux-x86_64"
            or packet["historical_package_snapshot"] != report["package_snapshot"]
            or packet["historical_catalog"] != report["historical_catalog"]
            or set(packet["transfers"]) != {"read", "write"}):
        raise ValueError("wrong Linux transfer review scope")
    registry = load_registry()
    manifest = read(PACKAGES / "syscalls" / "manifest.json")
    catalog = {key: deepcopy(value) for key, value in registry.items() if key != "wrappers"}
    catalog["legacy_builtin_implementations"] = {}
    catalog["wrappers"] = {}
    signatures = unique((row["functionSignatureHash"], row["functionSignatureContent"])
                        for row in read(PACKAGES / "syscalls" / "function_signatures.json"))
    for name, transfer in packet["transfers"].items():
        historical = transfer["historical"]
        previous = historical["implementation_hash"]
        row = report["rows"][previous]
        entry = deepcopy(registry["wrappers"][previous])
        source = {key: value for key, value in registry.items() if key not in ("schema", "wrappers")}
        if (row["name"] != name or historical["rule"] != dict(source, implementation_hash=previous, entry=entry)
                or historical["function_signature_hash"] != row["signature"]
                or historical["signature"] != signatures[row["signature"]]):
            raise ValueError(f"{name}: mismatched historical transfer fact")
        candidate = transfer["unified_candidate"]
        active = historical["signature"].replace(": Usize)", ": USize)").removesuffix("AbiResult") + "I64"
        signature_hash = active_signature_hash(manifest, active)
        expected = canonical_identity({
            "functionSignatureHash": signature_hash, "providedContractHash": row["contract"],
            "arch": "x86_64", "os": "linux",
        }, row["projection"])
        builtin = report["selected_implementations"]["builtin.syscall"]
        if (candidate["signature"] != active or candidate["function_signature_hash"] != signature_hash
                or candidate["body_hash"] != expected["body_hash"]
                or candidate["canonical_ast"] != {"encoding_version": 1, "body": {"kind": "syscall_adapter", **row["projection"]}}
                or candidate["implementation_hash"] != expected["impl_hash"]
                or candidate["provided_contract_hash"] != row["contract"]
                or candidate["selected_builtin_implementation"] != builtin
                or candidate["selected_builtin_version"] != report["provider_version"]
                or candidate["status"] != "comparison_only"):
            raise ValueError(f"{name}: mismatched active transfer identity or provider")
        entry["primitive_implementation_hash"] = builtin
        catalog["wrappers"][expected["impl_hash"]] = entry
    proposed = packet["proposed_catalog"]
    approved = "0d395dec669cc85e2b8cad35177340c53a4eb21149cffe29924253d5d04b8652"
    if digest(catalog) != approved or proposed["digest"] != approved or proposed["status"] != "approved":
        raise ValueError("active transfer catalog differs from the approved digest or status")
    hashes = boundary_hashes(manifest, catalog)
    if set(proposed["contracts"]) != {pair["contract_hash"] for pair in hashes.values()}:
        raise ValueError("wrong active transfer contract membership")
    expected_rules = boundary_rows(manifest, catalog)
    if proposed["contract_rules"] != expected_rules:
        raise ValueError("wrong active transfer rule rows")
    print(f"Checked exact approved read/write catalog {approved}.")
    descriptors = check_descriptor_review(packet, report, registry, manifest, signatures)
    catalog["wrappers"].update(descriptors)
    combined = "269d4ad89de945f181888db1cfa0b006ea045d2048fa04b3c4fc814978606998"
    if digest(catalog) != combined or packet["combined_catalog_digest"] != combined:
        raise ValueError("combined Linux I/O catalog differs from the exact approved scope")
    print(f"Checked exact approved combined Linux I/O catalog {combined}.")


def check_descriptor_review(packet, report, registry, manifest, signatures):
    """Rebuild the separate descriptor catalog from its exact historical correspondence."""
    numbers = {"open": 2, "close": 3, "fcntl": 72, "openat": 257}
    if set(packet["descriptors"]) != set(numbers):
        raise ValueError("wrong descriptor review membership")
    catalog = {key: deepcopy(value) for key, value in registry.items() if key != "wrappers"}
    catalog.update(legacy_builtin_implementations={}, wrappers={})
    builtin = report["selected_implementations"]["builtin.syscall"]
    for name, evidence in packet["descriptors"].items():
        previous = evidence["historical_implementation"]
        row = report["rows"][previous]
        entry = registry["wrappers"][previous]
        active = signatures[row["signature"]].removesuffix("AbiResult") + "I64"
        signature_hash = active_signature_hash(manifest, active)
        identity = canonical_identity({
            "functionSignatureHash": signature_hash, "providedContractHash": row["contract"],
            "arch": "x86_64", "os": "linux",
        }, row["projection"])
        if (entry["syscall"] != name or row["number"] != numbers[name]
                or row["mode"] != "ordinary" or evidence != {
                    "historical_implementation": previous, "signature": active,
                    "signature_hash": signature_hash, "body_hash": identity["body_hash"],
                    "implementation_hash": identity["impl_hash"],
                }):
            raise ValueError(f"{name}: mismatched exact descriptor identity")
        catalog["wrappers"][identity["impl_hash"]] = dict(entry, primitive_implementation_hash=builtin)
    approved = "1f16d13be3423b745dc8c413725f4d5fdde788346f16605c20f75fb2ea1fb1c7"
    rule_keys = sorted(f"{pair['contract_hash']}:{pair['rule_hash']}"
                       for pair in boundary_hashes(manifest, catalog).values())
    if digest(catalog) != approved or packet["descriptor_catalog"] != {
        "digest": approved, "status": "approved", "rule_keys": rule_keys,
        "contract_rules": boundary_rows(manifest, catalog),
        "selected_builtin_implementation": builtin, "selected_builtin_version": report["provider_version"],
    }:
        raise ValueError("descriptor catalog differs from the exact approved scope")
    print(f"Checked exact approved descriptor catalog {approved}.")
    return catalog["wrappers"]


def lseek_review(report):
    """Derive a separate registry candidate from the checked historical lseek row."""
    syscall_package = PACKAGES / "syscalls"
    manifest = read(syscall_package / "manifest.json")
    registry = load_registry()
    entry = registry["wrappers"][LSEEK_IMPLEMENTATION]
    historical = next(row for row in read(syscall_package / "functions.json")
                      if row["implHash"] == LSEEK_IMPLEMENTATION)
    old_signature = "(fd: U32, offset: I64, whence: U32) -> AbiResult"
    old_rule = next(row for row in read(syscall_package / "contract_rules.json")
                    if row["ruleHash"] == LSEEK_RULE)
    if (entry["state"], entry["syscall"], entry["number"], entry["effects"]) != (
        "recorded", "lseek", 8, ["change_file_offset"]
    ) or entry["outcome"] != {
        "kind": "value_range", "min_success": -(1 << 63), "max_success": (1 << 63) - 1,
        "meaning": "file_offset", "can_fail": True,
    } or registry["assumptions"] != ["native_linux_x86_64", "no_return_interposition"]:
        raise ValueError("wrong historical lseek Linux scope, outcome range or shared file-offset effect")
    if old_rule["predicate"]["syscallBoundary"]["implementationHash"] != LSEEK_IMPLEMENTATION:
        raise ValueError("historical lseek rule selects a different wrapper")
    signatures = unique((row["functionSignatureHash"], row["functionSignatureContent"])
                        for row in read(syscall_package / "function_signatures.json"))
    if (signatures[historical["functionSignatureHash"]], historical["canonicalBody"], historical["arch"],
            historical["os"]) != (old_signature, "{\n    builtin::syscall(8, fd, offset, whence)\n}",
                                  "x86_64", "linux"):
        raise ValueError("wrong historical lseek source, prototype or target")
    contract = function_contract(manifest, [])
    if contract != historical["providedContractHash"] or contract != entry["provided_contract_hash"]:
        raise ValueError("wrong historical lseek provided contract")

    builtin_manifest = read(PACKAGES / "builtin" / "manifest.json")
    if builtin_manifest["dependencies"] != {}:
        raise ValueError("archived builtin has unexpected dependencies")
    primitive = read(ROOT / "draft/src/server/primitive_contracts.json")["contracts"][entry["primitive_implementation_hash"]]
    if (primitive["primitive"], primitive["provided_contract_hash"]) != ("builtin__syscall", contract):
        raise ValueError("wrong primitive registration for lseek")
    primitive = dict(primitive, result="I64")
    reference = "sha256:" + digest({
        "schema": "llmlang-linux-syscall-i64/v1", "primitive": "builtin__syscall", "entry": primitive,
    }, domain="llmlang-primitive-contract/v1")
    raw_parameters = ["number", *(f"arg{i}" for i in range(6))]
    raw_signature = f"({', '.join(f'{name}: USize' for name in raw_parameters)}) -> I64"
    raw_signature_hash = active_signature_hash(builtin_manifest, raw_signature)
    raw = {"encoding_version": 1, "body": {
        "parameters": ["usize"] * 7, "result": "i64", "statements": [{"kind": "return", "value": {
            "kind": "primitive_call", "reference": reference, "result": "i64",
            "arguments": [{"kind": "binding", "id": i} for i in range(7)],
        }}],
    }}
    builtin = semantic_identity(dict(historical, functionSignatureHash=raw_signature_hash), raw)
    version = report["provider_version"]
    if builtin["impl_hash"] != report["selected_implementations"]["builtin.syscall"]:
        raise ValueError("active lseek primitive differs from the checked provider closure")
    interface = {
        "name": "builtin.syscall", "version_hash": version,
        "interface_hash": interface_hash("builtin.syscall", contract, raw_signature_hash),
        "required_contract_hash": contract,
    }
    call = {"package_slot": "builtin", "qualified_interface": interface["name"],
            "required_interface_hash": interface["interface_hash"], "required_contract_hash": contract,
            "function_signature_hash": raw_signature_hash}
    projection = {
        "call": call, "number_operand": 8, "transfer": {"kind": "return"},
        "words": [{"kind": "integer", "parameter": i, "source": ty}
                  for i, ty in enumerate(("u32", "i64", "u32"))] + [{"kind": "zero"}] * 3,
    }
    if report["rows"][LSEEK_IMPLEMENTATION]["projection"] != projection:
        raise ValueError("lseek projection differs from the precise descriptor, signed offset, whence or padding")
    legacy = report["canonical_identities"][LSEEK_IMPLEMENTATION]
    original_edge, = (row for row in read(syscall_package / "verification_obligations.json")
                      if row["callerImplHash"] == LSEEK_IMPLEMENTATION and row["kind"] == "call_compatibility")
    replayed_edge, = (row for row in report["provider_closure"]["obligations"].values()
                      if row["caller_impl_hash"] == legacy["impl_hash"])

    signature = old_signature.removesuffix("AbiResult") + "I64"
    signature_hash = active_signature_hash(manifest, signature)
    function = dict(historical, functionSignatureHash=signature_hash)
    comparison = canonical_identity(function, projection)
    literal = lambda value: {"kind": "integer", "ty": "usize", "value": value}
    ordinary = {"encoding_version": 1, "body": {
        "parameters": ["u32", "i64", "u32"], "result": "i64", "statements": [{"kind": "return", "value": {
            "kind": "package_call", "reference": call,
            "signature": {"abi_operands": [{"kind": kind} for kind in (
                "word", "zero_extend_u32", "word", "zero_extend_u32", "word", "word", "word",
            )], "result": "i64"},
            "arguments": [literal("8"), *({"kind": "binding", "id": i} for i in range(3)),
                          literal("0"), literal("0"), literal("0")],
        }}],
    }}
    ordinary_identity = semantic_identity(function, ordinary)
    imports = {}
    provider_inputs = digest(["llmlang-dependent-provider-inputs/v1", version, imports])
    active_edge = call_obligation(manifest, ordinary_identity["impl_hash"], contract, builtin["impl_hash"],
                                  contract, historical, interface, provider_inputs_hash=provider_inputs)
    catalog = dict(registry, legacy_builtin_implementations={}, wrappers={
        comparison["impl_hash"]: dict(entry, primitive_implementation_hash=builtin["impl_hash"]),
    })
    return {
        "schema": "llmlang-linux-lseek-review/v1", "status": "candidate", "target": "linux-x86_64",
        "historical": {"snapshot_id": report["package_snapshot"], "catalog": report["historical_catalog"],
                       "source_implementation": LSEEK_IMPLEMENTATION, "signature": old_signature,
                       "signature_hash": historical["functionSignatureHash"], "rule": old_rule,
                       "primitive_obligation": original_edge, "replayed_primitive_obligation": replayed_edge},
        "wrapper": {"signature": signature, "signature_hash": signature_hash, "provided_contract_hash": contract,
                    "interface_hash": interface_hash("syscalls.lseek", contract, signature_hash),
                    "comparison": {**comparison, "canonical_ast": {"encoding_version": 1,
                                                                  "body": {"kind": "syscall_adapter", **projection}}},
                    "ordinary": {**ordinary_identity, "canonical_ast": ordinary, "primitive_obligation": active_edge}},
        "builtin": {**builtin, "version_hash": version, "imports": imports, "provider_inputs_hash": provider_inputs,
                    "signature": raw_signature, "signature_hash": raw_signature_hash, "binding": interface,
                    "primitive_reference": reference},
        "candidate_catalog": {"status": "candidate", "digest": digest(catalog),
                              "contract_rules": boundary_rows(manifest, catalog)},
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("--transfer-review", type=Path)
    lseek = parser.add_mutually_exclusive_group()
    lseek.add_argument("--lseek-review", type=Path, help="validate an exact lseek candidate packet")
    lseek.add_argument("--write-lseek-review", type=Path, help="write the exact candidate packet to a new path")
    args = parser.parse_args()
    try:
        report = read(args.report)
        check(report)
        if args.transfer_review:
            check_transfer_review(read(args.transfer_review), report)
        if args.lseek_review or args.write_lseek_review:
            candidate = lseek_review(report)
            if args.lseek_review and read(args.lseek_review) != candidate:
                raise ValueError("lseek candidate differs from checked scope, rule, ABI or provider closure")
            if args.write_lseek_review:
                with args.write_lseek_review.open("x", encoding="utf-8") as output:
                    output.write(json.dumps(candidate, ensure_ascii=False, indent=4, sort_keys=True) + "\n")
            print(f"Checked exact Linux lseek candidate catalog {candidate['candidate_catalog']['digest']}.")
    except (ValueError, KeyError, TypeError, AttributeError, OSError, StopIteration) as exc:
        parser.exit(1, f"Invalid syscall projection evidence — {exc}\n")
