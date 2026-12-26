"""Actual Outlines typed and separately authored handwritten schema sources."""
from pydantic import BaseModel,ConfigDict,Field
from outlines.types import JsonSchema
from outlines_core.json_schema import build_regex_from_schema

class Selection(BaseModel):
    model_config=ConfigDict(extra="forbid",strict=True)
    edge: str
    current: str

class Update(BaseModel):
    model_config=ConfigDict(extra="forbid",strict=True)
    edge: str
    endpoint: str
    events: list[str]=Field(min_length=2,max_length=2)

class Proposal(BaseModel):
    model_config=ConfigDict(extra="forbid",strict=True)
    job: str
    selection: Selection
    update: Update

def manual_outline():
    return {"type":"object","properties":{
        "job":{"type":"string"},
        "selection":{"type":"object","properties":{"edge":{"type":"string"},"current":{"type":"string"}},
                     "required":["edge","current"],"additionalProperties":False},
        "update":{"type":"object","properties":{"edge":{"type":"string"},"endpoint":{"type":"string"},
                                                "events":{"type":"array","items":{"type":"string"},"minItems":2,"maxItems":2}},
                  "required":["edge","endpoint","events"],"additionalProperties":False}},
        "required":["job","selection","update"],"additionalProperties":False}

def sources():
    return {"typed":JsonSchema(Proposal), "handwritten":JsonSchema(manual_outline())}

def patterns(s):
    return {k:build_regex_from_schema(v.schema,v.whitespace_pattern) for k,v in s.items()}
