"""Derive the pending entries from published typed providers, never approve them."""
from libm_instruction_review import FORMS, HALF, CAPS, check_path, context, require, sha
from pathlib import Path
import json
import re


REGISTRY = Path(__file__).resolve().parents[3] / "src/server/primitive_contracts/instruction_proposals.json"


def proposals(tables):
    ctx = context()
    records = {}
    for binding in tables["bindings"].values():
        i = tables["interfaces"][binding["interfaceHash"]]
        name = i["name"].removeprefix("builtin.")
        pin = binding["implHash"]
        row = tables["functions"][pin]
        source = row["canonicalBody"]
        if "asm_" not in source or name == "sqrtf16":
            continue
        require(i["name"] == "builtin." + name and row["providedContractHash"] == i["publicContractHash"], "provider")
        require(all(row[k] == binding[k] == v for k,v in ctx["target"].items()), "target")
        ast = row["semanticBody"]["body"]
        features = re.findall(r'cpu_supports\("([^"]+)"\)', source)
        feature, = features or ["sse2"]
        forms = re.findall(r'(asm_\w+)\("([^"]+)"',source)
        if name.startswith("simd_"):
            short = name[5:]
            op, result = FORMS[short]
            paths = [check_path(ast, short, True)]
            if features:
                paths.append(check_path(ast, short, False))
            for path in paths:
                path.pop("proofs")
        else:
            (kind, form), = forms
            require(kind == "asm_xmm_f16c" and feature == "f16c", "F16C scope")
            result = HALF[form]
            paths = ["guarded floating source proof with individual assembly and CPU assumptions"]
        callees = sorted({c["calleeImplHash"] for c in tables["verification_obligations"].values()
                          if c["kind"]=="call_compatibility" and c["callerImplHash"]==pin})
        records[pin] = dict(interface=i["name"], interface_hash=i["interfaceHash"],
            body=row["bodyHash"], signature=row["functionSignatureHash"], contract=i["publicContractHash"],
            operands=ast["parameters"], result_type=ast["result"], forms=forms, feature=feature,
            capability=CAPS[feature], outcome=result, paths=paths, callees=callees,
            boundaries=sorted(["register_asm"] + (["cpu_supports"] if features else [])))
    require(len(records)==13 and sum(len(r["boundaries"]) for r in records.values())==21, "inventory")
    return dict(schema="llmlang-pending-instruction-models/v1", language=ctx["language"],
        component_registry=ctx["component_registry"], runtime=ctx["runtime"], target=ctx["target"],
        model_sha256=sha(Path(__file__).with_name("libm_instruction_model.py").read_bytes()),
        frame="normal return, no caller memory writes, register output, private cache and scratch, restore MXCSR",
        providers=records)
