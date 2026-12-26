"""Replay a maintained same-version stdlib repin and a frozen hosted caller over HTTP MCP."""

from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
from shutil import copytree
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_dependency_e2e import HELLO, author_hello
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from unified_cycle_e2e import apply, publish, scope, verify
from unified_framing_dispatch_e2e import graph_session

PROFILES = Path(__file__).resolve().parents[3] / "packages/profiles"
FRAMING = PROFILES / "linux-framing"
DESCRIPTORS = PROFILES / "linux-descriptors"
REPLACEMENT = PROFILES / "linux-descriptor-bootstrap"

STD = "8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918"
BASE = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc"
OLD = "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d"
NEW = "d314db903912958e9b19e98dc370d886a0fa6dab5123d2788029ccd971e772e1"

def graph(report):
    return report["publication_projection"]["build_closures"]["targets"]["x86_64-linux"]["capability_graph"]


def check(raw, provider, report, pin):
    assert raw['version_hash'] == STD and raw['imports'] == {'builtin:native_package': BASE, 'syscalls:native_package': pin}
    assert provider['version_hash'] == pin and provider['imports'] == {'builtin:native_package': BASE}
    t = raw['tables']
    p = provider['tables']
    g = graph(report)['inventory']
    expected = {}
    for caller, f in t['functions'].items():
        for ref in f.get('packageReferences', []):
            if ref['package_slot'] != 'syscalls':
                continue
            api = ref['required_interface_hash']
            sig = ref['function_signature_hash']
            contract = ref['required_contract_hash']
            assert p['interfaces'][api] == t['interfaces'][api] == dict(name=ref['qualified_interface'], interfaceHash=api, functionSignatureHash=sig, publicContractHash=contract)
            assert p['function_signatures'][sig] == t['function_signatures'][sig]
            b, = [b for b in p['bindings'].values() if b['interfaceHash'] == api and b['versionHash'] == pin and (b['arch'], b['os']) == ('x86_64', 'linux')]
            impl = b['implHash']
            body = p['functions'][impl]
            assert (body['functionSignatureHash'], body['providedContractHash']) == (sig, contract)
            assert dict(caller=caller, callee=impl, required_contract_hash=contract) in raw['call_graph']['edges']
            expected[caller, api] = [caller, ref, impl]
    assert len(expected) == 11 and len({caller for caller, api in expected}) == 9
    actual = [(caller, ref['required_interface_hash'], impl) for owner, caller, ref, impl in g['requirements']
              if owner == 'stdlib' and ref['package_slot'] == 'syscalls']
    assert sorted(actual) == sorted((*key, impl) for key, (_, _, impl) in expected.items())
    for caller, ref, i in expected.values():
        assert ['stdlib', caller, ref, i] in g['requirements'] and [[caller, ref], i] in g['links']
    upgrade = report['dependency_upgrade']
    assert upgrade['ok'] and not upgrade['failures']
    assert upgrade['providers']['syscalls'] == dict(version_hash=pin, imports=provider['imports'])
    proven = set()
    for row in upgrade['checks']:
        if row['package_slot'] != 'syscalls':
            continue
        k = row['caller_impl_hash'], row['required_interface_hash']
        _, ref, i = expected[k]
        assert row['status'] == 'VERIFIED' and row['candidate_version'] == pin and row['candidate_imports'] == provider['imports']
        assert row['caller_package'] == 'stdlib' and row['impl_hash'] == i and all(row[key] == v for key, v in ref.items())
        assert row['candidate_interface_hash'] == k[1] and row['candidate_function_signature_hash'] == ref['function_signature_hash']
        assert row['candidate_contract_hash'] == row['provided_contract_hash'] == ref['required_contract_hash']
        proven.add(k)
    (dispose, cleanup), = report['report']['report']['file_cleanup'].items()
    ref = cleanup['required_release']
    key = dispose, ref['required_interface_hash']
    assert expected.keys()-proven == {key}
    _, req, impl = expected[key]
    assert ref == req and cleanup['retained_import'] == dict(library='syscalls', type='native_package', version=pin)
    release = cleanup['provider']['release']
    assert release['binding']['interface'] == dict(interface_hash=key[1], name='syscalls.close', required_contract_hash=req['required_contract_hash'], version_hash=pin)
    assert release['callee_impl_hash'] == impl
    proof = cleanup['provider']['call_compatibility']
    assert proof['status'] == 'CHECKED_CONDITIONAL'
    row = t['verification_obligations'][proof['obligation_hash']]
    assert row['callerImplHash'] == dispose and row['calleeImplHash'] == impl and row['callerRequiredContractHash'] == ref['required_contract_hash']
    return expected


def hello(report, inputs, stdlib):
    g = graph(report)
    assert report['report']['ok'] and g['digest'] == inputs['capability_graph_digest']
    assert inputs['imports'] == {'stdlib:native_package':STD}
    assert next(x for x in inputs['resolved_dependencies'] if x['library'] == 'stdlib')['imports'] == stdlib['imports']
    inv = g['inventory']
    (owner, caller, ref, dispose), = [r for r in inv['requirements'] if r[2]['qualified_interface'] == 'stdlib.File.dispose']
    assert owner == HELLO and caller is None
    assert not any(call == ref for (_, call), _ in inv['links'])
    api = stdlib['tables']['interfaces'][ref['required_interface_hash']]
    assert api['functionSignatureHash'] == ref['function_signature_hash'] and api['publicContractHash'] == ref['required_contract_hash']
    assert any(b['implHash'] == dispose and b['interfaceHash'] == api['interfaceHash'] and b['versionHash'] == STD for b in stdlib['tables']['bindings'].values())
    (pkg, body, release, close), = [r for r in inv['requirements'] if r[2]['qualified_interface'] == 'syscalls.close']
    assert pkg == 'stdlib' and body == dispose and [[body, release], close] in inv['links']
    return dispose, close

def replay(binary, root, store):
    def session(name):
        return graph_session(binary, root / name, store)

    def restore(source, prior=None):
        request = {"path": str(source)}
        if prior:
            request["expected_current"] = {k: prior[k] for k in ("version_hash", "imports")}
        return c.call("import_package", request)

    def inspect(source):
        raw = c.call("inspect_spg", {"package_name": source.name, "mode": "raw"})
        check_source_identities(raw["tables"], raw["manifest"], archived_function_rows(source))
        return raw

    def open_package(name):
        return c.call("open_workspace", {"package_name": name})

    def switch(prior):
        provider = restore(DESCRIPTORS / "syscalls", prior)
        assert provider["version_hash"] == NEW
        return apply(c, open_package("stdlib"), "repin", dict(
            op="put_import", type="native_package", library="syscalls", version=NEW))

    def build(name, **args):
        request = {"package_name": name, "target": "linux-x86_64", **args}
        return c.call("build_package", request)["build_inputs"]

    def consumer(lib):
        report = c.call("verify_workspace", {**scope(open_package(HELLO)), "run_process_cases": True})
        inputs = build(HELLO)
        return hello(report, inputs, lib), inputs

    # A frozen importer retains proof inputs. Nested replay must resolve
    # the candidate before comparing the stored caller obligations.
    with session("frozen") as c:
        restore(FRAMING / "builtin")
        prior = restore(FRAMING / "syscalls")
        std = restore(FRAMING / "stdlib")
        original = inspect(FRAMING / "stdlib")
        old_provider = inspect(FRAMING / "syscalls")
        before = verify(c, open_package("stdlib"))
        edges = check(original, old_provider, before, OLD)
        old_inputs = build("stdlib")
        assert graph(before)["digest"] == old_inputs["capability_graph_digest"]
        greeting, _, _ = author_hello(c, std)
        frozen = copytree(greeting["package_path"], root / "previous" / HELLO)
        selected, old_receipt = consumer(original)
        staged = switch(prior)
        failure = c.call("verify_workspace", scope(staged))
        assert not failure["report"]["ok"]
        reason = "hosted stdio entry differs from its exact stored obligations"
        assert reason in failure["report"]["message"], failure["report"]["message"]
        error = c.call("commit_workspace", scope(staged), succeeds=False)
        assert reason in error["message"], error["message"]
        active, = (p for p in c.call("inspect_spg", {})["packages"] if p["name"] == "stdlib")
        assert active["imports"] == original["imports"]

    with session("state") as c:
        restore(FRAMING / "builtin")
        prior = restore(FRAMING / "syscalls")
        restore(FRAMING / "stdlib")
        staged = switch(prior)
        provider = inspect(DESCRIPTORS / "syscalls")
        after = verify(c, staged)
        current = publish(c, staged)
        archive = copytree(current["package_path"], root / "saved" / "stdlib")
        updated = inspect(REPLACEMENT / "stdlib")
        assert check(updated, provider, after, NEW) == edges
        for table in ("functions", "bindings"):
            assert original["tables"][table] == updated["tables"][table]
        inputs = build("stdlib")
        assert graph(after)["digest"] == inputs["capability_graph_digest"] != graph(before)["digest"]
        error = c.call("import_package", {"path": str(frozen)}, succeeds=False)
        assert "call obligations disagree" in error["message"]
        author_hello(c, current)
        cleanup, receipt = consumer(updated)
        assert selected == cleanup and receipt["version_hash"] == old_receipt["version_hash"]
        assert receipt["capability_graph_digest"] != old_receipt["capability_graph_digest"]
        stale = c.call("build_package", dict(package_name=HELLO, target="linux-x86_64",
                       expected_build_inputs=old_receipt), succeeds=False)
        assert stale["code"] == "MissingDependency"

    with session("state") as c:
        assert inspect(REPLACEMENT / "stdlib") == updated
        assert consumer(updated) == (selected, receipt)

    with session("archive") as c:
        restore(FRAMING / "builtin")
        missing = c.call("import_package", {"path": str(archive)}, succeeds=False)
        assert missing["code"] == "MissingDependency"
        restore(DESCRIPTORS / "syscalls")
        restore(archive)
        assert inspect(archive) == updated
        assert build("stdlib", expected_build_inputs=inputs) == inputs
    return inputs, receipt


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve(strict=True)
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=2) as pool:
        runs = [pool.submit(replay, binary, Path(tmp) / store, store) for store in ("file", "sqlite")]
        assert runs[0].result() == runs[1].result()
