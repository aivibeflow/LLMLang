"""Classify the 17 labeled selections independently of unified profile projections."""
from collections import Counter
import json
from pathlib import Path
import re

DRAFT = Path(__file__).resolve().parents[3]


def inventory():
    # The three bootstrap products have their own replacement ledgers.
    roots = sorted((DRAFT / "examples").glob("[0-9]*/functions.json"))
    roots += [DRAFT / "packages" / p / "functions.json"
              for p in ("builtin", "darwin_io", "libc", "libm", "linux_net", "stdlib", "syscalls")]
    assert len(roots) == 17
    counts = Counter()
    for path in roots:
        def table(name):
            return json.loads((path.parent / f"{name}.json").read_bytes())

        signatures = {r["functionSignatureHash"]: r["functionSignatureContent"]
                      for r in table("function_signatures")}
        interfaces = {r["interfaceHash"]: r["name"] for r in table("interfaces")}
        bindings = table("bindings")
        for row in table("functions"):
            text = signatures[row["functionSignatureHash"]]
            if '"result"' in text:
                kind = "io"
            elif text.startswith("<") and "Option<" in text:
                kind = "generic"
            elif text == "(bytes: ByteSlice, needle: U8) -> Option<Usize>":
                kind = "search"
            elif re.fullmatch(r"\(value: F80\) -> Option<[IU](?:8|16|32|64)>", text):
                kind = "integral"
            else:
                assert not any(t in text for t in ('"constant_hash"', 'Enum<', 'Result<', 'Option<')), text
                counts["other"] += 1
                continue
            names = sorted({interfaces[b["interfaceHash"]] for b in bindings if b["implHash"] == row["implHash"]})
            assert names, row["implHash"]
            counts[kind] += 1
            yield dict(selection=str(path.parent.relative_to(DRAFT)), names=names, kind=kind,
                       implementation=row["implHash"], signature=text, contract=row["providedContractHash"])
    assert counts == dict(io=20, generic=8, search=1, integral=8, other=565), counts


if __name__ == "__main__":
    print(json.dumps(list(inventory()), indent=2, sort_keys=True))
