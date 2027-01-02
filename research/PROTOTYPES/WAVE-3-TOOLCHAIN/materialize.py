"""Export the recorded wave head into a new directory without switching branches."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PREFIX = HERE.relative_to(ROOT).as_posix() + "/"
TREE = "806388ede7335b642038a7b35ed01905fc155a2e"


def export(destination):
    target = destination.resolve()
    if target.is_relative_to(ROOT) or target.exists():
        raise ValueError("choose a new directory outside this checkout")
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ, GIT_INDEX_FILE=str(Path(tmp) / "index"))

        def git(*args, data=None):
            return subprocess.run(["git", *args], input=data, cwd=ROOT, env=env,
                                  check=True, stdout=subprocess.PIPE).stdout

        head = git("rev-parse", "HEAD").decode().strip()
        manifest = json.loads(git("show", head + ":" + PREFIX + "sources.json"))
        git("read-tree", manifest["base"])
        records = git("ls-tree", "-rz", head, "--", "RESEARCH.md", "research")
        entries = [row for row in records.split(b"\0")
                   if row and not row.split(b"\t", 1)[1].startswith(PREFIX.encode())]
        # The live plan now includes prospective guidance added after the wave.
        plans = json.loads(git("show", head + ":tools/journal/plans.json"))
        plan = plans["pending"]["PLAN.md"]
        spec = head + ":tools/journal/retained/" + plan
        if hashlib.sha256(git("show", spec)).hexdigest() != plan:
            raise ValueError("historical PLAN.md digest mismatch")
        entries.append(b"100644 blob " + git("rev-parse", spec).strip() + b"\tPLAN.md")
        for path, digest in manifest["sources"].items():
            spec = head + ":" + PREFIX + path + ".source"
            if hashlib.sha256(git("show", spec)).hexdigest() != digest:
                raise ValueError(path)
            oid = git("rev-parse", spec).strip()
            entries.append(b"100644 blob " + oid + b"\t" + path.encode())
        for digest in manifest["versions"]:
            raw = git("show", head + ":" + PREFIX + "versions/" + digest)
            if hashlib.sha256(raw).hexdigest() != digest:
                raise ValueError(digest)
        git("update-index", "-z", "--index-info", data=b"\0".join(entries) + b"\0")
        tree = git("write-tree").decode().strip()
        if tree != TREE or tree != manifest["tree"]:
            raise ValueError("reconstructed tree differs from the recorded wave")
        target.mkdir()
        git("checkout-index", "--all", "--prefix=" + str(target) + "/")
        print(tree, target)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    export(parser.parse_args().destination)
