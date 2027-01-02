"""Combine the pinned parser, evaluator and replay loop in one Verus crate."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import prove
import tokens


def harness():
    parse = tokens.harness()
    check = prove.harness()
    source = (prove.SERVER / "boolean_certificates.rs").read_text()
    # Share the types and validity predicate. Reject different definitions.
    enum = source[source.index("enum Term"):source.index("impl Term")]
    query = source[source.index("struct Query"):source.index("impl Query")]
    spec = (prove.HERE / "spec.rs").read_text()
    valid = spec[:spec.index("    spec fn holds")]
    for declaration in (enum, query, valid):
        if check.count(declaration) != 1:
            raise ValueError("inconsistent evaluator and parser")
        parse = prove.replace(parse, declaration + ("}\n" if declaration == valid else ""), "")
    check = check.rstrip().removesuffix("}")
    parse = parse.rstrip().removesuffix("}")
    # The string, prelude and iterator imports are already in the evaluator.
    parse = prove.replace(parse, "use vstd::prelude::*;", "")
    parse = prove.replace(parse, "verus! {", "")
    parse = prove.replace(parse, 'name == "false" || tokens.next()',
                          'name == "false" || !identifier(name)? || tokens.next()')
    parse = prove.replace(parse, '&&& name@ != "true"@', '&&& legal(name)\n    &&& name@ != "true"@')
    parse = prove.replace(parse, "ensures out == if self.pos", """ensures
            out == head_of(unread(self)),
            out == if self.pos""")
    parse = prove.replace(parse, "ensures final(self).input == old(self).input,",
                          """ensures final(self).input == old(self).input,
            out == head_of(unread(old(self))),
            unread(final(self)) == tail_of(unread(old(self))),
            out.is_none() ==> old(self).pos >= old(self).input.len()
                && final(self).pos == old(self).pos,""")
    glue = (prove.HERE / "compose.rs").read_text()
    limit = next(line for line in source.splitlines() if line.startswith("const MAX_INPUT:"))
    guard = source[source.index("        if wire.len()"):source.index("        let spaced")]
    chars = source[source.index("!name.as_bytes()"):source.index('|| tokens.next()? != "Bool"')]
    predicate, = re.findall(r"name\.bytes\(\)\.all\(\|ch\| (.*)\)", chars)
    chars = prove.replace(chars, f"name.bytes().all(|ch| {predicate})", "it.all(pred)")
    glue = prove.replace(glue, "/*PREDICATE*/", predicate)
    # The only tokenizer premise is the library's replacement and split
    # contract. Obtain the replacement targets from the pinned expressions.
    replacement, = re.findall(r"let spaced = wire(.*);", source)
    targets = re.findall(r"""\.replace\('(.)', " \1 "\)""", replacement)
    if len(targets) != 2 or replacement != "".join(
        f""".replace('{c}', " {c} ")""" for c in targets
    ) or "let mut tokens = spaced.split_ascii_whitespace().peekable();" not in source:
        raise ValueError("unreviewed tokenizer")
    spaced = "wire@"
    for c in targets:
        spaced = f"space({spaced}, '{c}')"
    glue = prove.replace(glue, "/*SPACED*/", spaced)
    glue = prove.replace(glue, "/*GUARD*/", guard)
    glue = prove.replace(glue, "/*CHARS*/", chars)
    glue = (prove.HERE / "spacing.rs").read_text() + glue
    return check + parse + limit + "\n" + glue + "}\n"


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "complete.rs"
        path.write_text(harness())
        sys.exit(subprocess.run([
            sys.argv[1], "--no-cheating", "--multiple-errors", "6", "--crate-type=lib", str(path)
        ]).returncode)
