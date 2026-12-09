"""Render the bound v24 scanner headers and expose a fixed primitive adapter."""

from hashlib import sha256
import json
from pathlib import Path
import re

from bootstrap_conformance import digest, require
from package_suite_receipt import artifact
from v24_clean_gate import PACKAGE, check_abi


ENTRY = "d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb"
RUN_FRAME = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
SPECIAL = {
    ENTRY,
    "6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3",  # Full checker.
    "b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af",  # Legacy lowerer.
    "820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1",  # Full lowerer.
}
FALLIBLE_I32 = {
    "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139",  # Record offset.
    "5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90",  # Capacity.
}
ABI_TYPES = {"ByteSlice": "& [u8]", "ByteVec": "Vec < u8 >", '"&mut [U8]"': "& mut [u8]",
             "Bool": "bool", "U8": "u8", "I32": "I32", "Usize": "Usize"}
LEGACY_PRIMITIVES = {
    "stdout": "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
    "stdin": "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1",
    "read": "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc",
    "write_all": "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504",
    "to_vec": "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832",
    "extend_from_slice": "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1",
}
SIG = re.compile(r"\(([^()]*)\) -> ([A-Za-z][A-Za-z0-9]*)")
PARAM = re.compile(r'([a-z][a-z0-9_]*): ([A-Za-z][A-Za-z0-9]*|"&mut \[U8\]")')
ID = re.compile(r"[0-9a-f]{64}")
HOST = Path(__file__).resolve().with_name("v24_host_primitives.rs")


def scanner_header(implementation, signature):
    """Lower a signature only. The authored scanner supplies every body."""
    match = SIG.fullmatch(signature)
    require(ID.fullmatch(implementation) and implementation not in SPECIAL and match,
            "unsupported v24 scanner ABI signature")
    parameters = []
    names = set()
    for argument in match[1].split(", ") if match[1] else ():
        param = PARAM.fullmatch(argument)
        require(param and param[2] in ABI_TYPES and param[1] not in names,
                "unsupported or duplicate v24 ABI parameter")
        names.add(param[1])
        parameters.append(f"{param[1]} : {ABI_TYPES[param[2]]}")
    require(match[2] in ABI_TYPES, "unsupported v24 ABI return type")
    result = ABI_TYPES[match[2]]
    if implementation in FALLIBLE_I32:
        require(result == "I32", "unexpected fallible v24 ABI return type")
        result = "core :: result :: Result < I32 , LlmlangError >"
    visibility = "pub " if implementation == RUN_FRAME else ""
    return f'{visibility}fn llmlang_source_{implementation} ({" , ".join(parameters)}) -> {result} '


def load_native_abi(root, frozen):
    """Return verified data and fixed source from the checkout, never a caller's Rust."""
    abi = artifact(root, root / "v24-abi.json")
    metadata = json.loads(abi.read_bytes())
    check_abi(metadata, frozen["abi"])
    functions = metadata["packages"][PACKAGE]
    living = set(frozen["bound_implementations"])
    require(len(living) == 32 and SPECIAL <= living and FALLIBLE_I32 <= living,
            "unexpected v24 definition or ABI override inventory")
    headers = {impl: scanner_header(impl, functions["signatures"][functions["implementations"][impl]])
               for impl in sorted(living - SPECIAL)}
    library = metadata["packages"]["stdlib"]
    require(set(LEGACY_PRIMITIVES.values()) <= library["implementations"].keys(),
            "host primitive signatures are missing from the frozen stdlib")
    source = HOST.read_bytes()
    for impl in LEGACY_PRIMITIVES.values():
        require(source.count(f"fn llmlang_source_{impl}".encode()) == 1, "host primitive linkage drift")
    evidence = {"abi_sha256": digest(abi), "host_source_sha256": sha256(source).hexdigest(),
                "host_primitive_signatures": {role: library["implementations"][impl]
                                              for role, impl in LEGACY_PRIMITIVES.items()},
                "scanner_headers_sha256": sha256(json.dumps(headers, sort_keys=True).encode()).hexdigest(),
                "scanner_headers": len(headers)}
    return headers, source, evidence


def support_abi(checkout, live, frontend, scanner, *, replay=False):
    """Check the prepared ABI and host source at the support runner boundary."""
    from clean_live_gate import ENV, git
    from v24_clean_gate import package_inputs
    from v24_fresh_frontend import check_capture_origin

    root = live.resolve(strict=True).parent
    require(frontend.resolve(strict=True) == root / "v24-frontend",
            "support frontend is outside the enclosing live run")
    checked_path = artifact(root, root / "v24-frontend-inputs/checked-frontend.json")
    checked = json.loads(checked_path.read_bytes())
    report = artifact(root, frontend / "v24-front-end-regeneration.json")
    require(checked["sha256"] == digest(report)
            and json.loads(report.read_bytes())["live_receipt_sha256"] == digest(artifact(root, live)),
            "support frontend and live producer belong to different runs")
    host_input = artifact(root, root / "carrier/authored.rs")
    origin = check_capture_origin(root, live, root / "live-captures", host_input, replay=replay)
    # A comparison replay remains ineligible for cold success even if its
    # input happens to have a valid original live capture stamp.
    require(checked["capture_origin"] == origin, "support frontend was prepared with another capture origin")
    headers, host, facts = load_native_abi(root, package_inputs(checkout, git, ENV))
    require(checked["native_abi"] == facts and checked["abi_sha256"] == facts["abi_sha256"]
            and artifact(root, root / "v24-host-primitives.rs").read_bytes() == host,
            "ABI or fixed host primitives differ from same-run preparation")
    for header in headers.values():
        # The authenticated scanner already supplies its own body. Check
        # only that its declaration literal matches the typed projection.
        literal_prefix = b"&b" + json.dumps(header).encode()[:-1]
        require(scanner.count(literal_prefix) == 1, "authored scanner declaration differs from canonical ABI")
    return host, facts | {"capture_origin": origin}
