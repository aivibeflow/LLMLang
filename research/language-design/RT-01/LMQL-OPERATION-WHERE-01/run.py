"""Check LMQL intermediate operation constraints with an offline finite random model."""

import asyncio
import atexit
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from tempfile import mkdtemp
import shutil
from unittest.mock import patch

import lmql
import lmql.runtime.caching
import tiktoken
import tiktoken.registry

ALL_OPERATIONS = ("replace_body", "pin_provider", "update_contract", "delete_row")
CONTEXTS = {
    "scalar": ("replace_body",),
    "binding": ("pin_provider",),
    "mixed": ("replace_body", "pin_provider"),
}
SEEDS = tuple(range(24))


def tokenizer_fixture():
    """Use a reproducible byte vocabulary that fits LMQL's built-in random backend."""
    bytes_by_id = [bytes([n]) for n in range(256)]
    bytes_by_id.extend(chr(n).encode() for n in range(0x1000, 0xD800))
    bytes_by_id.extend(chr(n).encode() for n in range(0xE000, 0xE800))
    tokens = bytes_by_id[:50256]
    assert len(tokens) == len(set(tokens)) == 50256
    encoding = tiktoken.Encoding(
        name="llmlang-fixture", pat_str=r"[\s\S]", mergeable_ranks={s: n for n, s in enumerate(tokens)},
        special_tokens={"<|endoftext|>": 50256},
    )
    assert encoding.encode("replace_body") == list(b"replace_body")
    digest = sha256(b"".join(len(data).to_bytes(2, "big") + data for data in tokens)).hexdigest()
    return encoding, digest


def allowed(context, operation):
    """Independently check exact operation membership for the public task fixture."""
    accepts_scalar = context in ("scalar", "mixed") and operation == "replace_body"
    accepts_binding = context in ("binding", "mixed") and operation == "pin_provider"
    return accepts_scalar or accepts_binding


def query(context, candidates):
    """Build one actual LMQL query with an intermediate finite operation constraint."""
    return ('"Propose an edit for ' + context + ': [OP]" where OP in ' + json.dumps(list(candidates))
            + '\n" with revision [REV]" where REV in ["r0", "r1"]\nreturn [OP, REV]')


async def replay():
    """Run equal attempt budgets using a broad, exact and deliberately narrow constraint."""
    outcomes = []
    for context, admitted in CONTEXTS.items():
        arms = {
            "validate_completed": ALL_OPERATIONS,
            "exact_where": admitted,
            "overrestricted_where": admitted[:1],
        }
        for seed in SEEDS:
            choices = {}
            for route, candidates in arms.items():
                source = query(context, candidates)
                compiled = await lmql.run(source, model=lmql.model("random", seed=seed))
                operation, revision = compiled
                assert operation in candidates and revision in ("r0", "r1"), (route, compiled)
                choices[route] = {
                    "reply": {"operation": operation, "revision": revision},
                    "reader_accepts_operation": allowed(context, operation),
                    "excluded_valid_choices": sorted(x for x in ALL_OPERATIONS if allowed(context, x) and x not in candidates),
                }
            outcomes.append({"context": context, "seed": seed, "routes": choices})
    return outcomes


def main():
    """Execute native LMQL constraints after substituting only the test tokenizer."""
    encoding, digest = tokenizer_fixture()
    scratch = Path(mkdtemp(prefix="llmlang-lmql-cache-"))
    atexit.register(shutil.rmtree, scratch, ignore_errors=True)
    lmql.runtime.caching.CACHE_DIR = scratch
    (scratch / "cache-version").write_text(str(lmql.runtime.caching.CACHE_VERSION))
    with patch.dict(tiktoken.registry.ENCODINGS, {"gpt2": encoding}):
        observations = asyncio.run(replay())
    summary = {}
    for context in CONTEXTS:
        counts = {}
        for outcome in observations:
            if outcome["context"] == context:
                for route, value in outcome["routes"].items():
                    role = counts.setdefault(route, Counter())
                    role["valid" if value["reader_accepts_operation"] else "invalid"] += 1
                    role[f"chosen_{value['reply']['operation']}"] += 1
        summary[context] = counts
    assert all(row["routes"]["exact_where"]["reader_accepts_operation"] for row in observations)
    assert all(not row["routes"]["exact_where"]["excluded_valid_choices"] for row in observations)
    print(json.dumps({"python": platform.python_version(), "packages": {
        name: version(name) for name in ("lmql", "tiktoken", "numpy")
    }, "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "vocabulary_sha256": digest, "eos_id": 50256, "contexts": CONTEXTS, "seeds": SEEDS,
        "summary": summary, "observations": observations}, indent=2))


if __name__ == "__main__":
    main()
