"""Check the successful token-to-AST path at the pinned parser revision."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile

import parser
import prove


def harness():
    bindings = parser.harness()  # Checks the production source digest.
    source = (prove.SERVER / "boolean_certificates.rs").read_text()
    enum = source[source.index("enum Term"):source.index("impl Term")]
    spec = (prove.HERE / "spec.rs").read_text()
    valid = spec[:spec.index("    spec fn holds")] + "}\n"
    body = source[source.index("        if depth > 64"):source.index("struct Query")]
    body = body[:body.index("        match (op, args.len())")]
    body = prove.replace(body, "tokens.peek().copied()", "tokens.peek()")
    body = prove.replace(body, "Self::parse(tokens, symbols, depth + 1)",
                        "Self::parse(tokens, symbols, depth + 1, Ghost(names))")
    # Verus does not accept string literals in match patterns.
    body = prove.replace(body, '''return Some(match head {
                "true" => Self::Constant(true),
                "false" => Self::Constant(false),
                name => Self::Variable(*symbols.get(name)?),
            });''', '''return Some(if head == "true" { Self::Constant(true) }
                else if head == "false" { Self::Constant(false) }
                else { Self::Variable(lookup(symbols, head, Ghost(names))?) });''')
    template = (prove.HERE / "tokens.rs").read_text()
    before, rest = template.split("// BEGIN LOOP\n")
    loop, after = rest.split("// END LOOP\n")
    template = before + after
    body = prove.replace(body, 'while tokens.peek()? != ")" {',
                         'while tokens.peek()? != ")"\n' + loop + '        {')
    body = prove.replace(body, "        }\n        tokens.next()?;",
                        "            proof { cuts = cuts.push(tokens.pos); }\n        }\n        tokens.next()?;")
    reduction = source[source.index("        match (op, args.len())"):source.index("struct Query")]
    for lhs, rhs in [
        ('match (op, args.len()) {', ''),
        ('("not", 1) => ', 'if op == "not" && args.len() == 1 { '),
        ('("and", 2..) => ', '} else if op == "and" && args.len() >= 2 { '),
        ('("or", 2..) => ', '} else if op == "or" && args.len() >= 2 { '),
        ('("=" | "=>", 2) => {', '} else if (op == "=" || op == "=>") && args.len() == 2 {'),
        ('}\n            _ => None,', '} else { None'),
    ]:
        reduction = prove.replace(reduction, lhs, rhs)
    reduction = reduction.replace('),\n            } else', ')\n            } else')
    query = (prove.HERE / "query.rs").read_text()
    commands = source[source.index("        while tokens.peek().is_some()"):source.index("    fn issue(")]
    for marker, pattern in (
        ("LOOP", r"(while tokens.peek\(\).is_some\(\)) \{"),
        ("OPEN", r'(if tokens.next\(\)\? != "\(") \{'),
        ("CLOSE", r'(if tokens.next\(\)\? != "\)") \{'),
        ("NAME", r"(let name = tokens.next\(\)\?;)"),
        ("SORT", r'(tokens.next\(\)\? != "Bool")'),
        ("RESERVED", r'(name == "true" \|\| name == "false")'),
        ("PUSH", r"(assertions.push\(Term::parse.*;)"),
    ):
        expression, = re.findall(pattern, commands)
        if marker == "PUSH":
            expression = prove.replace(expression, "&symbols, 0)", "&symbols, 0, Ghost(names))")
        if marker == "CLOSE":
            for site in ("END_DECL", "END_ASSERT"):
                query = prove.replace(query, f"/*{site}*/", expression)
            continue
        query = prove.replace(query, f"/*{marker}*/", expression)
    for marker, keyword in (("DECL", "declare-const"), ("ASSERT", "assert")):
        guard, = re.findall(f'"{keyword}" if (.*) =>', commands)
        query = prove.replace(query, f"/*{marker}*/", f'command == "{keyword}" && {guard}')
    return (bindings[:bindings.index("fn declarations<")] + enum + valid +
            template.replace("/*BODY*/", body).replace("/*REDUCTION*/", reduction) +
            source[source.index("struct Query"):source.index("impl Query")] +
            query + "}\n")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "tokens.rs"
        path.write_text(harness())
        sys.exit(subprocess.run([sys.argv[1], "--no-cheating", "--multiple-errors", "6", "--crate-type=lib", str(path)]).returncode)
