"""Prepare the isolated upstream sources from exact manifest revisions. Requires Lean 4.34 in PATH."""
import json
from pathlib import Path
import subprocess
import sys
from inventory import inventory
from families import LOGOS


def checkout(path,url,revision):
    path.mkdir(parents=True)
    def git(*args):
        subprocess.run(["git",*args],cwd=path,check=True)
    git("init","-q")
    git("remote","add","origin",url)
    git("fetch","--depth=1","origin",revision)
    git("checkout","--detach","FETCH_HEAD")


if __name__=="__main__":
    assert __debug__
    root = Path(sys.argv[1]).resolve()
    checkout(root,"https://github.com/cvc5/logos",LOGOS)
    verification = root/"verification"
    for dep in json.loads((verification/"lake-manifest.json").read_bytes())["packages"]:
        if dep["type"]=="git":
            checkout(verification/".lake/packages"/dep["name"],dep["url"],dep["rev"])
    print(json.dumps(inventory(root),indent=2,sort_keys=True))
