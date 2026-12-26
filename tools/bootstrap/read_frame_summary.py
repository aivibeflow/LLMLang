"""Extract portable proof inputs from a paired check_transfer_retry run."""
from hashlib import sha256
import json
from pathlib import Path
import sys


def summary(receipt):
    def checked(domain, packet):
        fields = packet.copy()
        digest = fields.pop("query_hash")
        wire = json.dumps([domain, fields], ensure_ascii=False, separators=(",", ":"), sort_keys=True)
        assert sha256(wire.encode()).hexdigest() == digest
        return digest

    frame = receipt["frame"]
    checked("adr060/conditional-read-frame/v1", frame)
    assert frame["status"] == "CHECKED_CONDITIONAL" and frame["admitted"] is False
    assert frame["kernel"]["status"] == "ASSUMED"
    checked("adr059/synchronous-read/v1", frame["kernel"])
    assert frame["progress_query"] == checked("linux-read-exact-progress/v1", receipt["progress"])
    assert receipt["progress"]["site_query"] == checked("linux-read-exact-loan/v2", receipt["site"])
    assert receipt["linux"]["status"] == "unchecked"
    # Keep the machine-specific Z3 fingerprint and its enclosing digest in
    # the local receipt. The compared subset is not itself a certificate.
    return dict(versions=receipt["versions"], reader=receipt["stdlib"]["read"],
                requirement=receipt["site"]["requirement"], site=receipt["site"]["query_hash"],
                evidence={k: v for k, v in frame.items() if k not in ("fingerprint", "solver", "query_hash")},
                observations=receipt["linux"])


if __name__ == "__main__":
    print(json.dumps(summary(json.loads(Path(sys.argv[1]).read_bytes())), sort_keys=True, indent=2))
