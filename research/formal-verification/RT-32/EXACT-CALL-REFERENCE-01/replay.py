"""Finite reference experiment. No ingestion, authorization or publication API."""
from functools import cache
import json
import re
from pathlib import Path
import subprocess
import tempfile

from cryptography import x509
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import serialization
from fixtures import date
from trace import trace, digest, encode

subprocess.run(["sha256sum", "--quiet", "-c", "public.sha256"], check=True)
public = json.loads(Path("public.json").read_text())


def openssl(files, args):
    with tempfile.TemporaryDirectory() as scratch:
        for name, data in files.items():
            Path(scratch, name).write_bytes(data if isinstance(data, bytes) else data.encode())
        result = subprocess.run(["openssl", *args], cwd=scratch, capture_output=True,
                                text=True, timeout=30)
        # OpenSSL prefixes stack diagnostics with a per-process thread ID.
        stderr = re.sub(r"(?m)^[0-9A-F]{16}:error:", "<thread>:error:", result.stderr)
        return [result.returncode, result.stdout + stderr]


@cache
def chain(label, root, state, year):
    leaf = x509.load_pem_x509_certificate(public[label]["leaf"].encode())
    ca = x509.load_pem_x509_certificate(public[root]["root"].encode())
    instant = date(year)
    files = {"root.pem": public[root]["root"], "leaf.pem": public[label]["leaf"]}
    args = ["verify", "-trusted", "root.pem", "-attime", str(int(instant.timestamp())),
            "-crl_check", "-check_ss_sig"]
    if state != "missing":
        files["list.pem"] = public[root][state]
        args += ["-CRLfile", "list.pem"]
    raw = openssl(files, args + ["leaf.pem"])
    ca.verify_directly_issued_by(ca)
    assert ca.not_valid_before_utc <= instant < ca.not_valid_after_utc
    try:
        leaf.verify_directly_issued_by(ca)
    except (InvalidSignature, ValueError):
        reason = "issuer"
    else:
        if not leaf.not_valid_before_utc <= instant < leaf.not_valid_after_utc:
            reason = "expiry"
        elif state == "missing":
            reason = "missing"
        else:
            crl = x509.load_pem_x509_crl(files["list.pem"].encode())
            assert crl.issuer == ca.subject and crl.is_signature_valid(ca.public_key())
            assert crl.last_update_utc <= instant < crl.next_update_utc
            reason = "revoked" if crl.get_revoked_certificate_by_serial_number(leaf.serial_number) else "valid"
    expected = {"valid": "leaf.pem: OK", "issuer": "unable to get local issuer certificate",
                "expiry": "certificate has expired", "revoked": "certificate revoked",
                "missing": "unable to get certificate CRL"}
    assert (raw[0] == 0) == (reason == "valid") and expected[reason] in raw[1], raw
    return reason, raw


@cache
def signature(label, receipt):
    data = public[label]
    key = x509.load_pem_x509_certificate(data["leaf"].encode()).public_key()
    content, sig = data["statements"][receipt.removesuffix("-bad")]
    sig = bytes.fromhex(sig)
    if receipt.endswith("-bad"):
        sig = bytes([sig[0] ^ 1]) + sig[1:]
    try:
        key.verify(sig, encode(content))
        ok = True
    except InvalidSignature:
        ok = False
    pem = key.public_bytes(serialization.Encoding.PEM, serialization.PublicFormat.SubjectPublicKeyInfo)
    raw = openssl({"pub": pem, "sig": sig, "msg": encode(content)},
                  ["pkeyutl", "-verify", "-rawin", "-pubin", "-inkey", "pub",
                   "-sigfile", "sig", "-in", "msg"])
    assert (raw[0] == 0) == ok and (ok or "Signature Verification Failure" in raw[1]), raw
    return content, ok, raw


def trials():
    for phase, signer, root, state, year in [
        ("current", "A", "A", "clear", 2030), ("expired", "A", "A", "clear", 2031),
        ("rotated", "A", "B", "clear", 2030), ("revoked", "A", "A", "revoked", 2030),
        ("fresh", "B", "B", "clear", 2030),
    ]:
        for target in (0, 1):
            for roster in ("value error", "value", "error", "value value", "value error extra", ""):
                yield (phase, target, root, state, year,
                       [(signer, role) for role in roster.split()])
    for case, first, second in [
        ("rebound", "value-new", "error-new"), ("wrong-query", "value-query", "error"),
        ("wrong-subject", "value-subject", "error"), ("corrupt", "value-bad", "error"),
        ("changed-set", "value-roster", "error"), ("missing-list", "value", "error"),
        ("mixed", "value", "error"), ("partial-rebind", "value-new", "error"),
    ]:
        yield (case, int(case in ("rebound", "partial-rebind")), "B",
               "missing" if case == "missing-list" else "clear", 2030,
               [("A" if case == "mixed" else "B", first), ("B", second)])


def experiment():
    scope, bindings = trace()
    rows, chains, signatures = [], {}, {}
    for phase, target, root, state, year, receipts in trials():
        valid = []
        for label, receipt in receipts:
            if receipt == "extra":
                valid.append(None)
                continue
            reason, raw = chain(label, root, state, year)
            chains[f"{label}/{root}/{state}/{year}"] = [reason, raw]
            content, ok, log = signature(label, receipt)
            signatures[f"{label}/{receipt}"] = [ok, log]
            expected = dict(scope=digest(scope), binding=bindings[target], role=content["role"])
            valid.append(content["role"] if ok and reason == "valid" and content == expected else None)
        complete = None not in valid and sorted(valid) == sorted(scope["consumed"])
        rows.append(dict(phase=phase, target=target, root=root, crl=state, year=year,
                         offered=receipts, matched=valid, complete=complete))
    return dict(scope=scope, bindings=bindings, chains=chains, signatures=signatures, rows=rows)


if __name__ == "__main__":
    print(json.dumps(experiment(), indent=2, sort_keys=True))
