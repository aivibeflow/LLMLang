"""Checks derived from original records, independent of the archived runners."""
from collections import Counter
from hashlib import sha256
from io import BytesIO
from itertools import product
import json
import struct
import tarfile

CHECKED={
    '39.1':'Bind document rosters and exact parent, workflow, artifact metadata and count arithmetic',
    '39.2':'Difference of named Python tests, no decoder execution',
    '107.1':'Join 1170 occurrence coordinates to archived URL outcomes and separate passage versus definition witnesses',
    '119.1':'Recount archived gaps by URL and occurrence, no network status inferred',
    '139.1':'Compare 264 named edges and old versus later DEP-074',
    '146.1':'Decode sections and segment coverage directly from archived ELF and flash images',
    '146.2':'Recompute digest insertion, zero range and factory capacity on all three pairs',
    '152.1':'Join four disjoint queues and earlier seven, preserve two open targets',
    '161.1':'Check 48 adjudicated IDs against successive remainders',
    '173.1':'Verify 66 prior claim anchors and support identities',
    '184.1':'Join the 50 claim rows to the 13 warning lists and count missed groups',
    '205.1':'Reclassify disposition counts across all 376 source fields',
    '207.1':'Resolve final 42 original keys against first two passes',
    '208.1':'Check second 86 fields by original receipt, field, label and digest',
    '209.1':'Check initial 61 fields without substituting equal-content paths',
    '214.1':'Reconcile all 189 producer entries with exact historical path checks in full mode',
    '225.1':'Check 322 pair population, cue associations and endpoint sets',
    '226.1':'Confirm first 47 identities and outstanding IDs',
    '227.1':'Check 151 scope decisions against remaining 76',
    '231.1':'Verify compression arithmetic and seven separate pair identities',
    '233.1':'Match archived FFI slice digests and exact earlier assignments',
    '239.1':'Match translation slice digests and exact earlier assignments',
    '241.1':'Verify 41 prior anchors, retain absent support',
    '256.1':'Recalculate unordered pair count with short exclusions',
    '261.1':'Verify 53 prior anchors and support identities',
    '267.1':'Verify 49 prior anchors and support identities',
    '274.1':'Recount all archive requests and negative-input masking',
    '276.1':'Reconstruct both ordered traces and verdicts for every preregistered cell',
    '282.1':'Count unique feature pairs and separate group assessments',
    '286.1':'Rebuild 12 by 12 subject cross product',
    '286.2':'Classify all four projections from separate subject records',
    '290.1':'Recount 3920 comparison outcomes from the 784 retained controls',
    '296.3':'Reconstruct the 62208-coordinate product and regroup statuses and reasons',
    '297.2':'Count C4 refusal and earlier writes in 4608 omission observations',
    '298.1':'Verify six subset denominators and full-order scalar agreement',
    '301.1':'Recount structural keep and unresolved or conflicting rebind by profile',
    '303.3':'Recompute both demand totals from cell exclusions, not native execution'}


def sha(b):
    return sha256(b).hexdigest()


def attribution(read):
    j=read(39)
    records=read(39,'remote.json')
    sizes=[]
    for pin,r in j['link_attribution']['observations'].items():
        roster=records['document_rosters'][pin]['documents']
        assert len({x['path'] for x in roster})==len(roster)==sum(r['document_counts'].values())
        assert records['merge_commits'][pin]['parents']==[r['first_parent'],r['workflow_head']]
        assert records['runs'][str(r['run_id'])]['head_sha']==r['workflow_head']
        artifact=records['artifacts'][str(r['artifact_id'])]
        assert artifact['head_sha']==r['workflow_head'] and artifact['run']==r['run_id']
        assert artifact['digest']==r['artifact_digest_metadata'] and not r['raw_scan_reproduced']
        v=r['reported']
        assert v['accepted']+v['excluded']+v['errors']==v['occurrences']
        sizes.append((len(roster),v['occurrences'],v['errors']))
    assert sorted(sizes)==[(256,2890,82),(256,2891,82),(256,2891,82),(288,3142,82)]
    q=j['qf_lia']
    suites=sorted([set(row['tests']) for row in q['python_focused'].values()],key=len)
    assert list(map(len,suites))==[27,30,30] and suites[1]==suites[2]
    assert suites[1]-suites[0]==set(q['added_in_30'])
    c=read(119,'citations-summary.json')
    gaps=read(119,'citations.json.gz')['current_gaps']
    assert len(gaps)==len({r['url'] for r in gaps})==726
    urls=Counter(r['category'] for r in gaps)
    occurrences=Counter(r['category'] for r in gaps for _ in r['current_locations'])
    assert urls['transport_error']==678 and occurrences['transport_error']==1094
    assert urls+Counter(reachable=590)==c['current_url_dispositions']
    assert occurrences+Counter(reachable=1443)==c['current_occurrence_dispositions']
    assert sum(urls.values())+590==c['current_urls']==1316
    assert sum(occurrences.values())+1443==c['current_occurrences']==2613
    assert sum(bool(r.get('exact_old_coordinate_count')) for r in gaps)==622
    citation_map(read,gaps)


def relations(read):
    j=read(225)['detailed']
    universe={r['ordinal']:set(r['paths']) for r in j}
    assert len(universe)==len(j)==322
    assert sum(len(r['cues']) for r in j)==335
    for r in j:
        for c in r['cues']:
            assert universe[r['ordinal']]=={c[k]['path'] for k in ('source','target')}
    remaining=set(universe)
    for i,count in [(226,47),(161,48),(227,151),(152,76)]:
        part=read(i)
        rows=part['adjudications']
        ids={r['ordinal'] for r in rows}
        assert len(ids)==len(rows)==count and ids<=remaining
        assert all(r['finding'] for r in rows)
        if i in (227,152):
            for r in rows:
                assert universe[r['ordinal']]=={r[k]['path'] for k in ('source','target')}
        remaining-=ids
        assert remaining==set(part.get('remaining_ordinals',[]))
    assert {r['ordinal'] for r in rows if r['status']=='open'}==set(part['open_ordinals'])=={88,89}
    old={r['ordinal'] for r in read(231)['pairs']}
    assert len(old)==7 and not old.intersection(universe)
    assert round(100*(1-898718/1655680),2)==45.72
    pairs=read(256)
    n=len(pairs['documents'])-len(pairs['minimum_length_exclusions'])
    assert n==1413 and n*(n-1)//2==pairs['compared_pairs']==997578


def producers(read):
    def key(row):
        return tuple(row[k] for k in ('receipt','field','label','sha256'))
    original=read(205)
    rows=original['results']
    assert len(rows)==376 and Counter(r['disposition'] for r in rows)==original['after']
    pool={key(r) for r in rows if r['disposition']=='content-candidates'}
    assert len(pool)==189
    records=[]
    for number,n in [(209,61),(208,86),(207,42)]:
        j=read(number)
        cohort=j['fields']
        ids=set(map(key,cohort))
        assert len(ids)==len(cohort)==n and ids<=pool
        pool-=ids
        for row in cohort:
            records.append([row.get('input_revision',j['archived_tree']),row['verified_producer_path'],*key(row)])
    assert not pool
    return records


def prior_claims(read,index,batch,base):
    roster={r[1]:r for r in index if r[4]!='metadata'}
    counts={}
    for i,n in [(173,66),(241,41),(261,53),(267,49)]:
        j=read(i,'claims.json')
        sources=j['reports']
        blobs=batch([base+':'+s['path'] for s in sources if s['path'] in roster])
        assert len(j['claims'])==n
        missing=0
        for c in j['claims']:
            subject=sources[c['document']]
            p=subject['path']
            oid,b=blobs[base+':'+p]
            assert subject['blob']==oid==roster[p][2]
            span=c['start'],c['end']
            assert c['anchor'] in '\n'.join(b.decode().splitlines()[span[0]-1:span[1]])
            assert any(rid==c.get('id',c.get('claim_id')) and (a,z)==span for _,rid,a,z in roster[p][6])
            assert all(c[k] for k in ['check','claim','limits','falsifier','affected'])
            support=c['support']
            if not support:
                missing+=1
                continue
            path,oid=(support['path'],support['blob']) if isinstance(support,dict) else support
            assert roster[path][2]==oid
        counts[str(i)]=[n,missing]
    for i,k in [(233,'source_scopes'),(239,'ledger')]:
        studies=read(i)[k]
        subjects=batch([base+':'+s['path'] for s in studies if s['path'] in roster])
        n=0
        for s in studies:
            p=s['path']
            oid,b=subjects[base+':'+p]
            assert oid==roster[p][2]==s['blob']
            for c in s['claims']:
                a,z=c['lines']
                assert sha('\n'.join(b.decode().splitlines()[a-1:z]).encode())==c['slice_sha256']
                assert any([c['id'],a,z]==r[1:] for r in roster[p][6])
                n+=1
        counts[str(i)]=[n,None]
    return counts


def image_pair(members,r,label):
    elf=members['mcu_dma_replay.elf']
    image=members['mcu_dma_replay.bin']
    table=members['partition-table.bin']
    def word(data,offset):
        return int.from_bytes(data[offset:offset+4],'little')
    assert word(elf,24)==word(image,4)==0x40081320 and image[1]==6
    flash={}
    start=24
    for i in range(image[1]):
        addr,size=word(image,start),word(image,start+4)
        start+=8
        for j in range(size):
            assert addr+j not in flash
            flash[addr+j]=start+j
        start+=size
    assert len(image)==192512 and flash[0x3ffb176c]==0xc66c
    assert image[0xc66c:0xc66c+72]==bytes(72)
    assert image[176:208].hex()==sha(elf)==r['elf_image']['app_descriptor_field']['value']
    assert flash[0x3f4000b0]==176
    sections=word(elf,32)
    stride,count=struct.unpack_from('<HH',elf,46)
    changed=[]
    spans=[]
    for i in range(count):
        at=sections+i*stride
        kind,flags,address,offset,length=struct.unpack_from('<5I',elf,at+4)
        if flags&2 and kind!=8 and length:
            spans.append((address,length))
            for j in range(length):
                if elf[offset+j]!=image[flash[address+j]]:
                    changed.append(address+j)
    assert len(spans)==7 and sum(n for _,n in spans)==192397
    assert sorted(changed)==sorted(r['elf_image']['mismatch_addresses'])
    assert len(changed)==(31 if label=='fresh-locked' else 32)
    assert all(0x3f4000b0<=x<0x3f4000d0 for x in changed)
    assert any(a<=0x3ffb176c and a+n>=0x3ffb17b4 for a,n in spans)
    factory,=[i for i in range(0,len(table),32) if table[i:i+4]==b'\xaa\x50\0\0']
    assert word(table,factory+4)==65536
    assert word(table,factory+8)-len(image)==r['partition']['unused_partition_bytes']==856064


def images(read,batch,base):
    j=read(146)['matched_pairs']
    assert set(j)=={'37','91','fresh-locked'}
    for label,r in j.items():
        path=base+':research/runtime-and-systems/RT-37/ESP32-DMA-SDK-LINK-01/sdk-artifacts-'+label+'.tar.gz'
        oid,b=batch([path])[path]
        assert r['identities']['archive']==dict(git_blob=oid,sha256=sha(b))
        with tarfile.open(fileobj=BytesIO(b),mode='r:gz') as t:
            data={m.name.split('/')[-1]:t.extractfile(m).read() for m in t if m.isfile()}
        assert len(data)==7
        assert r['identities']['member_identities']=={k:dict(bytes=len(v),sha256=sha(v)) for k,v in data.items()}
        image_pair(data,r,label)


def observation(coord,mutants):
    pair,caps,selector,offer,builder,policy,profile=coord
    if profile in {'plan','actor-unimplemented'}:
        return ['no-implementation']
    request=sum(pair)
    if mutants and builder=='wrap-negative':
        request%=256
    before=[[],[0,0]]
    if request>255:
        return ['overflow-before-reservation',0,*before]
    if request>min(caps):
        return ['capacity-refusal',request,*before]
    if offer!='same':
        return [{'unrecorded':'missing-binding-receipt','different':'binding-refusal'}[offer],request,*before]
    delivered=request if selector=='full' else min(3,request)
    physical=delivered if selector=='short' else request
    charge=delivered
    if mutants:
        charge={'requested-negative':request,'logical':delivered,'physical-negative':physical}[policy]
    events=[['reserve',request,request],['read',selector,request],['public',delivered],
            ['settle',charge,charge],['release',1]]
    return ['terminal',request,physical,delivered,255-physical,events,[charge,charge]]


def checked_read(read):
    axes=read(276,'preregister.json')['axes']
    summary=read(276)
    cells=read(276,'cells.json.gz')
    expected={json.dumps(x) for x in product(*(axes[key] for key in summary['exact_axes']))}
    assert len(expected)==len(cells)==8640
    assert sha(json.dumps(cells,sort_keys=True,separators=(',',':')).encode())==summary['ledger_sha256']
    observed=Counter()
    for row in cells:
        coord=row['coordinates']
        key=json.dumps(coord)
        assert key in expected
        expected.remove(key)
        x,y=observation(coord,False),observation(coord,True)
        assert x==row['expected'] and y==row['sample']
        if x[0] in ('missing-binding-receipt','no-implementation'):
            outcome='unresolved'
        elif x!=y or x[0]=='binding-refusal':
            outcome='conflicting'
        else:
            outcome='compatible'
        assert outcome==row['outcome']
        observed[outcome]+=1
    assert observed==summary['counts']==dict(compatible=2484,conflicting=1368,unresolved=4788)
    assert sum(r['sample'][0]=='terminal' for r in cells)==684
    assert sum(r['reason']=='wrong_settlement_basis' for r in cells)==36


def synthesis(read):
    archive=read(274)
    choices=archive['candidate_decisions']
    assert len({(r['strategy'],r['request'],r['candidate']) for r in choices})==len(choices)==63
    for strategy,counts in archive['scenario_counts'].items():
        assert Counter(r['decision'] for r in choices if r['strategy']==strategy)==counts
    wrong=[r for r in choices if r['decision']=='reuse_different']
    assert len(wrong)==6 and all(r['strategy']=='archive_omitting' and
        r['observations']==dict(all_sampled_abi=False,negative_abi_only=True,whole_elf=False) for r in wrong)
    features=read(282)
    names={r['feature'] for r in features['assessments']}
    assert len(names)==len(features['assessments'])==144
    sets=[frozenset(r['features']) for r in features['interactions']]
    assert all(len(s)>=2 and s<=names for s in sets)
    pairs={s for s in sets if len(s)==2}
    assert len(pairs)==18 and len(sets)==44
    assert len(names)*(len(names)-1)//2-len(pairs)==features['coverage']['pairs_default_unresolved']==10278
    backend=read(286)
    inputs=backend['subjects']
    joins=backend['joins']
    assert len(joins)==144 and {(r['left'],r['right']) for r in joins}==set(product(inputs,repeat=2))
    for scope,n in dict(finite=144,warm=52,origin=6,exact_loaded=24).items():
        counts=Counter()
        for row in joins:
            x,y=(inputs[row[k]][scope] for k in ('left','right'))
            status='missing-evidence' if None in (x,y) else 'bounded-match' if x==y else 'incompatible-context'
            assert row[scope]==status
            counts[status]+=1
        assert counts==backend['summary'][scope] and counts['bounded-match']==n
    mat=read(301)['matrix']
    assert len(mat)==len({(r['profile'],r['mutation'],r['continuity']) for r in mat})==84
    assert all(r['keep_composed_admission'].startswith('unresolved-') for r in mat)
    for p in read(301)['counts']['profiles']:
        assert Counter(r['rebind'] for r in mat if r['profile']==p)=={
            'conflicts-with-finite-required-contract':9,'unresolved-semantics-and-admission':12}
    wire=read(303,'evidence.json.gz')
    assert len(wire['classes'])==len({tuple(r['cell']) for r in wire['classes']})==360
    for key,n in wire['admitted'].items():
        assert sum(not r['without_support'][key] for r in wire['classes'])==n
    assert set(wire['admitted'].values())=={84,2}


def edge_counts(b):
    edges={}
    for line in b.decode().splitlines():
        if line.startswith('| DEP-'):
            _,name,ends,relation,*_=map(str.strip,line.split('|'))
            assert name not in edges
            edges[name]=(ends,relation)
    assert set(edges)=={f'DEP-{n:03}' for n in range(1,265)}
    return edges


def run(read,files,batch,base,index):
    attribution(read)
    relations(read)
    images(read,batch,base)
    checked_read(read)
    synthesis(read)
    screen(read)
    raw_comparisons(read,files)
    assert edge_counts(files['RESEARCH-DEPENDENCY-MAP.md'])['DEP-074'][1]=='Constrains'
    return dict(historical_producers=producers(read),
                prior_total_and_without_support=prior_claims(read,index,batch,base))


def citation_map(read,gaps):
    c=read(107,'claims.json')
    before=Counter((r['url'],r['category'],loc['path'],loc['blob'],loc['block_start_line'],loc['kind'],loc['fragment'])
                   for r in gaps for loc in r['current_locations'])
    after=Counter()
    lineage=Counter()
    witnesses=Counter()
    for url,category,locations in c['rows']:
        for doc,a,kind,frag,n,z,heading,role,witness,state in locations:
            assert a<=z and n==1
            after[url,category,*c['documents'][doc],a,kind,frag]+=1
            lineage[state]+=1
            witnesses[witness.split('_at_L')[0]]+=1
    assert after==before and len(after)==1170
    assert lineage==dict(unchanged=1022,changed_or_new=140,unobserved=8)
    assert witnesses==dict(literal_in_passage=1145,reference_definition=25)


def screen(read):
    cohort=read(184)['census']
    structure=read(184,'structure.json')['reports']
    warnings={r['path']:r['warnings'] for r in structure}
    rows=cohort['claims']
    assert len(warnings)==13 and len(rows)==50
    assert sum(map(len,warnings.values()))==72
    assert sum(not w for w in warnings.values())==3
    assert sum(not warnings[r['path']] for r in rows)==12
    assert Counter(r['class'] for r in rows)==cohort['claim_classes']


def raw_comparisons(read,files):
    import gzip
    from math import comb
    root='planning-and-synthesis/'
    raw=files[root+'OWNED-EFFECT-ROLLBACK-01/observations.jsonl']
    j=read(290)
    assert sha(raw)==j['raw_sha256']
    cases=list(map(json.loads,raw.splitlines()))
    assert len({tuple(r['input']) for r in cases})==len(cases)==784
    for k,n in [('c2_native_owned_state',0),('c4_resuming_handler',0),('c2_omit_release_event',392),
                ('c4_omit_release_event',392),('c4_discard_failed_owner',196)]:
        assert sum(r[k]!=r['independent'] for r in cases)==j['outcomes'][k]['mismatches']==n
    j=read(296,'summary.json')
    counts=Counter()
    reasons=Counter()
    with gzip.GzipFile(fileobj=BytesIO(files[root+'TYPED-SETTLEMENT-SPACE-01/raw.jsonl.gz'])) as stream:
        axes=json.loads(next(stream))['axes']
        expected=set(product(*axes.values()))
        assert len(expected)==62208
        for line in stream:
            r=json.loads(line)
            coord=tuple(r['coordinate'])
            assert coord in expected
            expected.remove(coord)
            counts[r['status']]+=1
            reasons[r['reason']]+=1
    assert not expected and reasons==j['by_reason'] and counts==j['by_status']
    assert counts=={'outside-fixture':13824,'model-admitted':3424,'conflict':37664,'unavailable':7296}
    assert reasons['premature-publication']==1536
    controls=read(297,'raw.json.gz')['effect_controls']
    assert len(controls)==768
    handlers=[(key,item['handler']) for test in controls.values() for key,item in test.items()]
    assert Counter(h['disposition'] for k,h in handlers)==dict(refused=3924,identical=684)
    assert sum('write' in h['prior_effects'] for k,h in handlers if k=='settle' and h['disposition']=='refused')==288
    demands=read(298)['demands']
    for i in range(1,7):
        cells=[r for r in demands if r['scope_size']==i]
        assert all(r['full_outcomes']==i for r in cells)
        assert sum(r['cases'] for r in cells)==768*comb(6,i)
    assert sum(r['cases'] for r in demands if r['scope_size']==6 and r['scalar_outcomes']==1)==480
