"""Add ghost specifications to the production Rust body and invoke Verus."""
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[4]
SOURCE = ROOT / "draft/src/server/boolean_rows.rs"

DEFINITIONS = """
pub open spec fn satisfies(eval: spec_fn(usize, usize) -> bool, r: usize, count: usize) -> bool {
    forall|s: usize| s < count ==> #[trigger] eval(r, s)
}
"""

SPEC = """
    requires
        forall|r: usize, s: usize| r < valuations && s < assertions ==>
            #[trigger] value.requires((r, s)),
        forall|r: usize, s: usize, b: bool| r < valuations && s < assertions &&
            #[trigger] value.ensures((r, s), b) ==> b == eval(r, s),
    ensures
        ok ==> !(exists|r: usize| r < valuations &&
            #[trigger] satisfies(eval, r, assertions)),
        ok == (
            key.len() == 64 && 1 <= valuations <= 256 && 1 <= assertions <= 256
            && payload.len() == 64 + valuations
            && (forall|i: int| 0 <= i < 64 ==> payload[i] == key[i])
            && (forall|r: int| 0 <= r < valuations ==>
                (#[trigger] payload[64 + r] < assertions
                 && !eval(r as usize, payload[64 + r] as usize)))
        ),
"""
PREFIX = """
        invariant
            i <= 64, key.len() == 64, payload.len() == 64 + valuations,
            forall|j: int| 0 <= j < i ==> payload[j] == key[j],
        decreases 64 - i,
"""
ROWS = """
        invariant
            forall|r: usize| r < row ==> !#[trigger] satisfies(eval, r, assertions),
            row <= valuations, valuations <= 256, payload.len() == 64 + valuations,
            forall|r: usize, s: usize| r < valuations && s < assertions ==>
                #[trigger] value.requires((r, s)),
            forall|r: usize, s: usize, b: bool| r < valuations && s < assertions &&
                #[trigger] value.ensures((r, s), b) ==> b == eval(r, s),
            forall|r: int| 0 <= r < row ==>
                (#[trigger] payload[64 + r] < assertions
                 && !eval(r as usize, payload[64 + r] as usize)),
        decreases valuations - row,
"""


def annotated(source):
    for anchor, replacement in (
        (") -> bool {", "    Ghost(eval): Ghost<spec_fn(usize, usize) -> bool>,\n) -> (ok: bool)" + SPEC + "{"),
        ("while i < KEY_BYTES {", "while i < KEY_BYTES" + PREFIX + "    {"),
        ("while row < valuations {", "while row < valuations" + ROWS + "    {"),
    ):
        if source.count(anchor) != 1:
            raise ValueError(f"production anchor changed: {anchor}")
        source = source.replace(anchor, replacement)
    return "mod rows { use vstd::prelude::*; verus! {\n" + DEFINITIONS + source + "} }\n"


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "rows.rs"
        path.write_text(annotated(SOURCE.read_text()))
        subprocess.run([sys.argv[1], "--no-cheating", "--crate-type=lib", str(path)], check=True)
