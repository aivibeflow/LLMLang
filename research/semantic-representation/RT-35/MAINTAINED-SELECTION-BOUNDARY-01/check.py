"""Read the ordinary pinned Toolchain's discovery and publication interface."""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

SOURCE_FILES=("lib.rs","main.rs","parameter_discovery.rs","changes.rs","native.rs")
SOURCE_ROOT="draft/src/server"
HELPER="draft/build/server/tests/mcp_e2e.py"

def git(root,*args):
    return subprocess.check_output(["git","-C",str(root),*args],timeout=90)

def sha(path):
    with path.open("rb") as stream:
        return file_digest(stream,"sha256").hexdigest()

def static(root, protocol):
    main=protocol["commits"]["main"]
    research=protocol["commits"]["research"]
    assert git(root,"rev-parse","HEAD").decode().strip()==research
    assert not git(root,"status","--porcelain","--untracked-files=no")
    paths=(*[f"{SOURCE_ROOT}/{k}" for k in SOURCE_FILES],"draft/build/server/Cargo.toml",
           "draft/build/server/Cargo.lock","draft/build/server/mcp_client.py",HELPER)
    files={}
    for name in paths:
        a=git(root,"show",f"{main}:{name}")
        b=git(root,"show",f"{research}:{name}")
        assert a==b==(root/name).read_bytes(), name
        files[name]={"sha256":sha256(a).hexdigest(),"bytes":len(a)}
    # Independently enumerate real dispatch match arms, not the main.rs tool list.
    lib=(root/SOURCE_ROOT/"lib.rs").read_text()
    start=lib.index("    pub fn call(&mut self, tool:")
    end=lib.index("    fn workspace(&self,",start)
    dispatched=re.findall(r'^\s*"([a-z_]+)" =>',lib[start:end],re.M)
    assert len(dispatched)==len(set(dispatched))
    tools=(root/SOURCE_ROOT/"main.rs").read_text()
    start=tools.index("fn operation_schema()")
    end=tools.index("fn change_set_schema()",start)
    op_names=re.findall(r'\b(?:operation|put)\(\s*"([a-z_]+)"',tools[start:end])
    assert len(op_names)==len(set(op_names)) and "bind" in op_names
    discovery=(root/SOURCE_ROOT/"parameter_discovery.rs").read_text()
    assert "fn find_functions_by_parameter_types(&self," in discovery
    assert "workspace.revision != *expected_revision" in discovery
    assert "binding.select(target," in discovery and "AmbiguousBinding\") => continue" in discovery
    assert "changes::apply(" not in discovery
    writer=(root/SOURCE_ROOT/"changes.rs").read_text()
    for line in ("Operation::Bind {", "locals.resolve(&implementation, Table::Functions)?",
                 'prior.map(|pair| &pair.1),', 'expected_implementation.as_ref(),'):
        assert line in writer,line
    begin=lib.index("    fn commit(&mut self, args: RevisionInput)")
    end=lib.index("commit_workspace/record verification history",begin)
    assert all(x in lib[begin:end] for x in ("self.checked_workspace(&args)?", "self.verify_revision(&args)"))
    return {"pins":files,"dispatch":sorted(dispatched),"operation_declarations":sorted(op_names)}

def sample(root, executable, protocol):
    sys.path.insert(0,str(root/HELPER.rsplit("/",1)[0]))
    from mcp_e2e import server, shutdown_suite_daemons
    with TemporaryDirectory(prefix="rt35-selection-interface-") as directory:
        try:
            with server(executable,Path(directory)) as c:
                listing=c.request("tools/list")
                with_name={t["name"]:t for t in listing["tools"]}
                assert len(with_name)==len(listing["tools"])
                new=c.call("create_package",{"name":"rt35_boundary_control",
                                             "language_version":"2.5.8.1.1"})
                key={"workspace_id":new["workspace_id"]}
                scope={**key,"expected_revision":new["revision"]}
                b=c.call("inspect_workspace",key)
                initial=c.call("inspect_spg",key)
                result=c.call("find_functions_by_parameter_types",
                              {"scope":scope,"parameters":[],"target":"linux-x86_64"})
                a=c.call("inspect_workspace",key)
                final=c.call("inspect_spg",key)
                assert a==b and initial==final, "discovery mutated visible state"
                assert result=={"matches":[]}, result
                return {"pre_revision":b["revision"],"post_revision":a["revision"],
                        "empty_discovery":result,"spg_unchanged":True,
                        "workspace_unchanged":True,"tool_definitions":listing["tools"]}
        finally:
            shutdown_suite_daemons()

def inspect(observed, source):
    tools={x["name"]:x for x in observed["tool_definitions"]}
    assert sorted(tools)==source["dispatch"]
    by_name=lambda n:tools[n]["inputSchema"]
    d=by_name("find_functions_by_parameter_types")
    assert set(d["properties"])=={"scope","parameters","target","limit","cursor"}
    assert tools["find_functions_by_parameter_types"]["annotations"]["readOnlyHint"] is True
    assert tools["find_functions_by_parameter_types"]["outputSchema"]["required"]==["matches"]
    a=by_name("apply_change_set")
    assert set(a["properties"])=={"workspace_id","expected_revision","idempotency_key","operations"}
    ops=a["properties"]["operations"]["items"]["oneOf"]
    by_op={op["properties"]["op"]["const"]:op for op in ops}
    assert sorted(by_op)==source["operation_declarations"] and len(by_op)==len(ops)
    b=by_op["bind"]
    assert set(b["required"])=={"op","interface","implementation","expected_implementation"}
    assert set(b["properties"])==set(b["required"])|{"arch","os"}
    c=by_name("commit_workspace")
    assert set(c["properties"])=={"workspace_id","expected_revision","run_process_cases"}
    assert observed["pre_revision"]==observed["post_revision"]==0
    return {"discovery_properties":sorted(d["properties"]),"binding_requires":sorted(b["required"]),
            "commit_properties":sorted(c["properties"]),"catalog_agrees_with_dispatch":True}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    for k in ("checkout","executable","protocol"):
        p.add_argument(k,type=Path)
    a=p.parse_args()
    protocol=json.loads(a.protocol.read_bytes())
    pinned=static(a.checkout,protocol)
    first=sample(a.checkout,a.executable.resolve(),protocol)
    second=sample(a.checkout,a.executable.resolve(),protocol)
    assert first==second, "fresh in-memory sessions differed"
    report={"commits":protocol["commits"],"daemon_sha256":sha(a.executable),
            "source":pinned,"fresh_identical_sessions":2,"observed":first,
            "reconciliation":inspect(first,pinned)}
    print(json.dumps(report,indent=2,sort_keys=True))
