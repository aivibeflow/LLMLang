"""Check scalar projections only. Input x varies, other coordinates fixed."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent / 'PRICING-PILOT-PREFLIGHT-01'))
from run import apply_request, contract, function, local, scope, server, shutdown_suite_daemons

# Binary observations use 1 for true. Intervals are inclusive.
# name, bounds, first true x, mutant first true x
cases = [
    ('nonmember_positive_store', 0, 40000, 1000, 1001),
    ('fresh_debit_five_funded', 0, 10, 5, 6),
    ('add_one_overflows', -128, 127, 127, 126),
    ('proved_exact_cert_reusable_given_replay', 0, 1, 1, 0),
    ('matching_pass_publish_given_snapshot_equal', 0, 1, 1, 0),
    ('fresh_append_durable_after_decision_bit', 0, 1, 1, 0),
    ('nonnegative_divisor_nonzero', 0, 100, 1, 0),
]
binary = Path(sys.argv[1]).resolve(strict=True)
print(sha256(binary.read_bytes()).hexdigest())
with TemporaryDirectory() as tmp:
    try:
        with server(binary, Path(tmp) / 'state', timeout=160) as client:
            for name, lo, hi, cut, shifted in cases:
                for kind, bound in [('reference', cut), ('negative', shifted)]:
                    workspace = client.call('create_package', {
                        'name': name + '_' + kind, 'language_version': '2.5.8.1.1'})
                    rules = contract('goal', [f'{lo} <= x <= {hi}'],
                                     [f'x >= {cut} or result == 0', f'x < {cut} or result == 1'])
                    body = f'{{ if x >= {bound} {{ return 1; }} return 0; }}'
                    ops = [{'op': 'set_version', 'version': '1', 'expected_version': None}, rules,
                           *function('probe', '(x: I64) -> I64', body, local('goal'), exported=True)]
                    edit = client.call('apply_change_set', apply_request(workspace['workspace_id'], 0, 'probe', ops))
                    reply = client.call('verify_workspace', scope(edit))['report']
                    report = reply['report']
                    confirmed = [row for c in report['checks'] for row in c.get('body_counterexamples', [])
                                 if row['status'] == 'confirmed-source']
                    assert reply['ok'] == (kind == 'reference'), report
                    assert report['status'] == ('VERIFIED' if kind == 'reference' else 'REJECTED'), report
                    assert bool(confirmed) == (kind == 'negative'), report
                    print(json.dumps([name, kind, report['status'], edit['identities']['probe'], confirmed],
                                     sort_keys=True), flush=True)
    finally:
        shutdown_suite_daemons()
