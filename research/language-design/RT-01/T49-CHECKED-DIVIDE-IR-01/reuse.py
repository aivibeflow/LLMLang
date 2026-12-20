"""Validate the guarded checked-call pattern and replace one redundant LLVM call."""

import re

LABEL = r"([\w.]+)"
SSA = r"%[\w.]+"
BLOCK = re.compile(r"^" + LABEL + r":.*$", re.M)
TARGET = re.compile(r"label %" + LABEL)


def function(module, symbol):
    """Read one exact LLVM function and its block text."""
    pattern = rf"^(define [^\n]+@([\w.$]*{re.escape(symbol)}[\w.$]*)\([^\n]+)\{{\n(.*?)^\}}"
    matches = list(re.finditer(pattern, module, re.M | re.S))
    if len(matches) != 1:
        raise ValueError("expected one exact function identity")
    found = matches[0]
    return found[2], found[3]


def blocks(body):
    """Decode the basic block map and its exact named successors."""
    anchors = list(BLOCK.finditer(body))
    sections = {match[1]: body[match.end(): following.start() if following else len(body)]
                for match, following in zip(anchors, [*anchors[1:], None], strict=True)}
    graph = {node: set(TARGET.findall(section)) for node, section in sections.items()}
    if not sections or any(target not in sections for edges in graph.values() for target in edges):
        raise ValueError("branch refers outside the decoded function")
    return sections, graph


def reachable(graph, node):
    """Find exactly the nodes reachable through named branches."""
    visited, pending = set(), [node]
    while pending:
        current = pending.pop()
        if current not in visited:
            visited.add(current)
            pending.extend(graph[current] - visited)
    return visited


def dominance(graph):
    """Compute entry-rooted block dominators by predecessor intersection."""
    start = next(iter(graph))
    nodes = reachable(graph, start)
    dom = {node: ({node} if node == start else nodes.copy()) for node in nodes}
    while True:
        updated = {start: {start}}
        for node in nodes - {start}:
            predecessors = [dom[parent] for parent in nodes if node in graph[parent]]
            updated[node] = {node} | set.intersection(*predecessors)
        if updated == dom:
            return dom
        dom = updated


def calls(sections, name):
    """Decode checked-call argument tuples and SSA results, independent of block numbers."""
    pattern = re.compile(rf"^  ({SSA}) = call i64 @{re.escape(name)}\(([^)]*)\) #[0-9]+$", re.M)
    return [(node, match[1], match[2], match[0]) for node, part in sections.items() for match in pattern.finditer(part)]


def branch(sections, condition):
    """Find one conditional branch and distinguish its true and false successor."""
    pattern = re.compile(rf"^  br i1 {re.escape(condition)}, label %{LABEL}, label %{LABEL}$", re.M)
    branches = [(node, match[1], match[2]) for node, part in sections.items() for match in pattern.finditer(part)]
    if len(branches) != 1:
        raise ValueError("unexpected condition shape")
    return branches[0]


def transform(module, caller_hash, checked_hash):
    """Require argument equality and dominance by the first successful divide and replace=false."""
    caller_name, caller_body = function(module, "llmlang_source_" + caller_hash)
    checked_name, checked_body = function(module, "llmlang_source_" + checked_hash)
    _, exported = function(module, "llmlang_c_subject")
    if exported.count("@" + caller_name + "(") != 1:
        raise ValueError("export is not bound to the assessed caller")
    sections, graph = blocks(caller_body)
    invoked = calls(sections, checked_name)
    same = [item for item in invoked if item[2] == "i32 %x, i32 %d, ptr %count"]
    changed = [item for item in invoked if item[2] == "i32 %x, i32 %e, ptr %count"]
    if len(invoked) != 3 or len(same) != 2 or len(changed) != 1:
        raise ValueError("checked-call operands differ from the reuse pattern")
    _, enabled, disabled = branch(sections, "%enabled")
    _, replace_true, replace_false = branch(sections, "%replace")
    dom = dominance(graph)
    before, redundant = sorted(same, key=lambda call: len(dom[call[0]]))
    differing, = changed
    if before[0] != enabled or redundant[0] != replace_false or differing[0] != replace_true:
        raise ValueError("reuse or replacement is attached to the wrong branch")
    guard_cmp = re.search(rf"^  ({SSA}) = icmp sge i64 {re.escape(before[1])}, 4294967296$", sections[before[0]], re.M)
    if guard_cmp is None:
        raise ValueError("missing first checked-error condition")
    guard_block, rejected, success = branch(sections, guard_cmp[1])
    if (guard_block != before[0] or success not in dom[redundant[0]] or success not in dom[differing[0]]
            or before[0] not in dom[redundant[0]] or redundant[0] in reachable(graph, rejected)
            or any(node in reachable(graph, disabled) for node, *_ in invoked)):
        raise ValueError("the first successful checked call does not dominate reuse")
    if not re.search(rf"^  store i64 {re.escape(redundant[1])}, ptr %r, align 8$", sections[redundant[0]], re.M):
        raise ValueError("the second result is not the expected selected quotient")
    checked_sections, checked_graph = blocks(checked_body)
    checked_dom = dominance(checked_graph)
    divides = [node for node, text in checked_sections.items() if "sdiv i32 %x, %d" in text]
    counted = [node for node, text in checked_sections.items() if re.search(r"store i64 %[_\w.]+, ptr %count, align 8", text)]
    if len(divides) != 1 or len(counted) != 1 or counted[0] not in checked_dom[divides[0]]:
        raise ValueError("expected an independent counter on the successful divide path")
    stores = set(re.findall(r"^  store [^\n]+, ptr (%[\w.]+), align \d+$", checked_body, re.M))
    if stores != {"%_0", "%count"}:
        raise ValueError("checked helper has a store outside its return slot and observation counter")
    if module.count(redundant[3]) != 1:
        raise ValueError("replace target is not unique")
    alias = f"  {redundant[1]} = add i64 {before[1]}, 0"
    optimized = module.replace(redundant[3], alias)
    changed_operand = module.replace(redundant[3], redundant[3].replace("i32 %d", "i32 %e"))
    return optimized, changed_operand, {"entry": next(iter(graph)), "checked": checked_name, "caller": caller_name,
        "first": before[0], "success": success, "failure": rejected, "reuse": redundant[0],
        "replace_true": differing[0], "disabled": disabled, "dividing_block": divides[0],
        "counter_store_block": counted[0], "reuse_dominators": sorted(dom[redundant[0]]),
        "original_instruction": redundant[3], "alias_instruction": alias}
