"""Specialize the existing row proof at the parsed Query callback."""
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
SERVER = HERE.parents[4] / "draft/src/server"
ROWS = runpy.run_path(str(HERE.parents[1] / "BOOLEAN-ROWS-01/prove.py"))


def replace(source, anchor, replacement):
    if source.count(anchor) != 1:
        raise ValueError(f"changed production anchor: {anchor}")
    return source.replace(anchor, replacement)


def harness():
    source = (SERVER / "boolean_certificates.rs").read_text()
    term = source[source.index("enum Term"):source.index("    fn parse<'a>")]
    query = source[source.index("struct Query"):source.index("    fn parse(wire")]
    check = source[source.index("    fn check(&self"):source.index("pub(super) fn replay_rows")]
    term = replace(term, "-> bool {", """-> (out: bool)
        requires self.valid(),
        ensures out == self.holds(valuation),
        decreases self,
    {""")
    term = replace(term, "Self::Variable(index) => ",
        "Self::Variable(index) => { proof { bit_at(valuation, *index); } ")
    term = replace(term, "!= 0,", "!= 0 },")
    for op in ("all", "any"):
        term = replace(term, f"terms.iter().{op}(|term| term.value(valuation))", f"""{{
            let mut it = terms.iter();
            let f =
                |term: &Term| -> (b: bool)
                    requires term.valid(), exists|i: int| 0 <= i < terms.len() && terms[i] == *term,
                    ensures b == term.holds(valuation),
                {{ term.value(valuation) }};
            proof {{
                assert forall|j: int| 0 <= j < terms.len() implies #[trigger] terms[j].valid() by {{ }}
                assert(it.obeys_prophetic_iter_laws());
                assert(it.remaining().len() == terms.len());
                assert forall|i: int| 0 <= i < it.remaining().len() implies
                    f.requires((#[trigger] it.remaining()[i],)) by {{
                    assert(*it.remaining()[i] == terms[i]);
                    assert(terms[i].valid());
                }}
            }}
            let ghost xs = it.remaining();
            let b = it.{op}(f);
            proof {{
                if b == {"true" if op == "all" else "false"} {{
                    assert forall|j: int| 0 <= j < terms.len() implies #[trigger] terms[j].holds(valuation) == b by {{
                        assert(f.ensures((xs[j],), b));
                        assert(*xs[j] == terms[j]);
                    }}
                }} else {{
                    let ghost k = xs.len() - it.remaining().len() - 1;
                    assert(f.ensures((xs[k],), b));
                    assert(*xs[k] == terms[k]);
                    assert(terms[k].holds(valuation) == b);
                }}
                assert(b == self.holds(valuation));
            }}
            b
        }}""")
    check = replace(check, "-> bool {", """-> (ok: bool)
        requires forall|i: int| 0 <= i < self.assertions.len() ==>
            #[trigger] self.assertions[i].valid(),
        ensures ok ==> !(exists|r: usize| r < self.valuations &&
            #[trigger] rows::satisfies(self.eval(), r, self.assertions.len())),
            ok == (
                key.spec_bytes().len() == 64 && 1 <= self.valuations <= 256
                && 1 <= self.assertions.len() <= 256
                && payload.len() == 64 + self.valuations
                && (forall|i: int| 0 <= i < 64 ==> payload[i] == key.spec_bytes()[i])
                && (forall|r: int| 0 <= r < self.valuations ==>
                    (#[trigger] payload[64 + r] < self.assertions.len()
                     && !self.assertions[payload[64 + r] as int].holds(r as usize)))
            ),
    {""")
    check = replace(check, "|row, selected| self.assertions[selected].value(row))",
        """|row: usize, selected: usize| -> (b: bool)
                requires selected < self.assertions.len(),
                ensures b == self.assertions[selected as int].holds(row),
                { self.assertions[selected].value(row) }, Ghost(self.eval()))""")
    return (ROWS["annotated"](ROWS["SOURCE"].read_text()) +
            "use vstd::prelude::*; use vstd::string::*; use vstd::std_specs::iter::IteratorSpec; verus! {\n" + term + "}\n" +
            (HERE / "spec.rs").read_text() + query + check + "}\n")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "parsed.rs"
        path.write_text(harness())
        sys.exit(subprocess.run([sys.argv[1], "--no-cheating", "--multiple-errors", "8", "--crate-type=lib", str(path)]).returncode)
