"""Mutate private toolchain copies between independent checks, never the host installation."""
import json
import os
from pathlib import Path
import shlex
import shutil
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parent.parent/"reachable-1fdbc716"))
import run as r


def check(binary, root):
    tool = Path(os.environ["BOOGIE"]).resolve()
    clone = root/"tools"
    shutil.copytree(tool.parent/".store"/"boogie",clone/".store"/"boogie")
    boogie = clone/tool.name
    shutil.copy2(tool,boogie)
    config, = clone.rglob("BoogieDriver.runtimeconfig.json")
    journal = root/"journal"
    journal.touch()
    trigger = root/"change"
    z3 = root/"z3"
    # Make exactly one harmless config edit on demand after the first
    # Boogie version observation, before the next provider is checked.
    z3.write_text(f"""#!/bin/sh
if [ "$1" = --version ] && [ -e {shlex.quote(str(trigger))} ]; then
    mv {shlex.quote(str(trigger))} {shlex.quote(str(trigger))}.done
    echo ' ' >> {shlex.quote(str(config))}
fi
exec {shlex.quote(os.environ['Z3'])} "$@"
""")
    z3.chmod(0o700)
    with patch.dict(os.environ,BOOGIE=str(boogie),Z3=str(z3),LLMLANG_TIMING_JOURNAL=str(journal)), \
            r.session(binary,root/"state") as c:
        provider = r.providers(c,2)
        version = c.call("commit_workspace",r.scope(provider))["version_hash"]
        w = r.consumer(c,3,version)

        def verify(expected,ok=True):
            journal.write_bytes(b"")
            result = c.call("verify_workspace",r.scope(w))
            assert result["report"]["ok"] == ok
            events = [json.loads(line)["step"] for line in journal.read_text().splitlines()]
            assert events.count("Boogie version") == expected, events
            return result["cache_stats"]["verdicts"]

        verify(1)
        assert verify(1) == {"hits":4,"misses":0}
        receipts = [p for p in (root/"state/proof-cache").iterdir() if len(p.name)==64 and p.is_file()]
        assert len(receipts)==4
        for path in receipts:
            path.write_bytes(b"corrupt")
        assert verify(1) == {"misses":4,"hits":0}
        trigger.touch()
        assert verify(2)["misses"] == 4
        assert trigger.with_suffix(".done").exists()
        assert verify(1)["hits"] == 4
        # Change the image without changing its version string. The new
        # launcher should still run, but it is ineligible for sharing.
        with boogie.open("ab") as f:
            f.write(b"\0")
        assert verify(3)["misses"] == 4
        assert verify(3)["hits"] == 4
        boogie.write_bytes(b"#!/bin/sh\nexit 1\n")
        verify(2,False)
        shutil.copy2(tool,boogie)
        assert verify(1)["hits"] == 4
        config.write_text("invalid json")
        verify(2,False)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        check(Path(sys.argv[1]).resolve(),Path(tmp))
    print("Managed config drift, launcher substitution, probe failure and restoration passed")
