# Independent review of the restricted scalar compiler input

**Subject** `394682625ce1fce1fe0b76ecfe158d0bdfd90c67` only.
I checked the [restricted installation and input claim](../packages/bootstrap_rust_compiller/README.md#separately-verified-scalar-input)
for one trusted principal on Linux x86-64. This review makes no change
to the implementation, grants no authority and gives no release sign-off.

## Finding requiring a correction

**Successful MCP results violate their advertised output schema.**
The [server contract](../docs/server.md#L613-L622) directs clients to
validate structured success against `tools/list`. Both backends advertise
five required properties and `additionalProperties: false` in
[main.rs](../src/server/main.rs#L1205-L1211). The
[host](../src/server/verified_scalar.rs#L233-L244) returns those five
plus `cache_stats`. The [schema helper](../src/server/mcp_schema.rs#L408-L455)
adds error definitions only for this route. A conforming strict client
therefore rejects an otherwise successful generation. The existing
[harness](../build/server/tests/current_verified_scalar_e2e.py#L230-L246)
removes the counters before comparing receipts. This explains why the
positive comparisons can pass.

Add `("cache_stats", cache_stats_schema())` to this tool's required
output properties in main.rs, reusing the existing schema at lines
418–439. Keep extra properties forbidden and counters outside the unit
digest. Validate the complete cold and warm responses against the live
schema before removing counters in the test. Rebuild and reinstall the
pair once for the changed issuer, then repeat the two-store replay.
No compiler-owned declaration or input policy change is needed.

## Trace from committed program to returned bytes

| Question | Evidence at the reviewed commit | Limit |
| --- | --- | --- |
| What was selected? | [Dispatch](../src/server/lib.rs#L848-L849) is feature and target gated. [Request and admission](../src/server/verified_scalar.rs#L16-L102) reject unknown fields, other stages or targets, mismatched versions, imports, entries, unrelated nonempty tables and non-ensures rules. [Unique active lookup](../src/server/live_publication.rs#L75-L90) reads committed state. [Revision](../src/server/publication.rs#L1234-L1261), identity and [resolved call checks](../src/server/lib.rs#L2379-L2398) bind the selection and exact obligations. | Only 2–4 portable functions, each with one matching interface and public/provided contract. The local call uses the identical callee contract. No general package or startup route. |
| Which snapshot? | [Live readback](../src/server/lib.rs#L5499-L5512) compares the catalog key and [decoded program](../src/server/publication_storage.rs#L19-L34), including the manifest, tables, projection and binding version. The host uses the same in-memory program for verification and encoding and checks disk again after validating output. The snapshot covers stored run history. | Logical snapshot identity excludes physical encoding. These are observations at two points. The worker receives immutable bytes and never resolves a path. There is no claim of continuous disk exclusion. |
| Why is source evidence current? | [Host checks](../src/server/verified_scalar.rs#L81-L147) require a complete current backend report, one call, no primitive assumptions and no missing behavior. [Recorder](../src/server/verification_runs.rs#L610-L623) projects current results on a clone, including [body and refinement status](../src/server/verification_runs.rs#L61-L101) and [call status](../src/server/verification_runs.rs#L533-L593). Exact obligation map equality, 2n+1 distinct covered IDs, all current successes and one toolchain digest are required. | The extra historical test is existential per obligation ID. It does not require every old run or toolchain to match. Current verification supplies the authority. The unit includes the current query, registry and toolchain through the evidence digest. Trusted local cache hits are allowed. This scalar route exports no independently checkable compiler proof certificate. |
| What reaches the adapter? | [Encoding](../src/server/verified_scalar.rs#L148-L236) sorts by name and includes the semantic and presentation identities separately. [Unit decoding](../src/server/verified_scalar/unit.rs#L46-L148) checks the v2 profile, count, ordering, unique implementations, exact signature, named bytes and grammar. The one reversed call carries a [242-byte ticket](../src/server/bootstrap_package_entry.rs#L499-L517) with the selected leaf, contract, [ABI](../src/server/bootstrap_callable_abi.rs#L93-L118) and zero qualification. | The host verifies SPG semantics. The adapter checks framing, pin syntax, named digest and local consistency. It relies on the authenticated host for snapshot, semantic identity and proof authority. A caller's expected digest is an optional equality check only. |
| Which peers? | [Invocation](../src/server/verified_scalar.rs#L247-L299) hashes and executes the opened file, clears the environment and creates a fresh socket pair. The host checks credentials on the child's exact 32-byte challenge and the child's running image. [Receiver](../src/server/verified_scalar/channel.rs#L17-L96) checks parent PID and pinned executable around the challenge, creator credentials against actual sender, nonce, protocol, target, executing image and unit digest. Truncation and oversized packets fail. | Identity depends on Linux credentials, procfs, trusted installation and direct process lifetime during the exchange. The digest alone supplies no authentication. Stage label to path and digest assignment is operator configuration. The installed pair must be protected. There is no independent stage attestation or continuous parent monitoring. |
| When are bytes released? | The [adapter](../src/server/verified_scalar/adapter.rs) passes only the validated roster to the hosted callable entry. [Supervision and checking](../src/server/verified_scalar.rs#L301-L403) require both EOFs, empty stderr, success, UTF-8 and at most 65,536 stdout bytes. Ordered exact consumption checks each symbol, width, expression, checked subtraction, error propagation, call target and argument order through end of input. Failure kills and waits for the direct child. | Socket timeouts and the collection deadline are separate. No whole-operation time bound follows. Output comparison checks the expected byte grammar. The host, runtime, compiler and Rust translation remain trusted or unchecked. |

## Installation and replay

The [installer](../build/server/tests/current_verified_scalar_e2e.py#L24-L85)
checks the seed, runtime and owned source against the pinned
[35-member receipt](../build/server/tests/fixtures/compiler_selfbuild.json).
It changes the outer entry and links the host adapter once per stage.
This is a new installation. The original sealed executables do not
acquire the extra entry in place. The [post-installation tests](../build/server/tests/current_verified_scalar_e2e.py#L178-L206)
publish the input packages after freezing, check that the eight
implementation IDs are absent from the images and rehash both images
and issuer at the end. The per-input rustc steps build output oracles
only. There is no compiler rebuild or Stage 0 call on the MCP path.

## Observed evidence

The [catalog harness](../build/server/tests/current_compiler_catalog_e2e.py#L168-L249)
restored compiler `6efa9576f5f6ed87c30d1c502cf2dcfdd7236d65b305af57d66b31629b890704`
as unchecked. Stage 0 produced 814,451 bytes matching the build.
The [hosted rebuild](../build/server/tests/current_compiler_selfbuild.py#L75-L196)
then reproduced 631,525 owned Rust bytes across 35 members, SHA-256
`816db413e0022584de43baeded4131afe09ce4d17a7ce8a0171e32c806eaa5ab`.
The installed pair had distinct image hashes. The issuer and both
stage hashes stayed fixed through the entire input replay.

| Publication after freeze | Functions | Current obligations | Rust bytes | Rust SHA-256 |
| --- | ---: | ---: | ---: | --- |
| A — scalar_inputs | 4 | 9 | 1,096 | `35abdab29c233d63b044870b1d16e0c535300247ec79a8c52d998b56cc42189f` |
| B — ordered_gap | 2 | 5 | 542 | `6e39425f21c6aca6a8601008fc6372bf8a417036106af88fd3b6d89017967917` |
| B′ — ordered_gap replacement | 2 | 5 | 541 | `ba59e0ae5ed3dced04861557a269da714baf1cdd677e8e6987d018584fcffc72` |

The [ordinary harness](../build/server/tests/current_verified_scalar_e2e.py#L208-L389)
matched those bytes on both stages and both stores. Native comparisons
checked 131,200 results for A and 162 each for B and B′ per stage and
store. For B′ the second stage ran after reopening. Both implementations,
the reversed edge and all five contexts changed from B. Across the six
additional Stage 1 requests below, all reconstructed unit digests matched
and every response had exactly one undeclared key, `cache_stats`.
Compare digests within each replay because current toolchain and
publication history enter them.

- Per store the harness passed A/B/A, stale version and unit, wrong target,
  stage, extra receipt field, unchecked input and wrong image controls.
  Truncating each of four disposable dump tables separately and replacing
  the live package outside the import protocol all withheld Rust. These
  exercise pre-existing differences. A timed replacement specifically
  between the two snapshot observations was not tested.
- A cold A had four verdict misses and B had two. Each warm replay had
  only hits. The first recorded B′ success already had two hits. A
  preceding stale-digest request checks the new version before comparing
  the old digest. Rotating eight intact local receipts between keys led
  to two misses and one new Boogie batch for B′ on each store. Recovery
  reproduced the original result after removing cache counters.
- Five focused Rust tests passed, zero ignored. The [channel tests](../src/server/verified_scalar/channel.rs#L98-L187)
  exercised actual sender, image, nonce, digest and packet length checks.
  The [host tests](../src/server/verified_scalar.rs#L465-L559) covered
  truncations, wrong profile, roster, ticket and ABI, altered expression,
  call order and trailing output, stderr, excessive output, exit failure
  and direct-child cleanup. No broader fault or concurrency claim follows.

Within this scope I found no additional implementation blocker in the
selection, verification, handoff or output checks. Three-member units
are admitted by the grammar but not represented in the paired replay.
A focused three-member positive and a controlled final-readback test
would improve coverage without broadening the profile. There is no
evidence here for imported units, a verified compiler binary, independent
runtime verification or a later revision.

## Reproduce on the subject revision

Use the pinned Rust 1.85.1 dependencies and normal proof tools on Linux
x86-64. Run at the repository root. I used the debug host feature build
with debug information disabled for both setup and verification, in place
of the optional release build for the initial catalog replay. The setup
checks the pinned seed and self-build fixture before installation.
Use an empty work directory. Keep the disposable daemon directories and
per-installation receipts local.

```sh
set -eu
work=$(mktemp -d)
bin=draft/build/server/target/debug
tests=draft/build/server/tests
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml \
  --features verified-scalar-host --bin llmlang-server --bin llmlang-stage0 \
  --message-format=json > "$work/host.jsonl"
cargo build --locked --offline --manifest-path draft/build/library/Cargo.toml \
  --example link_bootstrap_owned
python3 -Bu "$tests/current_compiler_catalog_e2e.py" check \
  "$bin/llmlang-server" "$work/check" --stage0 "$bin/llmlang-stage0" \
  --store file --self-build-linker draft/build/library/target/debug/examples/link_bootstrap_owned
python3 -Bu "$tests/current_verified_scalar_e2e.py" "$bin/llmlang-server" \
  "$work/check/selfbuild" "$work/host.jsonl" "$work/verified"
cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml \
  --features verified-scalar-host --lib -- verified_scalar::
```

The following independent audit check uses only the disposable clean Git
publications and the existing session helper. Save the Python block as
`$work/check.py` and run once after the replay.

```sh
PYTHONPATH="$tests" python3 -Bu "$work/check.py" "$bin/llmlang-server" "$work/verified"
```

It re-encodes each roster including ticket bytes from `inspect_spg` and
the returned evidence, recomputes semantic and implementation digests,
then asks the already installed Stage 1 for the same unit. It takes
the host's snapshot and verifier data as inputs to this check. It does
not independently decode the entire serialized Program or prove the solver.
The extra-key assertion records the observed defect on this exact commit.
After remediation it should instead require no extras.

```python
"""Run after current_verified_scalar_e2e, with its server and verified directory."""
import hashlib, json, sys
from pathlib import Path
from current_verified_scalar_e2e import environment, session, EMIT
from unified_first_block_e2e import package_tables

server, root = [Path(p).resolve() for p in sys.argv[1:]]
work = root / 'inputs-test'
results = json.loads((work / 'results.json').read_bytes())
env = environment(server, root)
def digest(data):
    return hashlib.sha256(data).hexdigest()

def field(x):
    if isinstance(x, str):
        x = x.encode()
    return len(x).to_bytes(2, 'little') + x

def semantic(domain, obj):
    return digest(domain.encode() + bytes(1) + json.dumps(obj, sort_keys=True, separators=(',', ':')).encode())

def unit(t, e):
    proof = digest(json.dumps(e, sort_keys=True, separators=(',', ':')).encode())
    names = {t['interfaces'][b['interfaceHash']]['name']: b for b in t['bindings'].values()}
    parts = [e['package'], e['compiler'], e['version'], e['snapshot'], proof, e['profile'], bytes([len(names)])]
    edge, = [o for o in e['obligations'].values() if o['kind'] == 'call_compatibility']
    assert set(e['obligations']) == set(t['verification_obligations'])
    assert set(e['obligations']) == {r['obligationHash'] for r in t['verification_runs'].values()
                                     if r['status'] == 'VERIFIED'}
    for name, binding in sorted(names.items()):
        pin, api = binding['implHash'], binding['interfaceHash']
        f = t['functions'][pin]
        contract, sig = f['providedContractHash'], f['functionSignatureHash']
        assert contract == t['interfaces'][api]['publicContractHash']
        assert f['bodyHash'] == semantic('llmlang-semantic-ast/v1', f['semanticBody'])
        assert pin == semantic('llmlang-implementation/v2', dict(
            function_signature_hash=sig, body_hash=f['bodyHash'], provided_contract_hash=contract))
        signature = t['function_signatures'][sig]['functionSignatureContent']
        body = f['canonicalBody']
        ticket = bytes([1])
        if pin == edge['caller_impl_hash']:
            target, required = edge['callee_impl_hash'], edge['caller_required_contract_hash']
            assert required == t['functions'][target]['providedContractHash']
            assert t['functions'][target]['functionSignatureHash'] == sig
            tag = {'U8':3, 'I32':1, 'U64':6}[signature.split()[-1]]
            ticket += (target + required).encode() + bytes([tag, 2, tag, tag]) + bytes(110)
        parts.extend([name, pin, contract, api, sig, f['bodyHash'], signature, digest(body.encode()), body, ticket])
    return digest(b''.join(map(field, parts)))

for store in ['file', 'sqlite']:
    with session(server, root / ('audit-' + store), store, env=env) as c:
        tool, = [t for t in c.request('tools/list')['tools'] if t['name'] == EMIT]
        schema = tool['outputSchema']
        assert schema['additionalProperties'] is False
        for key, path in [('scalar_inputs', 'held'), ('ordered_gap', 'published-ordered_gap'),
                          ('replacement', 'replacement/published-ordered_gap')]:
            r = results[key]
            e = r['evidence']
            name = e['package']
            args = dict(path=str(work / path / 'checkout' / name))
            if key == 'replacement':
                args['expected_current'] = dict(version_hash=results['ordered_gap']['evidence']['version'], imports={})
            assert c.call('import_package', args)['version_hash'] == e['version']
            t = package_tables(c, name)
            assert unit(t, e) == r['unit_digest']
            request = dict(package_name=name, target='linux-x86_64', stage='stage1',
                           expected_unit_digest=r['unit_digest'], expected_version_hash=e['version'])
            live = c.call(EMIT, request)
            extra = set(live) - set(schema['properties'])
            assert extra == {'cache_stats'} and set(schema['required']) <= set(live)
            del live['cache_stats']
            assert live == r and digest(r['rust'].encode()) == r['rust_sha256']
            print(store, key, len(e['obligations']), len(r['rust']), r['rust_sha256'], extra)
assert env == environment(server, root)
```
