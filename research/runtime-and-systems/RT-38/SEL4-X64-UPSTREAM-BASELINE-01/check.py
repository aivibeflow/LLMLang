"""Pin upstream X64 source, session declarations and documented proof scope."""

from concurrent.futures import ThreadPoolExecutor
from hashlib import sha1, sha256
import json
import re
from urllib.request import urlopen
import xml.etree.ElementTree as ET

L4V = "12c300e75bb0ca0c82f76496fafacd7e614c0aba"
SEL4 = "62e345c240a15671484530b4e6e069ce266c28d7"
DOCS = "97021d2f0b9458703d2254a34553a57f1f2ec3a1"
ISABELLE = "e64f55a6b7d0e803f73f13e346e7630f3f021dc8"
MANIFEST = "f412116c93f43eb4d0726e3ddc06a5b42f2bb952"
SOURCES = {
    "manifest": ("verification-manifest", MANIFEST, "17.0.0.xml", "f8e6053a6440ed5157131c97f128a2f5892ed78e"),
    "verified_configurations": ("docs", DOCS, "projects/sel4/verified-configurations.md",
                                "807da27144e0c098c3fd718fee7247070a2e3e6d"),
    "pc99_hardware": ("docs", DOCS, "Hardware/X64.md", "35be04dc6dac916ff7a919279e036fc96256e17e"),
    "kernel_config": ("seL4", SEL4, "src/plat/pc99/config.cmake", "6a382b203f59fc1cc85c299fd8b6dd092348a390"),
    "spec_root": ("l4v", L4V, "spec/ROOT", "3e802241cbe347100330995c4cb77e0e9010211a"),
    "proof_root": ("l4v", L4V, "proof/ROOT", "f70b5815808cbe1cb66d9efb8787893ef615990c"),
    "spec_tests": ("l4v", L4V, "spec/tests.xml", "cae07e359004bfba9820bdd0b433dfecb6613e25"),
    "proof_tests": ("l4v", L4V, "proof/tests.xml", "20c9ec102f3e9f5341b9598b366fd635fb7dc744"),
    "design_refinement": ("l4v", L4V, "proof/refine/Refine.thy", "bce948fd573e5aa60ad5b9727d2a53d3fc7e2fa1"),
    "c_refinement": ("l4v", L4V, "proof/crefine/X64/Refine_C.thy", "4c03de8dad09a6c88d9b8e727fd7a52c15a61efd"),
}
TESTS = ("ASpec", "ExecSpec", "AInvs", "BaseRefine", "Refine", "c-kernel", "CKernel", "CSpec", "CBaseRefine", "CRefine")


def fetch(item):
    """Acquire an upstream source by commit and verify its independent Git blob identity."""
    name, (repository, revision, path, expected) = item
    url = f"https://raw.githubusercontent.com/seL4/{repository}/{revision}/{path}"
    with urlopen(url, timeout=20) as response:
        data = response.read()
    blob = sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
    assert blob == expected, (name, blob)
    return name, (data.decode(), {"url": url, "git_blob": blob, "sha256": sha256(data).hexdigest(), "bytes": len(data)})


def hide_comments(text):
    """Retain source coordinates while removing nested Isabelle comments."""
    delimiters = list(re.finditer(r"\(\*|\*\)", text))
    depth = 0
    previous = 0
    code = []
    for token in delimiters:
        chunk = text[previous:token.start()]
        code.append("".join("\n" if char == "\n" else " " for char in chunk) if depth else chunk)
        code.append("  ")
        depth += 1 if token.group() == "(*" else -1
        assert depth >= 0
        previous = token.end()
    assert depth == 0
    code.append(text[previous:])
    return "".join(code)


def statement(text, name):
    """Read a named theorem declaration and its quoted proposition from the theory."""
    match = re.search(rf"^theorem {re.escape(name)}:\s*\n\s*\"([^\"]+)\"", text, re.M)
    assert match, name
    return {"line": text.count("\n", 0, match.start()) + 1,
            "statement": " ".join(match[1].split())}


def main():
    """Reconcile pinned source statements with the declared platform and upstream sessions."""
    with ThreadPoolExecutor(max_workers=4) as pool:
        files = dict(pool.map(fetch, SOURCES.items()))
    text = {name: fields[0] for name, fields in files.items()}
    pins = {row.attrib["name"]: row.attrib["revision"]
            for row in ET.fromstring(text["manifest"]).findall("project")}
    assert pins["l4v"] == L4V and pins["seL4"] == SEL4 and pins["isabelle"] == "refs/tags/Isabelle2025-2"
    assert files["manifest"][1]["sha256"] == "18d3c99282878462b2c863c79f1dad9bb5bb86666329d411f468deb3d7302f3a"

    published = text["verified_configurations"].split("### Intel x64 (`X64`)", 1)[1]
    props = published.partition("The following properties are verified:")[2]
    claims = re.findall(r"^- (.+)$", props.partition("The following seL4 X64 platforms")[0], re.M)
    assert claims == ["C-level functional correctness, no fast path"]
    assert "- Floating point support: Yes" in published and "- Hypervisor/VT-x mode: No" in published
    hardware = {key: value for key, value in re.findall(r"^(\w+): (.+)$", text["pc99_hardware"], re.M)}
    assert {key: hardware[key] for key in ("arch", "platform", "virtualization", "iommu", "verification")} == {
        "arch": "x64", "platform": "PC99", "virtualization": "true", "iommu": "true", "verification": "[X64]",
    }
    assert "declare_platform(pc99 KernelPlatPC99 PLAT_PC99 KernelArchX86)" in text["kernel_config"]

    found = {}
    for label in ("spec_tests", "proof_tests"):
        tests = ET.fromstring(text[label]).iter("test")
        for test in tests:
            name = test.attrib["name"]
            if name in TESTS:
                assert name not in found and test.text.strip() == "make " + name
                found[name] = {"file": label, "command": test.text.strip(), "attributes": test.attrib}
    assert found.keys() == set(TESTS)
    parent = {}
    for label in ("spec_root", "proof_root"):
        for name, ancestor in re.findall(r'^session (\w+) in "[^"]+" = (\w+) \+', text[label], re.M):
            if name in TESTS:
                parent[name] = ancestor
    assert parent["Refine"] == "BaseRefine" and parent["BaseRefine"] == "AInvs"
    assert parent["CRefine"] == "CBaseRefine" and parent["CBaseRefine"] == "CSpec"

    concrete = hide_comments(text["c_refinement"])
    design = hide_comments(text["design_refinement"])
    active = {name: statement(concrete, name) for name in ("refinement2", "seL4_refinement", "true_refinement")}
    active["refinement"] = statement(design, "refinement")
    assert active["refinement"]["statement"] == r"ADT_H uop \<sqsubseteq> ADT_A uop"
    assert active["refinement2"]["statement"] == r"ADT_C uop \<sqsubseteq> ADT_H uop"
    assert active["seL4_refinement"]["statement"] == r"ADT_C uop \<sqsubseteq> ADT_A uop"
    assert active["true_refinement"]["statement"] == (
        r"kernel_global.ADT_C symbol_table x64KSKernelVSpace_C uop \<sqsubseteq> ADT_H uop"
    )
    excluded = ("fp_refinement", "seL4_fastpath_refinement", "true_fp_refinement")
    commented = {name: statement(text["c_refinement"], name) for name in excluded}
    assert all(not re.search(rf"^theorem {name}:", concrete, re.M) for name in excluded)
    print(json.dumps({
        "release": "seL4 17.0.0", "release_manifest_projects": pins, "resolved_isabelle_commit": ISABELLE,
        "coverage": "pinned upstream source and documentation audit; no proof replay",
        "scoped_verified_properties": claims, "pc99_metadata": hardware,
        "upstream_test_targets": found, "session_parents": parent,
        "active_source_statements": active, "commented_fastpath_statements": commented,
        "sources": {name: fields[1] for name, fields in files.items()},
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
