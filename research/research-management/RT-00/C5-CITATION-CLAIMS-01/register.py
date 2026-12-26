import argparse
import base64, collections, gzip, hashlib, json, os, re, subprocess, sys
from urllib.parse import unquote, urlsplit
DATA = None
FALLBACK = {}
APPLICABILITY = "153976c60f209f761da543f3a8b7e3e3760287f9"
def obj(repo, sha):
    if sha in FALLBACK:
        return FALLBACK[sha]
    return subprocess.check_output(["git", "-C", repo, "cat-file", "blob", sha], env={**os.environ,"GIT_NO_LAZY_FETCH":"1"})
def raw_key(x):
    return tuple(x[k] for k in ("path","blob","block_start_line","kind","fragment"))
def source_hash(b):
    return hashlib.sha1(f"blob {len(b)}\0".encode()+b).hexdigest()
def expected_identity(data):
    return {(r["url"], *raw_key(x)): n for r in data["current_gaps"] for x0,n in collections.Counter(map(raw_key,r["current_locations"])).items() for x in [dict(zip(("path","blob","block_start_line","kind","fragment"),x0))]}
def passage(lines, start):
    heading = [(i+1,m.group(1).strip()) for i,l in enumerate(lines[:start]) if (m:=re.match(r"^\s{0,3}#{1,6}\s+(.+?)\s*#*\s*$",l))]
    h = heading[-1] if heading else (None,None)
    end = start
    s=lines[start-1]
    if not re.match(r"^\s*(?:[|#]|<(?:https?://)|\[.+\]:)",s):
        while end<len(lines) and lines[end].strip():
            if re.match(r"^\s*(?:[|#]|[-+*]\s|\d+[.)]\s|\[.+\]:|```|~~~)",lines[end]): break
            end += 1
    section=(h[1] or "").casefold()
    if re.search(r"reference|bibliograph|citation|sources?|источники|литература|ссылки",section):
        use="reference_section"
    elif re.search(r"evidence|reproduc|benchmark|measurement|receipt|provenance|результат|доказательств|воспроизвод",section):
        use="evidence_or_reproduction_context"
    elif s.lstrip().startswith("|"):
        use="comparison_or_inventory_row"
    elif re.match(r"^\s*[-+*]\s|^\s*\d+[.)]\s",s):
        use="local_list_entry"
    else:
        use="local_prose_or_heading"
    return end,h,use
def token_witness(lines,start,end,url,fragment):
    parts=urlsplit(url)
    no_slash = url[:-1] if url.endswith("/") and parts.path == "/" and not parts.query else url
    tests={unquote(url),unquote(no_slash)}
    frag="#"+unquote(fragment) if fragment else ""
    def contains(s):
        s=unquote(s)
        return any(re.search(re.escape(u+frag)+r"(?=$|[\s=>)\]}<`.,;!*])",s) for u in tests)
    for n in range(start,end+1):
        if contains(lines[n-1]): return "literal_in_passage"
    for n,l in enumerate(lines,1):
        if re.match(r"^\s*\[.+\]:",l) and contains(l): return f"reference_definition_at_L{n}"
    if contains("\n".join(lines[start-1:end])): return "literal_in_passage"
    return "retained_parser_coordinate"
def generate(repo):
    by_path = {}
    archive = DATA["current_gaps"]
    for r in archive:
        for x in r["current_locations"]:
            if x["path"] in by_path: assert by_path[x["path"]][0] == x["blob"]
            else:
                b = obj(repo,x["blob"])
                assert x["path"].startswith("research/") and not re.search(r"secret|answer.key|organizer",x["path"],re.I)
                assert source_hash(b)==x["blob"]
                by_path[x["path"]] = (x["blob"],b.decode("utf8").splitlines())
    roster=[]
    for r in archive:
        u=r["url"]
        obs=r.get("observation")
        inherited=set(map(raw_key,obs["original_locations"])) if obs else set()
        cs=collections.Counter(map(raw_key,r["current_locations"]))
        assert sum(n for k,n in cs.items() if k in inherited)==r.get("exact_old_coordinate_count",0)
        items=[]
        for (path,blob,start,kind,fragment),n in sorted(cs.items()):
            lines=by_path[path][1]; assert 0<start<=len(lines)
            end,(hline,_),use=passage(lines,start)
            items.append((path,blob,start,kind,fragment,n,end,hline,use,
                          token_witness(lines,start,end,u,fragment),
                          "unchanged" if (path,blob,start,kind,fragment) in inherited else ("changed_or_new" if obs else "unobserved")))
        roster.append((u,r["category"],items))
    return roster
def audit(rows, data):
    assert len(rows)==726 and len({u for u,_,_ in rows})==726
    actual={}
    archive={r["url"]: r["category"] for r in data["current_gaps"]}
    assert {u:s for u,s,_ in rows}==archive
    for u,s,items in rows:
        assert s!="reachable" and not urlsplit(u).fragment and items
        for item in items:
            path,blob,start,kind,frag,n,end,hline,use,w,obs=item
            k=(u,path,blob,start,kind,frag)
            assert k not in actual and n>0 and end>=start and (hline is None or hline<=start)
            assert obs in {"unchanged","changed_or_new","unobserved"}
            actual[k]=n
    assert actual==expected_identity(data)
    assert sum(actual.values())==1170
    normalized_cases=len({(u,p,b,l,k,f) for u,p,b,l,k,f in actual})
    return normalized_cases
def main():
    global DATA, FALLBACK
    parser=argparse.ArgumentParser(description="Register local claim passages for the frozen citation gap cohort.")
    parser.add_argument("repo")
    parser.add_argument("ledger")
    parser.add_argument("--fallback-base64", default="{}", help="Optional locally retained exact blob bytes JSON, keyed by Git object")
    parser.add_argument("--git-ledger-blob", default=None, help="Read a retained gzip as an exact Git blob rather than a materialized file")
    a=parser.parse_args()
    FALLBACK={k:base64.b64decode(v) for k,v in json.loads(a.fallback_base64).items()}
    raw=obj(a.repo,a.git_ledger_blob) if a.git_ledger_blob else __import__("pathlib").Path(a.ledger).read_bytes()
    assert source_hash(raw)=="d9ae0918b230a5ad5f573ef57088994f14071a04"
    DATA=json.loads(gzip.decompress(raw))
    rows=generate(a.repo); unique=audit(rows,DATA)
    import copy
    def negative(edit):
        modified=copy.deepcopy(rows)
        edit(modified)
        try: audit(modified,DATA)
        except AssertionError: return True
        raise AssertionError("mutant passed")
    def fragment_edit(rows):
        i,j=next((i,j) for i,row in enumerate(rows) for j,x in enumerate(row[2]) if x[4])
        cell=list(rows[i][2][j]); cell[4]=""; rows[i][2][j]=cell
    def promotion(rows):
        u,s,x=rows[0];rows[0]=(u,"reachable",x)
    neg={"omitted":negative(lambda a:a.pop()),"duplicate_coordinate":negative(lambda a:a[0][2].append(a[0][2][0])),
         "fragment_flattened":negative(fragment_edit),"false_freshness_promotion":negative(promotion)}
    literals=collections.Counter(x[9] if not x[9].startswith("reference_definition") else "reference_definition" for _,_,cs in rows for x in cs)
    evidence={"revision":DATA["revision"],"historical_only":[[x["url"],x["revision"],x["category"]] for x in DATA["removed_historical_gaps"]],
     "rows":rows,"summary":{"urls":len(rows),"unique_occurrence_coordinates":unique,"occurrences":sum(x[5] for _,_,cs in rows for x in cs),
      "distinct_documents":len({x[0] for _,_,cs in rows for x in cs}),"passage_categories":dict(collections.Counter(x[8] for _,_,cs in rows for x in cs)),
      "occurrence_lineage":dict(collections.Counter(x[10] for _,_,cs in rows for x in cs)),"witnesses":dict(literals),"controls":neg}}
    print(json.dumps(compact(a.repo,evidence),ensure_ascii=False,separators=(",",":")))

def tree(repo, revision, paths):
    out=subprocess.check_output(["git","-C",repo,"ls-tree","-rz",revision,"--",*paths])
    return {line.split("\t",1)[1]:line.split("\t",1)[0].split()[2]
            for line in out.decode("utf8").rstrip("\0").split("\0") if line}

def compact(repo, evidence):
    # Compare both Git trees independently of the archived path-to-blob table.
    records=evidence["rows"]
    docs=sorted({(x[0],x[1]) for _,_,xs in records for x in xs})
    paths=[d[0] for d in docs]
    assert len(paths)==len(set(paths))==262
    assert tree(repo,evidence["revision"],paths)==dict(docs)
    current=tree(repo,APPLICABILITY,paths)
    assert set(current)==set(paths)
    indices={d:i for i,d in enumerate(docs)}
    deltas=[]
    for d in docs:
        if current[d[0]]==d[1]: continue
        a=obj(repo,d[1]); b=obj(repo,current[d[0]])
        assert source_hash(b)==current[d[0]]
        old=a.decode().splitlines(); new=b.decode().splitlines()
        xs=[x for _,_,cs in records for x in cs if x[0:2]==d]
        for x in xs:
            start=x[2]; end=x[6]
            assert old[start-1:end]==new[start-1:end],(d,start,end)
        urls=lambda bb: collections.Counter(re.findall(rb"https?://[^\\s<>\"{}()]+",bb))
        assert urls(a)==urls(b)
        deltas.append([indices[d],current[d[0]], sorted({x[2] for x in xs})])
    assert len(deltas)==2
    evidence["documents"]=docs
    evidence["applicability_revision"]=APPLICABILITY
    evidence["applicability_changed_documents_same_passages"]=deltas
    evidence["rows"]=[[u,s,[[indices[x[:2]],*x[2:]] for x in xs]] for u,s,xs in records]
    evidence["columns"]=["doc_index","block_start","kind","fragment","archived_count","passage_last","preceding_heading_line","local_use_category","raw_witness","historical_coordinate_relation"]
    return evidence

if __name__ == "__main__":
    main()
