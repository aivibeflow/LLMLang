"""Additional publication-test oracle for direct unsigned bound resolution.

This narrow profile requires the entire ordered assumption list, including
unused bounds. It grants no server verdict and cannot replace Carcara.
"""
import base64
from hashlib import sha256
import json
import re

FORMAT = "alethe/carcara-qf-lia-v1"


def need(test, what):
    if not test:
        raise ValueError(what)


def digest(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def query(widths, selected):
    """The constructor returns argument selected under an unsigned >= 0 rule."""
    need(type(widths) is tuple and 1 <= len(widths) <= 32
         and all(type(w) is int and w in (8, 16, 32, 64) for w in widths), "ranges")
    need(type(selected) is int and 0 <= selected < len(widths), "argument")
    lines = ["(set-logic QF_LIA)"]
    premises = []
    for i, w in enumerate(widths):
        lines.append(f"(declare-const arg_{i} Int)")
        bounds = [f"(>= arg_{i} 0)", f"(<= arg_{i} {2**w-1})"]
        premises.extend(bounds)
        lines.extend(f"(assert {term})" for term in bounds)
    premises.append(f"(not (>= arg_{selected} 0))")
    lines.extend([f"(assert {premises[-1]})", "(check-sat)", "(exit)"])
    return "\n".join(lines) + "\n", premises


def decode(cert):
    need(type(cert) is dict and set(cert) == {"format", "payload"}
         and cert["format"] == FORMAT, "format")
    encoded = cert["payload"]
    need(type(encoded) is str and 0 < len(encoded) <= 13332, "encoded size")
    data = base64.b64decode(encoded, validate=True)
    need(0 < len(data) < 10000 and base64.b64encode(data).decode() == encoded,
         "local publication size or encoding")
    return data


def resolve(data, premises):
    # Canonical cvc5 subset. No arbitrary S-expression recursion or alias chains.
    need(type(data) is bytes and 0 < len(data) < 10000, "size")
    lines = data.decode("ascii").split("\n")
    need(len(lines) == len(premises) + 2 and lines[-1] == "", "proof framing")
    units, names = {}, {}
    for expected, line in zip(premises, lines[:-2], strict=True):
        match = re.fullmatch(r"\(assume (a[0-9]{1,8}) (.+)\)", line)
        need(match is not None, "assumption")
        ref, expr = match.groups()
        need(ref not in units, "duplicate premise")
        named = re.fullmatch(r"\(! (.+) :named (@p_[0-9]{1,8})\)", expr)
        if named:
            expr, name = named.groups()
            need(name not in names, "duplicate alias")
        neg = re.fullmatch(r"\(not (@p_[0-9]{1,8})\)", expr)
        if neg:
            need(neg[1] in names, "unknown alias")
            expr = f"(not {names[neg[1]]})"
        need(expr == expected, "assumption or polarity")
        if named:
            names[name] = expr
        units[ref] = expr

    end = re.fullmatch(
        r"\(step t[0-9]{1,8} \(cl\) :rule resolution :premises "
        r"\((a[0-9]{1,8}) (a[0-9]{1,8})\) :args \((@p_[0-9]{1,8}) true\)\)", lines[-2])
    need(end is not None, "terminal resolution")
    pos, neg, pivot = end.groups()
    need(pos in units and neg in units and pivot in names, "missing reference")
    atom = names[pivot]
    need(units[pos] == atom and units[neg] == f"(not {atom})", "complementary units")
    return pos, neg, pivot


def verify(cert, profile, widths, selected, key):
    wire, premises = query(widths, selected)
    need(digest(["llmlang-certificate-query/v1", FORMAT, profile, wire]) == key, "query key")
    return resolve(decode(cert), premises)


def publication(manifest, identities, check, run, obligation, widths, selected):
    profile = [manifest["language_version"], manifest["language_component_registry_digest"]]
    key = check["certificate_query_digest"]
    need(check["certificate_evidence"]["query_digest"] == key
         and check["certificate_evidence"]["tools"]["format"] == FORMAT, "report key")
    need(check["status"] == run["status"] == "VERIFIED"
         and check["kind"] == "structure_construction"
         and check["check_boundary"] == "operation_exit"
         and check["contract_hash"] == identities["nonnegative"]
         and check["implementation_hash"] == identities["make"] == obligation["callerImplHash"]
         and check["struct_impl_hash"] == identities["account"] == obligation["structImplHash"],
         "construction")
    need(obligation["kind"] == "structure_contract_check", "obligation kind")
    row = dict(kind=obligation["kind"], caller_impl_hash=obligation["callerImplHash"],
               struct_impl_hash=obligation["structImplHash"],
               verification_context_hash=obligation["verificationContextHash"])
    need(run["obligationHash"] == obligation["obligationHash"] ==
         digest(["llmlang-verification-obligation/v1", row]), "obligation digest")
    need(run["certificate"] == check["checked_certificate"], "published bytes")
    return verify(run["certificate"], profile, widths, selected, key)
