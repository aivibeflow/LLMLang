"""Exercise prefix recovery and semantic mutations with freshly chained test inputs."""

from hashlib import sha256
import json
from pathlib import Path
import sys

from audit import audit, HEADER, PAIR, FOOTER, require


def controls(identity, stream, rev, n):
    result = audit(identity, stream, rev, n)
    require(result["complete"], "original incomplete")
    accepted = []

    def reject(label, data, prefix, why, meta=identity):
        found = audit(meta, data, rev, n)
        require(not found["complete"] and found["verified"] == prefix and found["status"] == why,
                (label, found))
        accepted.append(label)

    def seal(body, prev):
        return body + sha256(prev + body).digest()

    for i in sorted({0, 1, 7, 8, n//2, n-1, n}):
        end = HEADER + i*PAIR
        reject(f"boundary-{i}", stream[:end], i, "truncated")
        reject(f"torn-{i}", stream[:end+13], i, "truncated")
    reject("missing header", stream[:HEADER-1], 0, "truncated")
    reject("missing terminal", stream[:-1], n, "truncated")
    reject("extra terminal", stream + stream[-FOOTER:], n, "trailing")
    for label, key, value in [("stale", "revision", "stale"), ("wrong denominator", "count", 31)]:
        meta = json.loads(identity)
        meta[key] = value
        reject(label, stream, 0, "subject", json.dumps(meta).encode())
    meta = json.loads(identity)
    meta["media"]["image"] = "wrong"
    reject("other ELF", stream, 0, "image", json.dumps(meta).encode())
    offset = HEADER + 7*PAIR
    start = stream[:offset]
    reject("omitted", start + stream[offset+PAIR:], 7, "chain")
    reject("duplicate", start + stream[offset-PAIR:], 7, "chain")
    reject("damaged", start + bytes(PAIR), 7, "chain")
    for label, byte, why in [
            ("PC", 136, "stop"), ("generation", 16, "generation"),
            ("residual", 156+40, "balance"), ("credit", 156+48, "balance"),
            ("order", 220, "order"), ("policy", 220+4, "order"),
            ("lease", 220+12, "loan"), ("frame", 220+24, "addresses"),
            ("request", 220+55, "request"), ("reply", 220+52, "reply"),
            ("second reply", 220+244+52, "reply")]:
        body = bytearray(stream[offset:offset+PAIR-32])
        body[byte] ^= 1
        reject(label, start + seal(body, start[-32:]), 7, why)
    body = bytearray(stream[-FOOTER:-32])
    body[156+40] ^= 1
    reject("terminal residue", stream[:-FOOTER] + seal(body, stream[-FOOTER-32:-FOOTER]),
           n, "terminal balance")
    return accepted


if __name__ == "__main__":
    mode, rev, path = sys.argv[1:]
    require(mode in ("dev", "registered"), "mode")
    path = Path(path)
    print(json.dumps(controls((path / "identity.json").read_bytes(), (path / "pairs.bin").read_bytes(),
                              rev, 32 if mode == "dev" else 10000)))
