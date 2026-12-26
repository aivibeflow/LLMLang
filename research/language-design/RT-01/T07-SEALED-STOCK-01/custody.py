"""Hold organizer manifests and receipts in restricted temporary storage."""
from hashlib import sha256
import json
import os
from pathlib import Path
import stat

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
AXES = ("minimum_reserve", "lot_size", "backorder_bound", "release_limit", "sale_constraint")
STARTERS = ("no_preexisting_holds", "preexisting_holds")
BASELINE = (HERE / "baseline").read_text().strip()
INVENTORY = ["source stock and exact destination delta", "conservation and nonnegative stock",
             "unchanged shortage and policy refusal", "pre-change stock history",
             "policy-specific boundary and allowed behavior", "separate pending demand when enabled"]


def restricted(path):
    root = Path(path).resolve(strict=True)
    mode = root.stat()
    if (not root.is_dir() or root.is_relative_to(ROOT) or mode.st_uid != os.getuid()
            or stat.S_IMODE(mode.st_mode) != 0o700):
        raise ValueError("organizer workspace must be private and outside the source tree")
    return root


def private_write(root, name, value):
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW
    with os.fdopen(os.open(root / name, flags, 0o600), "wb") as out:
        out.write(canonical(value) + b"\n")


def private_read(root, name):
    flags = os.O_RDONLY | os.O_NOFOLLOW
    with os.fdopen(os.open(root / name, flags), "rb") as source:
        entry = os.fstat(source.fileno())
        if not stat.S_ISREG(entry.st_mode) or entry.st_uid != os.getuid() or stat.S_IMODE(entry.st_mode) != 0o600:
            raise ValueError("private evidence permissions differ")
        return json.load(source)


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode("ascii")


def commitment(record):
    salt = bytes.fromhex(record["salt"])
    assert len(salt) == 32
    encoded = canonical(record["case"])
    return sha256(b"LLMLang:T07:stock:v1\x00" + salt + encoded).hexdigest()
