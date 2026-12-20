"""Author exact old/new pricing and checkout functions and retain the real call edge."""
import json
import re
import runpy

from case_storage import HERE

REFERENCE = runpy.run_path(str(HERE.parent / "T14-POLICY-CUTOVER-01/run.py"))
PRICE = REFERENCE["PRICE"]
BODIES = json.loads((HERE / "bodies.json").read_bytes())


def expand(name, substitutions):
    body = BODIES[name]["canonicalBody"]
    for field, value in substitutions.items():
        body = body.replace(f"@{field}@", str(value))
    return body


def old(client):
    rebate, pins = PRICE["provider"](client, "base")
    wk = PRICE["consumer"](client, "checkout", "1", pins)
    proof = PRICE["observe"](client, wk)
    assert proof["status"] == "VERIFIED"
    PRICE["check_call"](proof, wk["identities"]["function"], pins)
    caller = PRICE["commit"](client, wk, "1")
    return [rebate, caller], {"provider": pins, "checkout": wk["identities"], "call": proof["calls"]}


def replacement(client, spec, older):
    fee = spec.get("fee", 0)
    cutoff, divisor = spec.get("cutoff", 1500), spec.get("divisor", 12)
    if cutoff == 1500 and divisor == 12:
        source, rules = REFERENCE["NEW_SOURCE"], REFERENCE["NEW_CONTRACT"]
    else:
        cap = 250 * divisor
        crossover = 150 * divisor
        source = expand("parameterized_rebate", {"THRESHOLD": cutoff, "DIVISOR": divisor, "CAP_GROSS": cap})
        rules = (
            f"member or gross >= {cutoff} or result == 0",
            f"member or gross < {cutoff} or result == 150",
            f"not member or gross < {cap} or result == 250",
            f"not member or gross < {cutoff} or gross >= {crossover} or gross >= {cap} or result == 150",
            f"not member or gross >= {cap} or (gross >= {cutoff} and gross < {crossover}) "
            f"or ({divisor} * result <= gross and gross < {divisor} * (result + 1))",
        )
    provider = client.call("create_package", {"name": "pricing", "language_version": PRICE["VERSION"]})
    edited = PRICE["change"](client, provider, "replacement", [
        PRICE["edition"]("2"), *PRICE["declaration"]("pricing", "rebate", PRICE["REBATE_SIGNATURE"],
                                                    source, PRICE["REBATE_DOMAIN"], rules)])
    pinned = edited["identities"]
    assert PRICE["observe"](client, edited)["status"] == "VERIFIED"
    published = client.call("commit_workspace", PRICE["scope"](edited))
    consumer = client.call("create_package", {"name": "checkout", "language_version": PRICE["VERSION"]})
    _, signature, precondition, caller_text = PRICE["CONSUMERS"]["checkout"]
    if fee:
        caller_text = expand("fee_checkout", {"FEE": fee})
    amount = f"(unit * quantity + {fee} - result)" if fee else "(unit * quantity - result)"
    replacements = {"gross": "(unit * quantity)", "result": amount}
    post = tuple(re.sub(r"\b(gross|result)\b", lambda token: replacements[token[0]], clause) for clause in rules)

    def operations(exact):
        return [PRICE["edition"]("2"), PRICE["select"]("2"), *PRICE["declaration"](
            "checkout", "quote", signature, PRICE["pinned_body"](caller_text, exact), precondition, post)]

    stale = PRICE["change"](client, consumer, "stale", operations(older["provider"]), succeeds=False)
    assert stale["code"] == "ValidationFailed"
    applied = PRICE["change"](client, consumer, "exact", operations(pinned))
    verified = PRICE["observe"](client, applied)
    assert verified["status"] == "VERIFIED"
    PRICE["check_call"](verified, applied["identities"]["function"], pinned)
    checkout = PRICE["commit"](client, applied, "2")
    return [published, checkout], {"provider": pinned, "checkout": applied["identities"],
                                  "call": verified["calls"], "stale": stale["code"], "status": verified["status"]}
