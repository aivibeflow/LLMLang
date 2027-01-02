"""Check the symbol-table operations extracted from the server parser."""
import hashlib
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import prove


# The extraction omits token consumption and lexical guards. Require a
# fresh review if a change could affect that context or introduce new writes.
SOURCE_SHA256 = "a5fb6f9f64065c0e068aec62e23baed42dde4897685278f6dfb522a948428ecd"


def harness():
    source = (prove.SERVER / "boolean_certificates.rs").read_bytes()
    if hashlib.sha256(source).hexdigest() != SOURCE_SHA256:
        raise ValueError("review parser context before changing the source pin")
    template = (prove.HERE / "parser.rs").read_text()
    for marker, pattern in (
        ("LIMIT", r"^(const MAX_VARIABLES: .*;)$"),
        ("INITIAL", r"let mut symbols = (.*);$"),
        ("GUARD", r"if (symbols\.len\(\) == .*)$"),
        ("INSERT", r"\|\| (symbols\.insert\(.*)$"),
        ("LOOKUP", r"name => Self::Variable\((.*)\),$"),
        ("COUNT", r"then_some\(Self \{ valuations: (.*), assertions \}\)$"),
    ):
        matches = re.findall(pattern, source.decode(), re.MULTILINE)
        if len(matches) != 1:
            raise ValueError(f"expected one {marker} expression")
        template = prove.replace(template, f"/*{marker}*/", matches[0])
    return template


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "bindings.rs"
        path.write_text(harness())
        sys.exit(subprocess.run([
            sys.argv[1], "--no-cheating", "--crate-type=lib", str(path)
        ]).returncode)
