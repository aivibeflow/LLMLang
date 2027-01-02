"""Read rustc 1.85.1 format-9 crate headers for the selected ordinary rlibs."""

from hashlib import sha256
from pathlib import Path
import re
from struct import unpack_from
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
MAGIC = b"rust\0\0\0\x09"


class Cursor:
    """Read the bounded format subset used by this x86_64 non-macro provider."""

    def __init__(self, blob, offset):
        self.blob = blob
        self.offset = offset

    def take(self, size):
        start = self.offset
        self.offset += size
        assert 0 <= start < self.offset <= len(self.blob)
        return self.blob[start:self.offset]

    def byte(self):
        return self.take(1)[0]

    def unsigned(self):
        result = 0
        for shift in range(0, 64, 7):
            byte = self.byte()
            result |= (byte & 0x7F) << shift
            if byte < 0x80:
                assert result < 2**64
                return result
        raise ValueError("unbounded metadata integer")

    def string(self):
        size = self.unsigned()
        value = self.take(size) if size else b""
        assert self.byte() == 0xC1
        return value.decode("utf-8")


def decode(blob):
    """Decode the leader and fields of the official same-version CrateHeader."""
    assert blob.startswith(MAGIC)
    root, = unpack_from("<Q", blob, len(MAGIC))
    leader = Cursor(blob, len(MAGIC) + 8)
    rustc = leader.string()
    assert leader.offset < root < len(blob)
    header = Cursor(blob, root)
    assert header.byte() == 0  # TargetTuple::TargetTuple
    triple = header.string()
    fingerprint = header.take(16)
    symbol_tag = header.byte()
    if symbol_tag == 0:
        name = header.string()
    else:
        assert symbol_tag == 1  # SYMBOL_OFFSET
        name_offset = header.unsigned()
        assert leader.offset <= name_offset < root
        name = Cursor(blob, name_offset).string()
    assert header.byte() == 0  # is_proc_macro_crate
    return {"format": MAGIC[-1], "rustc": rustc, "root_offset": root,
            "tuple": triple, "crate": name, "crate_hash": f"{int.from_bytes(fingerprint, 'little'):032x}",
            "root_fields_uninterpreted": True, "bytes": len(blob), "sha256": sha256(blob).hexdigest()}


def extract(ar, archive):
    """Select the declared ELF section from the exact metadata archive member."""
    member = subprocess.check_output([ar, "p", archive, "lib.rmeta"], timeout=20)
    with TemporaryDirectory(prefix="rust-header-") as scratch:
        path = Path(scratch) / "lib.rmeta"
        path.write_bytes(member)
        sections = subprocess.check_output(["/usr/bin/readelf", "-SW", path], env={"LC_ALL": "C"}, text=True)
    offset_hex, size_hex = re.findall(r"^\s*\[\s*\d+\]\s+\.rmeta\s+PROGBITS\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)",
                                      sections, flags=re.MULTILINE)[0]
    offset, size = int(offset_hex, 16), int(size_hex, 16)
    assert offset + size <= len(member)
    return decode(member[offset:offset + size])
