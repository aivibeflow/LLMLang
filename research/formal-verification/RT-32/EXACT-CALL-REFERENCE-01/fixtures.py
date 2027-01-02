"""One-time isolated fixture generation. No secret material leaves this process."""
from datetime import datetime, UTC, timedelta
import json
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding
from trace import trace, encode, digest


def date(year):
    return datetime(year, 1, 1, tzinfo=UTC)


def name(label):
    return x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, "RT32 test only " + label)])


def cert(subject, key, root, signer, serial, ca, expiry):
    return (x509.CertificateBuilder().subject_name(name(subject)).issuer_name(name(root))
            .public_key(key.public_key()).serial_number(serial)
            .not_valid_before(date(2026)).not_valid_after(date(expiry) - timedelta(seconds=1))
            .add_extension(x509.BasicConstraints(ca, None), critical=True)
            .sign(signer, None).public_bytes(Encoding.PEM).decode())


def generate():
    scope, bindings = trace()
    public = {}
    for label in "AB":
        root = Ed25519PrivateKey.generate()
        key = Ed25519PrivateKey.generate()
        ca = cert(label, root, label, root, 1, True, 2040)
        leaf = cert(label+" leaf", key, label, root, 2, False, 2031 if label == "A" else 2035)
        crl = (x509.CertificateRevocationListBuilder().issuer_name(name(label))
               .last_update(date(2028)).next_update(date(2035)))
        data = dict(root=ca, leaf=leaf, clear=crl.sign(root, None).public_bytes(Encoding.PEM).decode())
        if label == "A":
            retired = x509.RevokedCertificateBuilder().serial_number(2).revocation_date(date(2029)).build()
            data["revoked"] = (x509.CertificateRevocationListBuilder().issuer_name(name(label))
                               .last_update(date(2029)).next_update(date(2035))
                               .add_revoked_certificate(retired)).sign(root, None).public_bytes(Encoding.PEM).decode()
        statements = {}
        for role in scope["consumed"]:
            normal = dict(scope=digest(scope), binding=bindings[0], role=role)
            for suffix, content in {
                "": normal, "-new": dict(normal, binding=bindings[1]),
                "-query": dict(normal, scope=digest(dict(scope, query="0"*64))),
                "-subject": dict(normal, scope=digest(dict(scope, obligation="0"*64))),
                "-roster": dict(normal, scope=digest(dict(scope, consumed=[role]))),
            }.items():
                statements[role+suffix] = [content, key.sign(encode(content)).hex()]
        data["statements"] = statements
        public[label] = data
    with Path("public.json").open("x") as output:
        print(json.dumps(public, indent=2), file=output)


if __name__ == "__main__":
    generate()
