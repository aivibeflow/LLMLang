"""Emit canonical finite scanner source records with explicit charge and completion stages."""

import json


def reply(outer, visits, work):
    """Return the two observations through the same scanner entry point."""
    return [f"if selector == 1 {{ return {visits}; }}", f"return 128 * {outer} + {work};"]


def staged(variant):
    """Expand a sequential guarded scan without replacing its state by a formula."""
    lines = ["let done0 = 0;", "let visits0 = 0;", "let work0 = 0;"]
    if variant == "countdown":
        lines.append("let remaining0 = n;")
    for slot in range(6):
        if variant == "countdown":
            condition = f"remaining{slot} <= 0"
        else:
            condition = f"n <= {slot + (variant == 'omission')}"
        if slot < 5:
            lines.append(f"if {condition} {{")
            lines.extend("    " + line for line in reply(f"done{slot}", f"visits{slot}", f"work{slot}"))
            lines.append("}")
            following = slot + 1
            lines.extend([f"let visits{following} = visits{slot} + 1;",
                          f"let work{following} = work{slot} + cost;",
                          f"let done{following} = done{slot} + 1;"])
            if variant == "countdown" and following < 5:
                lines.append(f"let remaining{following} = remaining{slot} - 1;")
        else:
            lines.extend(reply(f"done{slot}", f"visits{slot}", f"work{slot}"))
    return lines


def rescan():
    """Execute each explicit inner visit before incrementing its selected outer item."""
    source = []
    for count in range(6):
        lines = ["let done0 = 0;", "let visits0 = 0;", "let work0 = 0;"]
        visits = 0
        for outer in range(count):
            for _ in range(count):
                lines.extend([f"let visits{visits + 1} = visits{visits} + 1;",
                              f"let work{visits + 1} = work{visits} + cost;"])
                visits += 1
            lines.append(f"let done{outer + 1} = done{outer} + 1;")
        lines.extend(reply(f"done{count}", f"visits{visits}", f"work{visits}"))
        if count == 5:
            source.extend(lines)
        else:
            source.extend([f"if n == {count} {{", *("    " + line for line in lines), "}"])
    return source


def source():
    """Keep the exact loop and finite staged alternatives as canonical JSON records."""
    loop = [
        "let mut done = 0;", "let mut visits = 0;", "let mut work = 0;",
        "while done < n {", "    visits = visits + 1;", "    work = work + cost;", "    done = done + 1;", "}",
        *reply("done", "visits", "work"),
    ]
    variants = {name: staged(name) for name in ("reference", "countdown", "omission")}
    variants["rescan"] = rescan()
    variants["loop"] = loop
    return {name: {"canonicalBody": "{\n" + "\n".join("    " + line for line in body) + "\n}"}
            for name, body in variants.items()}


if __name__ == "__main__":
    print(json.dumps(source(), indent=2, sort_keys=True))
