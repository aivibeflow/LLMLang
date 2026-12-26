import argparse
import collections
import gzip
import json
from pathlib import Path

def audit(archive, overlay):
    # Reconstruct incidence from original occurrences, not generator summary.
    assert overlay["revision"]==archive["revision"]
    expected=collections.Counter()
    wanted={}
    for original in archive["current_gaps"]:
        url=original["url"]
        assert url not in wanted
        wanted[url]=original["category"]
        for x in original["current_locations"]:
            expected[(url,x["path"],x["blob"],x["block_start_line"],x["kind"],x["fragment"])]+=1
    assert len(wanted)==726 and sum(expected.values())==1170
    current={}
    measured=collections.Counter()
    witness=collections.Counter()
    for url,status,points in overlay["rows"]:
        assert url not in current and status!="reachable" and points
        current[url]=status
        for d,line,kind,frag,n,last,heading,category,token,lineage in points:
            path,blob=overlay["documents"][d]
            key=(url,path,blob,line,kind,frag)
            assert key not in measured and 1<=line<=last and (heading is None or heading<=line)
            assert token=="literal_in_passage" or token.startswith("reference_definition_at_L")
            witness[token=="literal_in_passage"]+=n
            measured[key]=n
    assert current==wanted and measured==expected
    assert witness=={True:1145,False:25}
    prior={(x["url"],x["revision"],x["category"]) for x in archive["removed_historical_gaps"]}
    assert prior==set(map(tuple,overlay["historical_only"])) and len(prior)==7
    assert not ({x[0] for x in prior} & current.keys())
    assert set(map(tuple,overlay["documents"]))=={(x[1],x[2]) for x in measured}
    assert len(overlay["documents"])==262
    return {"requests":len(current),"occurrences":sum(measured.values()),"historical_only":len(prior)}

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("ledger")
    parser.add_argument("overlay")
    a=parser.parse_args()
    print(json.dumps(audit(json.loads(gzip.decompress(Path(a.ledger).read_bytes())),
                           json.loads(Path(a.overlay).read_text()))))
if __name__=="__main__":
    main()
