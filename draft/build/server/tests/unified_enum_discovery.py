"""Exercise nominal File and SeekFrom lookup on the existing reviewed Linux providers."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_parameter_discovery import named, exact, query, TOOL, TARGET, create, apply, scope
from active_linux_file_seek_e2e import SEEK_FROM, SEEK, IO_ERROR
from unified_duplicates_e2e import session
from unified_stdlib_byte_sequence_e2e import clean_git_package

sys.path.insert(0,str(Path(__file__).resolve().parents[4]/"tools"/"bootstrap"))
import regenerate_linux_io as providers


def observe(c,version,implementation):
    selected = dict(package_name="stdlib")
    tables = c.call("inspect_spg",dict(selected,mode="raw"))["tables"]
    file, = [k for k,v in tables["structures"].items() if v["canonicalDeclaration"]["name"] == "stdlib.File"]
    loan = named("stdlib.File","exclusive")
    origin = named("stdlib.SeekFrom","value")
    page = query(c,selected,[origin,loan])
    assert query(c,selected,[origin,loan],runtime_profile="auto")["matches"] == []
    descriptor = exact({"struct_impl_hash":file})
    assert query(c,selected,[descriptor,exact({"constant_hash":SEEK_FROM})]) == page
    assert query(c,selected,[descriptor,exact({"constant_hash":IO_ERROR})])["matches"] == []
    assert query(c,selected,[origin,dict(loan,passing="shared")])["matches"] == []
    assert query(c,selected,[descriptor,origin],target=None)["matches"] == []
    assert query(c,selected,[descriptor,origin],target="linux-aarch64")["matches"] == []
    c.call(TOOL,dict(scope=selected,parameters=[loan,origin]),succeeds=False)
    public, = [r for r in page["matches"] if "interface_name" in r]
    assert public["impl_hash"] == implementation and public["interface_name"] == SEEK
    assert public["binding_target"] == TARGET and public["binding_version"] == version
    assert public["version_hash"] == version
    interface = tables["interfaces"][public["interface_hash"]]
    assert interface["publicContractHash"] == public["contract_hash"]
    sig = public["function_signature_content"]
    assert sig.index(file) < sig.index(SEEK_FROM) < sig.index(IO_ERROR)
    assert c.call("inspect_spg",dict(selected,mode="raw"))["tables"] == tables
    # The importing workspace sees just the direct public interface.
    ws = apply(c,create(c,"seek_reader"),"pin",[dict(op="put_import",library="stdlib",
                                                   type="native_package",version=version)])
    assert query(c,scope(ws),[loan,origin]) == {"matches":[public]}
    assert query(c,scope(ws),[exact({"constant_hash":SEEK_FROM}),descriptor]) == {"matches":[public]}
    return page


def run(server,work):
    review = json.loads(providers.REVIEW.read_bytes())
    seek = json.loads(providers.LSEEK_REVIEW.read_bytes())
    with session(server,work/"author",shutdown_timeout=60) as c:
        builtin = providers.author_builtin(c,review["descriptor_catalog"])
        syscalls,_ = providers.author_syscalls(c,builtin,review,seek)
        providers.author_stdio(c,syscalls,review)
        stdlib,impl,_ = providers.author_file_seek(c,seek)
        version = stdlib["version_hash"]
        print("checked conditional seek",version,impl)
        expected = observe(c,version,impl)
        paths = [clean_git_package(work/pkg["package_name"],pkg) for pkg in (builtin,syscalls,stdlib)]
    for store in ("file","sqlite"):
        with session(server,work/store,store,shutdown_timeout=60) as c:
            for path in paths:
                c.call("import_package",dict(path=str(path)))
            assert observe(c,version,impl) == expected
            print(store,"named and exact enum discovery passed")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(),Path(tmp))
