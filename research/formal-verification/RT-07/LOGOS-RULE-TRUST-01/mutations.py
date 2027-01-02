"""Produce single source-relative errors in an otherwise canonical wire."""
from copy import deepcopy
import json


def mutations(wire):
    base = json.loads(wire)
    result = {"exact":wire}

    def variant(label, edit):
        obj = deepcopy(base)
        edit(obj)
        result[label] = json.dumps(obj, sort_keys=True, separators=(",",":"))

    def split(obj, old, new, sort):
        obj["declarations"].append(dict(name=new, sort=sort))
        def visit(t):
            if t["op"] == "symbol" and t["atom"] == old:
                t["atom"] = new
                return True
            return any(visit(arg) for arg in t["args"])
        assert visit(obj["observations_differ"])

    def nonlinear(obj):
        def visit(t):
            if t["op"] == "mul":
                t["args"] = [dict(op="symbol", args=[], atom=name, sort="Int") for name in ("i_4_L","i_5_R")]
                return True
            return any(visit(arg) for arg in t["args"])
        assert visit(obj["observations_differ"])

    variant("wrong_factor",lambda obj:obj.update(factor="f_2"))
    variant("split_input",lambda obj:split(obj,"i_6","i_6_split","Bool"))
    variant("swap",lambda obj:obj.update(factor_left="i_5_R",factor_right="i_4_L"))
    variant("missing_state",lambda obj:obj.update(observation_contract='{"returned":"Int","state":[]}'))
    variant("split_initial_state",lambda obj:split(obj,"i_9","i_9_split","Int"))
    variant("nonlinear",nonlinear)
    variant("sort",lambda obj:obj["declarations"][0].update(sort="Real"))
    variant("operator",lambda obj:obj["factor_difference"].update(op="unknown"))
    variant("undeclared",lambda obj:obj["declarations"].pop())
    variant("duplicate",lambda obj:obj["declarations"].append(obj["declarations"][0]))
    assert len(set(result.values())) == len(result)
    return result
