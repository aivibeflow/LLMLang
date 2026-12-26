"""Two actual parsing routes; evaluation is intentionally not imported here."""
import json
from baml_client.sync_client import b
from baml_py.errors import BamlValidationError

def object_unique(pairs):
    out = dict(pairs)
    if len(out) != len(pairs):
        raise ValueError("duplicate-property")
    return out

def strict(raw):
    try:
        obj = json.loads(raw.decode("utf-8"), object_pairs_hook=object_unique)
    except ValueError as err:
        return {"value":None,"reason": "duplicate-property" if str(err)=="duplicate-property" else "invalid-json"}
    if (type(obj) is not dict or set(obj)!={"ticket","stages"}
        or type(obj["ticket"]) is not str or type(obj["stages"]) is not list):
        return {"value":None,"reason":"envelope-shape"}
    for stage in obj["stages"]:
        if (type(stage) is not dict or set(stage)!={"binding","scope","effects"}
            or any(type(stage[k]) is not str for k in ("binding","scope"))
            or type(stage["effects"]) is not list or not all(type(v) is str for v in stage["effects"])):
            return {"value":None,"reason":"stage-shape"}
    return {"value":obj,"reason":None}

def baml(raw):
    try:
        obj = b.parse.Propose(raw.decode("utf-8"))
    except BamlValidationError as err:
        return {"value":None,"reason":type(err).__name__}
    return {"value":obj.model_dump(),"reason":None}

def raw_witness(raw):
    """Read-only diagnostic witness; never used to admit strict-route replies."""
    exact = strict(raw)
    if exact["value"] is not None:
        return {"form":"strict-object","value":exact["value"]}
    stripped=raw.strip(b" \t\r\n")
    start,end=b"```json\n",b"\n```"
    if stripped.startswith(start) and stripped.endswith(end):
        interior = strict(stripped[len(start):-len(end)])
        if interior["value"] is not None:
            return {"form":"one-exact-json-fence","value":interior["value"]}
    return {"form":"no-unambiguous-projection","value":None}
