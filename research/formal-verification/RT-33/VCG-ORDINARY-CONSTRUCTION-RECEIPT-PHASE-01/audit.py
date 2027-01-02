"""Check clocks, real protocol counters, and selected exact receipt scopes."""
import argparse,json,re,statistics
from pathlib import Path
HERE=Path(__file__).resolve().parent
SUB=json.loads((HERE/"subject.json").read_bytes())
def n(x):return re.sub(r"\s+","",x)
def checks(values):
    return [part.removesuffix("\n") for v in values for part in v.split("(reset)\n")
            if "(check-sat)\n" in part]
def semantic(check):
    return {k:check[k] for k in ("implementation_hash","struct_impl_hash","rule_hash","status","check_boundary")}
def audit(data):
    assert len(data['pairs'])==6 and data["control"] is not None
    expected_rows=[('warmup',data['warmup'])]+[(f"pair{i}",x) for i,x in enumerate(data['pairs'])]+[("control",data["control"])]
    mode="real_certificate_tools" if data['tools']['certificates'] else "stock_verdict_only"
    walls={};diagnostics={}
    for key,pair in expected_rows:
        sc=pair['scope'];ids=sc['identities'];rule,=sc['rule']
        canonical=sc['function']['canonical_body'].replace('Record_'+ids["record"],'record::vcg_shelf_count::Shelf')
        assert n(canonical)==n(SUB['body']),canonical
        field_source=re.search(r"count\s*:\s*(\w+)\s*\}",canonical)[1]
        assert field_source=="amount"
        samples=[{field_source:x} for x in range(1<<8)]
        for i,given in enumerate(samples):
            emitted=given[field_source]
            assert (emitted, 0<=emitted<=SUB["upper"])==(i,True)
        proof={}; Phase={}
        for label in ("cold","warm"):
            rows=pair[label];lo=rows['monotonic_start_ns'];hi=rows['monotonic_end_ns'];outer=rows['outer_elapsed_raw_ns']
            assert 0<outer and 0<hi-lo and abs(outer-(hi-lo))<5_000_000
            assert rows['daemon_hwm_after_kib']>=rows['daemon_hwm_before_kib']>0
            response=rows['reply'];outerrep=response['report'];report=outerrep['report']
            assert outerrep['ok'] and report['status']=="VERIFIED"
            item,=report['state_construction_checks']
            proof[label]=semantic(item)
            assert (proof[label]['implementation_hash'],proof[label]['struct_impl_hash'],proof[label]['rule_hash'])==(ids["place"],ids["record"],rule['ruleHash'])
            stats=response['cache_stats'];q=checks(rows['solver_wire'])
            assert len(q)==stats['direct_z3_checks_started']
            goal=[r for r in q if '(assert (not (<= arg_0 255)))' in r]
            assert bool(goal)==(label=='cold')
            for r in goal:
                assert '(declare-const arg_0 Int)' in r and '(assert (>= arg_0 0))' in r and '(assert (<= arg_0 255))' in r,r
            g=[e['elapsed_ns'] for e in rows['journal'] if (e['category'],e['step'])==("generator","workspace obligations")]
            s=[e['elapsed_ns'] for e in rows['journal'] if (e['category'],e['step'])==("solver","Z3")]
            if key!="control":
                assert len(g)==(label=="cold") and len(s)==len(q)
                assert sum(g)+sum(s)<=hi-lo
            else:
                assert not g and not s and not rows['journal']
            assert all(lo<=e['start_ns']<=e['start_ns']+e['elapsed_ns']<=hi for e in rows['journal']+rows['child_journal'])
            assert rows['receipts_after']==pair['cold']['receipts_after']
            assert (len(rows['receipts_before'])==0)==(label=="cold")
            for e in rows['journal']:
                assert e['status']=="passed"
            cert=[e for e in rows['child_journal'] if e['tool']=="carcara" and e["entry"]==["check"]]
            export=[e for e in rows['child_journal'] if e['tool']=="cvc5" and e["entry"]==["--produce-proofs"]]
            if mode=="stock_verdict_only":
                assert not cert and not export and not item.get('checked_certificate') and not item.get('certificate_evidence')
                exact=[r for f in rows['receipts_after'] for r in f['rows'] if r.get("rule_hash")==proof[label]["rule_hash"] and r.get("implementation_hash")==proof[label]["implementation_hash"]]
                assert len(exact)==1 and exact[0]['status']=="VERIFIED"
                assert stats["verdicts"]==({"hits":0,"misses":2} if label=="cold" else {"hits":2,"misses":0}),stats
            else:
                assert len(cert)==1 and cert[0]["status"]==0,rows["child_journal"]
                assert item['certificate_evidence']['source']==("generated" if label=="cold" else "replayed"),item
                assert item['solver_check']==(label=="cold")
                assert stats["certificates"]==({"generated":1,"replayed":0} if label=="cold" else {"generated":0,"replayed":1})
                if label=="warm":
                    assert item["verification_run_reuse"]["source"]=="local" and item["verification_run_reuse"]["certificate_rechecked"]
                    assert not export
                else:assert len(export)==1 and export[0]["status"]==0
            assert not report.get('unsupported') and not response.get('failures')
            Phase[label]={"outer_ms":outer/1e6,"generation_ms":sum(g)/1e6 if g else None,
                          "encoding_ms":None,"z3_protocol_ms":sum(s)/1e6 if s else None,
                          "carcara_command_ms":cert[0]["elapsed_ns"]/1e6 if cert else None,
                          "carcara_command_hwm_kib":cert[0]["maxrss_kib"] if cert else None,
                          "cvc5_cmd_ms":export[0]["elapsed_ns"]/1e6 if export else None,
                          "endpoint_hwm_kib":rows['daemon_hwm_after_kib'],
                          "queries":len(q),"wire_bytes":[len(r.encode()) for r in q],
                          "assertion_bytes":[len(re.sub(r"^\(set-option :timeout \d+\)\n","",r).split("(check-sat)",1)[0].encode()) for r in q],
                          "receipts_bytes":[r['size'] for r in rows['receipts_after']],
                          "cache_stats":stats}
        assert proof['cold']==proof['warm']
        if mode!="stock_verdict_only":
            cold=pair['cold']['reply']['report']['report']['state_construction_checks'][0]
            warm=pair['warm']['reply']['report']['report']['state_construction_checks'][0]
            assert cold['checked_certificate']==warm['checked_certificate']
        diagnostics[key]=Phase
        if key.startswith("pair"):
            for phase,recs in Phase.items():
                for k,v in recs.items():
                    if isinstance(v,(int,float)):walls.setdefault(phase,{}).setdefault(k,[]).append(v)
    assert len({n(p['scope']['function']['canonical_body']) for _,p in expected_rows})==1
    ev={phase:{k:{"median":statistics.median(xs),"min":min(xs),"max":max(xs),"n":len(xs)} for k,xs in stats.items()} for phase,stats in walls.items()}
    return {"measurement":ev,"cases":diagnostics,"mode":mode,"independent_domain_rows":256}
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("raw",type=Path);a=p.parse_args()
    print(json.dumps(audit(json.loads(a.raw.read_bytes())),sort_keys=True))
