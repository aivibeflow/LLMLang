"""Check generation recovery independently from proof admission on Linux."""
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import apply
from unified_duplicates_e2e import create, session
from verification_cache_scale import operations


def test(binary, root):
    state = root / "state"
    journal = root / "events"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)

    def verify(client, batches, generated):
        journal.write_text("")
        result = client.call("verify_workspace", scope(edit))
        assert result["report"]["ok"]
        stats = result["cache_stats"]
        steps = [json.loads(line)["step"] for line in journal.read_text().splitlines()]
        assert steps.count("Boogie and Z3") == stats["boogie_batches_started"] == batches, stats
        assert steps.count("Boogie function obligations") == generated, stats
        return result["report"]["report"]["boogie_source_sha256"], stats

    with session(binary, state, "sqlite") as client:
        edit = apply(client, create(client, "cache"), "install", *operations("cache", 0, 1, 1))
        identities = edit["identities"]
        original, cold = verify(client, 1, 1)
        assert cold["generation_disk"]["misses"] > 0
    with session(binary, state, "sqlite") as client:
        source, warm = verify(client, 0, 0)
        assert source == original and warm["generation_disk"]["hits"] > 0
    for slot in (state / "generation-cache").iterdir():
        slot.write_bytes(b"damaged")
    with session(binary, state, "sqlite") as client:
        source, recovered = verify(client, 0, 1)
        assert source == original and recovered["generation_disk"]["hits"] == 0

    # Same code and input, different generator image. Linux ignores an ELF trailer.
    changed = root / "changed-server"
    shutil.copy2(binary, changed)
    with changed.open("ab") as stream:
        stream.write(b"changed renderer identity")
    with session(changed, state, "sqlite") as client:
        source, refreshed = verify(client, 1, 1)
        assert source == original and refreshed["generation_disk"]["hits"] == 0
        assert client.call("commit_workspace", scope(edit))["cache_stats"]["boogie_batches_started"] == 0

        # A live replacement must clear the in-memory graph and plan caches
        # without disconnecting the disk cache for subsequent requests.
        opened = client.call("open_workspace", {"package_name": "cache"})
        edit = apply(client, opened, "replace",
                     dict(op="put_function", id="replacement", signature="() -> I32",
                          canonical_body="{ return 42i32; }", provided_contract=identities["bound"]),
                     dict(op="bind", interface=identities["a0"], implementation=local("replacement"),
                          expected_implementation=identities["f0"]))
        changed_source, replacement = verify(client, 1, 1)
        assert changed_source != original and replacement["verdicts"] == {"hits": 1, "misses": 1}
        client.call("commit_workspace", scope(edit))
        edit = client.call("open_workspace", {"package_name": "cache"})
        source, recovered = verify(client, 0, 0)
        assert source == changed_source and recovered["generation_disk"]["hits"] >= 2


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        test(Path(sys.argv[1]).resolve(), Path(directory))
