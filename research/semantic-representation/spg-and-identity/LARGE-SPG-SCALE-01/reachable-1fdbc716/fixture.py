"""Generate the fixed 100-row named scalar package for the retention control."""
from run import providers, scope, session
from pathlib import Path
import sys

with session(Path(sys.argv[1]).resolve(),Path(sys.argv[2])) as client:
    w = providers(client,100)
    publication = client.call("commit_workspace",scope(w))
    print(publication["package_path"])
