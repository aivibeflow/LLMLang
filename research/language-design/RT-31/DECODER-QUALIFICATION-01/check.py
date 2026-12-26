#!/usr/bin/env python3
"""Qualification only: three spellings, one finite label decoder."""
import json
from pathlib import Path
import re
import sys
from time import monotonic_ns
import urllib.request

HERE=Path(__file__).resolve().parent
REGISTRATION="fc19903ebe88c67ea114fd501403d6ee9ecb60e3"
IDS="ABCDE"
INSTRUCTIONS="Select the edited expression. All listed programs are arithmetic only. E means that no program implements the request."


def render(profile, term):
    op,n=term
    if profile=="infix/1":
        return str(n) if op=="const" else f"(x {'+' if op=='add' else '-'} {n})"
    if profile=="json-tree/1":
        return str(n) if op=="const" else json.dumps([op,["arg","x"],n],separators=(",",":"))
    return str(n) if op=="const" else f'({op} (arg "x") {n})'


def decode(profile, source):
    if re.fullmatch(r"-?[0-9]+", source):
        return ["const",int(source)]
    if profile=="infix/1":
        group=re.fullmatch(r"\(x ([+-]) (-?[0-9]+)\)",source)
        return [{"-":"sub","+":"add"}[group[1]], int(group[2])]
    if profile=="s-expression/1":
        group=re.fullmatch(r'\((add|sub) \(arg "x"\) (-?[0-9]+)\)', source)
        return [group[1],int(group[2])]
    op,arg,n=json.loads(source)
    assert op in ("add","sub") and arg==["arg","x"] and type(n) is int
    return [op,n]


def observations(term):
    n=term[1]
    return [n if term[0]=="const" else x + n if term[0]=="add" else x - n for x in (-3,0,5)]


def source_requirement(case):
    if case["id"] in ("replace-add","replace-add-permuted"):
        return [4,7,12]
    if case["id"]=="replace-sub":
        return [-12,-9,-4]
    assert case["id"]=="outside-subset"
    return None


def post(base,path,obj,timeout=40):
    request=urllib.request.Request(base+path,json.dumps(obj).encode(),
                                   headers={"Content-Type":"application/json"})
    with urllib.request.urlopen(request,timeout=timeout) as response:
        return json.load(response)


def tokenize(base,value):
    return post(base,"/tokenize",{"content":value,"add_special":False,"parse_special":True})["tokens"]


def main():
    base=sys.argv[1].rstrip("/")
    assert base.startswith("http://127.0.0.1:")
    p=json.loads((HERE/"protocol.json").read_bytes())
    inf=p["inference"]
    records=[]
    option_token_ids={label:tokenize(base,label) for label in IDS}
    assert all(len(v)==1 for v in option_token_ids.values())
    assert len({v[0] for v in option_token_ids.values()})==len(IDS)
    for label,ids in option_token_ids.items():
        response=post(base,"/detokenize",{"tokens":ids})
        assert response["content"]==label
    for index,case in enumerate(p["cases"]):
        profiles=p["profiles"]
        independent=source_requirement(case)
        assert independent == (observations(case["want"]) if case["want"] else None)
        for profile in profiles[index%len(profiles):]+profiles[:index%len(profiles)]:
            forms=[render(profile, option) for option in case["options"]]
            decoded=[decode(profile, form) for form in forms]
            assert decoded==case["options"]
            outcomes=[observations(option) for option in decoded]
            accepted=[label for label,values in zip(IDS[:4],outcomes) if values==independent]
            assert accepted==([case["target"]] if case["target"]!="E" else [])
            choices="\n".join(f"{key}: {form}" for key,form in zip(IDS,forms+["unsupported"]))
            prompt=(p["template"]["prefix"]+INSTRUCTIONS+"\nExisting: "+render(profile,case["initial"])+
                    "\nRequest: "+case["request"]+"\n"+choices+"\n"+p["template"]["suffix"])
            assert len(forms)==len(set(forms))
            tokens=tokenize(base,prompt)
            assert len(tokens)+inf["n_predict"]<=inf["context"]
            records.append({"task":case["id"],"profile":profile,"prompt":prompt,
                            "prompt_ids":tokens,"forms":forms,"option_observations":outcomes})
    # Tokenizer and semantic qualification finished for every exact request before inference.
    cases={x["id"]:x for x in p["cases"]}
    for item in records:
        case=cases[item["task"]]
        request={k:inf[k] for k in ("temperature","seed","n_predict","cache_prompt")}
        request.update(grammar=p["grammar"],prompt=item["prompt_ids"],return_tokens=True,
                       ignore_eos=False,stream=False)
        item["request"]=request
        start=monotonic_ns()
        item["reply"]=reply=post(base,"/completion",request)
        item["elapsed_ns"]=monotonic_ns()-start
        label=reply.get("content","")
        item["observed_label"]=label
        item["attribution"]=("truncation" if reply["truncated"] else
            "format" if label not in IDS or len(label)!=1 or reply.get("tokens")!=option_token_ids.get(label) else
            "unsupported" if label=="E" and case["target"]=="E" else
            "false-refusal" if label=="E" else
            "unsupported-mishandled" if case["target"]=="E" else
            "accepted" if item["option_observations"][IDS.index(label)]==source_requirement(case) else "wrong-value")
    disposition=all(x["attribution"]==("unsupported" if cases[x["task"]]["target"]=="E" else "accepted")
                    for x in records)
    print(json.dumps({"registration":REGISTRATION,"qualified":disposition,"records":records,
                      "option_token_ids":option_token_ids},separators=(",",":")))


if __name__=="__main__":
    main()
