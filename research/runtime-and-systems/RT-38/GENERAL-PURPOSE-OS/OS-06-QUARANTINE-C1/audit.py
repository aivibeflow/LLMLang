"""Validate the archived pre-launch failure without executing either parser."""
from pathlib import Path
from hashlib import sha256


def audit():
    for line in Path("archive.sha256").read_text().splitlines():
        digest, name = line.split("  ", 1)
        if sha256(Path(name).read_bytes()).hexdigest() != digest:
            raise ValueError(name)
    raw = Path("raw")
    for name, value in {"attempts.jsonl": b"", "check.jsonl": b"", "exits.txt": b"1 1\n",
                        "timeout-exit.txt": b"1\n"}.items():
        if (raw / name).read_bytes() != value:
            raise ValueError(name)
    errors = (raw / "errors.txt").read_text()
    first = "AttributeError: module 'fcntl' has no attribute 'F_SEAL_GROW'"
    if (errors.count("Traceback (most recent call last):") != 2 or first not in errors
            or not errors.endswith("Rejection: length\n")):
        raise ValueError("Unexpected failure sequence")
    print("Host setup failed. No paired observations or mutation verdicts.")


if __name__ == "__main__":
    audit()
