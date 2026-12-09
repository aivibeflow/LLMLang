"""Preflight and check a fresh proof of the exact bound v24 compiler."""

from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import subprocess
import tarfile

from bootstrap_conformance import digest, native_artifact, require
from package_suite_receipt import PACKAGES, artifact, checked_cases, emission, read_contracts


SOURCE = "37f892bddf5784d157f67dae25dbc2eda120424a"
SOURCE_TREE = "94f63ff4fc52da2d74bb5c09c2524a22435120d8"
PACKAGE = "bootstrap_scalar"
SNAPSHOT = "47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37"
DEPENDENCIES = {
    "builtin": "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
    "syscalls": "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
    "stdlib": "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c",
}
BINDINGS = {
    "bootstrap_scalar.main": "d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb",
    "bootstrap_scalar.run_frame": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
}
UNLINKED = "184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9"
FRONTEND = "64c6c91cea391ee4a5ca3fa612b704c5e0311213"
PACKAGE_REFERENCE = "18e381df0b67b52fc15059d32dade5f73451a94c"
PACKAGE_REFERENCE_RECEIPT = "3e8f5437ef6cc64a3e2b9ed4094521f2aa5ad840b6029c8a945edcf0add3aded"
SUPPORT_REFERENCE = "327141018f79a55cc645fcd24446ef8548506e4b"
SUPPORT_REFERENCE_RECEIPT = "37a378e66368d6eac359038ddcc662279cfc19026315b82c233944bd4fce8c48"
SUPPORT_SOURCE = "eb05900ef1588b58e0b88cf18798be2496460a24"
SUPPORT_ROLES = {"scanner", "full-lexer", "package-launcher"}
V24_PREREQUISITES = (
    "pin a package harness using only same-run emitter, exporter and provider inputs",
    "consume the same-run support preparation and retain 32714101 Pass 1 to Pass 2 support lineage",
    "link the same package-directory launcher that runs the 41 examples with the data-only ABI",
    "emit and link complete Rust from the own-package directory, then run all 41 examples on the same measured stage executables",
)
POLICY = {"route_gate", "spg_exporter", "row_admission", "binding_dispatch", "source_lowering"}
PRIMITIVES = {"stdio", "sha256", "byte_vector"}
SCOPE = "adr016-v24-fresh-package-closure"


def host_primitives():
    """Fingerprint the exact crypto inputs used by the pinned v24 tooling."""
    sources = {
        "libcrypto.so.3": "a4e00ad0bb09d820ba5c41672567e965d4ca03153f7842751ef243355a569805",
        "libcrypto.a": "d8089260dc704bda3d3985ffb0ec250065f4554009208fc11031061ec1260614",
        "libz.a": "7818da3ec35f602c6f3ea5b0e574a208bb3e492a247e9c2fa994ee539d3c5069",
        "libzstd.a": "e676109feb647fc46e658d9a85849723426dead95a487733fbfed06aff4060a4",
    }
    directory = Path("/usr/lib/x86_64-linux-gnu")
    verified = {}
    for name, pin in sources.items():
        path = (directory / name).resolve(strict=True)
        require(path.is_file() and digest(path) == pin, f"v24 declared host crypto input differs: {name}")
        verified[name] = {"path": str(path), "sha256": pin}
    return verified


def source_archive(checkout, env, base, names):
    paths = [f"{base}/{name}" for name in names]
    result = subprocess.check_output(["/usr/bin/git", "-C", checkout, "archive", SOURCE, *paths], env=env)
    with tarfile.open(fileobj=BytesIO(result)) as stream:
        return {
            str(Path(member.name).relative_to(base)): stream.extractfile(member).read()
            for member in stream.getmembers() if member.isfile()
        }



def abi_metadata(files):
    """Project only canonical signature and type/layout data from frozen SPG files."""
    packages = {}
    for name in (PACKAGE, *DEPENDENCIES):
        prefix = f"{name}/"
        signatures = json.loads(files[prefix + "function_signatures.json"])
        declared = {signature["functionSignatureHash"]: signature["functionSignatureContent"]
                    for signature in signatures}
        require(len(declared) == len(signatures), f"{name}: duplicate ABI signatures")
        functions = json.loads(files[prefix + "functions.json"])
        mapping = {row["implHash"]: row["functionSignatureHash"] for row in functions}
        require(len(mapping) == len(functions) and set(mapping.values()) <= set(declared),
                f"{name}: missing or duplicate ABI declarations")
        packages[name] = {"signatures": declared, "implementations": mapping,
                          **{table: json.loads(files[f"{prefix}{table}.json"])
                             for table in ("structure_types", "structure_layouts", "structure_bindings")}}
    return {"scope": "adr016-v24-canonical-abi", "source_tree": SOURCE_TREE, "snapshot": SNAPSHOT,
            "packages": packages}


def check_abi(value, expected):
    require(value == expected, "ABI input differs from frozen signature and type metadata")

def package_inputs(checkout, git, env):
    require(git(checkout, "rev-parse", SOURCE + "^{tree}") == SOURCE_TREE, "wrong frozen v24 source tree")
    files = source_archive(checkout, env, "draft/packages", (PACKAGE, *DEPENDENCIES))
    examples = source_archive(checkout, env, "draft/examples", PACKAGES)
    for name, (_, snapshot, rules_sha256) in PACKAGES.items():
        require(json.loads(examples[f"{name}/package.json"])["snapshot_id"] == snapshot
                and sha256(examples[f"{name}/contract_rules.json"]).hexdigest() == rules_sha256,
                f"{name}: wrong checked-in example snapshot or contracts")
    for name, snapshot in {PACKAGE: SNAPSHOT, **DEPENDENCIES}.items():
        metadata = json.loads(files[f"{name}/package.json"])
        require((metadata["name"], metadata["snapshot_id"]) == (name, snapshot),
                f"{name}: wrong pinned v24 package selection")
    manifest = json.loads(files[f"{PACKAGE}/manifest.json"])
    require(manifest["dependencies"] == {
        name: json.loads(files[f"{name}/package.json"])["selection"]["version"] for name in ("builtin", "stdlib")
    }, "wrong direct v24 dependency selection")
    interfaces = {row["interfaceHash"]: row["name"]
                  for row in json.loads(files[f"{PACKAGE}/interfaces.json"])}
    bindings = {interfaces[row["interfaceHash"]]: row["implHash"]
                for row in json.loads(files[f"{PACKAGE}/bindings.json"])
                if (row["arch"], row["os"]) == ("x86_64", "linux")}
    require(bindings == BINDINGS, "wrong bound v24 entry selections")
    rows = json.loads(files[f"{PACKAGE}/functions.json"])
    implementations = {row["implHash"] for row in rows}
    require(len(rows) == len(implementations) == 33 and UNLINKED in implementations
            and set(BINDINGS.values()) <= implementations, "unexpected bound v24 definition inventory")
    return {
        "source_commit": SOURCE, "source_tree": SOURCE_TREE, "snapshot": SNAPSHOT,
        "ordered_dependencies": list(DEPENDENCIES.items()), "bindings": BINDINGS,
        "bound_implementations": sorted(implementations - {UNLINKED}),
        "unlinked_implementation": UNLINKED,
        "abi": abi_metadata(files),
        "files": {name: sha256(data).hexdigest() for name, data in sorted(files.items())},
        "example_files": {name: sha256(data).hexdigest() for name, data in sorted(examples.items())},
    }



def check_support_reference(path, inputs):
    """Read the independently published evidence for comparison, never for compiler inputs."""
    require(digest(path) == SUPPORT_REFERENCE_RECEIPT, "wrong published support comparison receipt")
    record = json.loads(path.read_bytes())
    require(record["scope"] == "adr016-v24-complete-package-with-measured-support"
            and record["baseline_receipt_sha256"] == PACKAGE_REFERENCE_RECEIPT
            and record["frontend"]["revision"] == FRONTEND and record["source"] == SOURCE
            and record["snapshot"] == SNAPSHOT and record["measured_modules"] == inputs["bound_implementations"]
            and record["support_sources"].keys() == SUPPORT_ROLES and record["abi_oracle_sha256"],
            "unexpected published v24 support evidence")
    require(record["levels"].keys() == {"O0", "O3"}, "published evidence lacks both levels")
    reference = None
    for level, measurement in record["levels"].items():
        first, second = measurement["passes"]
        require(first["input_support_origin"]["kind"] == "archived-authored-preparation"
                and second["input_support_origin"] == {"kind": "measured-package-producer", "generation": 1,
                                                        "producer_elf_sha256": first["compiler"]["sha256"]},
                f"{level}: published support lineage differs")
        for stage in (first, second):
            raw = (stage["emitted"], stage["emitted_support"], stage["linked_rust_sha256"])
            reference = raw if reference is None else reference
            require(set(stage["emitted"]) == set(inputs["bound_implementations"])
                    and stage["emitted_support"].keys() == SUPPORT_ROLES and raw == reference,
                    f"{level}: published definition or support parity differs")
    return {"role": "evidence-only", "revision": SUPPORT_REFERENCE, "sha256": digest(path),
            "package_definitions": 32, "derived_support": sorted(SUPPORT_ROLES),
            "contains_abi_oracle_dependency": True}

def check_tree(root, expected, kind):
    require(root.is_dir() and root.resolve(strict=True) == root, f"expected a same-run {kind} directory")
    files = {}
    for entry in root.rglob("*"):
        require(not entry.is_symlink(), f"symlink in the v24 package directory: {entry.name}")
        if not entry.is_dir():
            require(entry.is_file(), f"non-regular v24 package file: {entry.name}")
            files[entry.relative_to(root).as_posix()] = digest(entry)
    require(files == expected, f"{kind} files differ from the frozen checkout")


def check_link_inputs(stage, approved_host):
    require(set(stage["policy"].keys()) == POLICY, "unaccounted compiler policy")
    for role, item in stage["policy"].items():
        require(item["origin"] == "authored" and item["emission"],
                f"{role}: compiler policy was not regenerated by an authored producer")
    require(stage["host_inputs"] == approved_host and set(approved_host) <= PRIMITIVES,
            "unapproved host input; SPG selection and row admission are compiler policy")


def check_externs(argv, approved_host):
    externs = []
    for index, arg in enumerate(argv):
        if arg == "--extern":
            require(index + 1 < len(argv), "missing --extern argument")
            externs.append(argv[index + 1])
        elif arg.startswith("--extern="):
            externs.append(arg.split("=", 1)[1])
    paths = {entry.partition("=")[2] for entry in externs}
    require(paths <= {item["path"] for item in approved_host.values()},
            "compiler link used an unapproved host archive")



def check_support(stage, root, compiler, linked, commands, previous, preparation_sha):
    """Keep derived support separate from stored definitions and check live lineage."""
    expected = ({"kind": "same-run-authored-rewriter-preparation", "receipt_sha256": preparation_sha}
                if previous is None else {"kind": "measured-package-producer", "generation": 1,
                                          "producer_elf_sha256": previous["compiler"]["sha256"]})
    require(stage["support_origin"] == expected, "prepared package support carried beyond warmup")
    require(stage["support"].keys() == stage["input_support_sha256"].keys() == SUPPORT_ROLES,
            "incomplete derived support inventory")
    if previous is not None:
        require(stage["input_support_sha256"] == previous["emitted_support_sha256"],
                "package support link did not use preceding live output")
    emitted = {}
    for role, record in stage["support"].items():
        body = artifact(root, record["body"])
        require(record["origin"] == "derived-authored", f"{role}: support is not a derived authored body")
        command = commands[record["emission"]]
        raw = emission(root, command, [str(compiler), "project-v24-support", SNAPSHOT, PACKAGE, role,
                                       digest(body), record["signature"], *DEPENDENCIES.values()])
        require(command["stdin"] == {"path": str(body), "sha256": digest(body)}
                and command["executed_elf_sha256"] == stage["compiler"]["sha256"],
                f"{role}: support emission changed source or compiler")
        emitted[role] = sha256(raw).hexdigest()
        require(linked.count(raw) == 1 and emitted[role] == stage["input_support_sha256"][role],
                f"{role}: support output differs from linked bytes")
    require(emitted == stage["emitted_support_sha256"], "derived support emission receipt differs")



def check_rebuild_link(root, stage, rust, commands, approved_host, retired):
    """The actual package-directory output must be independently linkable."""
    rebuilt = stage["rebuilt"]
    binary = artifact(root, rebuilt["path"])
    source = artifact(root, rebuilt["rust"])
    link = commands[stage["rebuild_link_command"]]
    require(source.read_bytes() == rust and link["exit"] == 0
            and link["argv"][-3:] == [str(source), "-o", str(binary)],
            "rebuild link did not use own-package output")
    require(native_artifact(binary)["sha256"] == rebuilt["sha256"] not in retired
            and not binary.samefile(artifact(root, stage["compiler"]["path"])),
            "rebuild does not identify a fresh linked compiler")
    check_externs(link["argv"], approved_host)
    return rebuilt


def check_closure(report, root, inputs, approved_host, frontend=None):
    """Check the normalized result of an exact same-run harness.

    The caller supplies the package inventory and primitive artifacts from
    the clean run. This checker does not discover completeness of process
    traces. The pinned harness must account for all executed policy and
    linker inputs before a clean proof can call this checker.
    """
    require(report["scope"] == SCOPE and not report["historical_inputs"],
            "wrong v24 proof scope or historical build inputs")
    require(frontend is not None and report.get("frontend_receipt_sha256") == frontend["sha256"],
            "v24 package proof must use the freshly checked front-end receipt")
    capture_stamp = artifact(root, root / "live-capture-provenance.json")
    require(frontend["capture_origin"] == {"kind": "fresh-clean-run", "receipt_sha256": digest(capture_stamp)},
            "cold success requires the current run's captured producer, not a replay")
    host = artifact(root, root / "v24-host-primitives.rs")
    require(report["host_source_sha256"] == frontend["native_abi"]["host_source_sha256"] == digest(host),
            "wrong fixed host primitive adapter")
    abi = artifact(root, root / "v24-abi.json")
    require(report.get("abi_sha256") == digest(abi) == frontend["abi_sha256"],
            "missing same-run canonical ABI metadata")
    check_abi(json.loads(abi.read_bytes()), inputs["abi"])
    packages = root / "v24-input"
    check_tree(packages, inputs["files"], "v24 package and dependency")
    package = packages / PACKAGE
    examples = root / "examples"
    check_tree(examples, inputs["example_files"], "checked-in example")
    contracts = read_contracts(examples)
    require(set(report["levels"]) == {"O0", "O3"}, "missing optimization level")
    commands = {item["name"]: item for item in report["commands"]}
    require(len(commands) == len(report["commands"]), "duplicate compiler command")
    retired = set(report["retired_seed_elf_sha256"])
    require(bool(retired), "missing initial seed exclusion")
    for role, record in approved_host.items():
        require(digest(artifact(root, record["path"])) == record["sha256"],
                f"host primitive changed: {role}")
    seen = set()
    example_rust, observations = {}, {}
    package_rust = None

    for level, passes in report["levels"].items():
        require([stage["generation"] for stage in passes] == [1, 2],
                f"{level}: expected both v24 package generations")
        previous_output, previous, prior_link = None, None, None
        for stage in passes:
            tag = f"{level}/stage-{stage['generation']}"
            expected = frontend["levels"][level][stage["generation"] - 1]
            require(stage.get("frontend_producer_elf_sha256") == expected["producer_elf_sha256"],
                    f"{tag}: package proof used a different front-end producer")
            require(stage.get("linked_frontend") == expected["modules"],
                    f"{tag}: package proof carried or substituted front-end policy")
            check_link_inputs(stage, approved_host)
            compiler = artifact(root, stage["compiler"]["path"])
            if prior_link:
                require(prior_link == stage["compiler"],
                        f"{tag}: Stage 2 did not use the executable linked from Stage 1's own package")
            identity = compiler.stat()
            inode = identity.st_dev, identity.st_ino
            require(inode not in seen and native_artifact(compiler)["sha256"] == stage["compiler"]["sha256"]
                    and stage["compiler"]["sha256"] not in retired,
                    f"{tag}: compiler is reused, retired or differs from its receipt")
            seen.add(inode)
            linked = artifact(root, stage["compiler"]["rust"]).read_bytes()
            require(linked.count(host.read_bytes()) == 1, f"{tag}: fixed host primitives were not linked")
            require(bool(linked) and (previous_output is None or linked == previous_output),
                    f"{tag}: Stage 2 did not link Stage 1's complete package output")
            check_support(stage, root, compiler, linked, commands, previous, frontend["support_preparation_sha256"])
            previous = stage
            command = commands[stage["link_command"]]
            require(command["exit"] == 0 and command["argv"][-3:] == [stage["compiler"]["rust"], "-o", str(compiler)],
                    f"{tag}: linked compiler source differs")
            require(set(stage["modules"]) == set(inputs["bound_implementations"]),
                    f"{tag}: incomplete compiler-owned definition set")
            check_externs(command["argv"], approved_host)
            producer = artifact(root, stage["producer"]["path"])
            require(stage["producer"]["origin"] == "authored"
                    and native_artifact(producer)["sha256"] == stage["producer"]["sha256"] not in retired
                    and not producer.samefile(compiler), f"{tag}: wrong or retired authored producer")
            for name, record in [*stage["modules"].items(), *stage["policy"].items()]:
                require(record["origin"] == "authored", f"{tag}/{name}: seed-produced compiler logic")
                projected = commands[record["emission"]]
                raw = emission(root, projected, [str(producer), *record["args"]])
                projected_path = artifact(root, record["rust"])
                require(linked.count(raw) == 1 and projected_path.read_bytes() == raw,
                        f"{tag}/{name}: emitted module not linked into the compiler")
            for role, pin in expected["modules"].items():
                rust = artifact(root, stage["policy"][role]["rust"])
                require(digest(rust) == pin, f"{tag}/{role}: linked policy differs from fresh emission")
            rebuild = commands[stage["rebuild_command"]]
            require(rebuild["dependency_root"] == str(packages), f"{tag}: wrong package dependency root")
            require(rebuild["executed_elf_sha256"] == stage["compiler"]["sha256"],
                    f"{tag}: package rebuild used another compiler ELF")
            previous_output = emission(root, rebuild, [str(compiler), str(package)])
            prior_link = check_rebuild_link(root, stage, previous_output, commands, approved_host, retired)
            if package_rust is None:
                package_rust = previous_output
            require(package_rust == previous_output, f"{tag}: complete v24 Rust differs")
            require(set(stage["examples"]) == contracts.keys(), f"{tag}: incomplete package suite")
            for name, item in stage["examples"].items():
                emit = commands[item["emit_command"]]
                require(emit["dependency_root"] == str(packages), f"{tag}/{name}: wrong example dependency root")
                require(emit["executed_elf_sha256"] == stage["compiler"]["sha256"],
                        f"{tag}/{name}: example used another compiler ELF")
                raw = emission(root, emit, [str(compiler), str(examples / name)])
                rust = artifact(root, item["rust"])
                program = artifact(root, item["program"]["path"])
                compile_example = commands[item["link_command"]]
                require(rust.read_bytes() == raw
                        and compile_example["exit"] == 0
                        and compile_example["argv"][-3:] == [str(rust), "-o", str(program)]
                        and native_artifact(program)["sha256"] == item["program"]["sha256"] not in retired,
                        f"{tag}/{name}: runtime executable differs from the emitted example Rust")
                require(all(case["executed_elf_sha256"] == item["program"]["sha256"] for case in item["cases"]),
                        f"{tag}/{name}: raw cases used another program")
                result = checked_cases([{key: value for key, value in case.items() if key != "executed_elf_sha256"}
                                        for case in item["cases"]], contracts[name], f"{tag}/{name}")
                require(example_rust.setdefault(name, raw) == raw
                        and observations.setdefault(name, result) == result, f"{tag}/{name}: suite parity differs")
