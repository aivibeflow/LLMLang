"""Selected local zip and exclusive pair consumers through ordinary MCP."""

from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess
import sys
from check_sum_calls import VERSION, apply, create, io, verify, publish, hashed, package_tables, digest
from check_linux_iterators import provider
from check_observation_calls import replay
from check_stdlib_search_selection import inventory, BASE, CORE, APP
from check_zip_calls import MIXED, SAME


def providers(c):
    ws = create(c, "stdlib")
    ids = {}
    for role in ["zip", "next", "position_iter"]:
        sig, src, rule = provider(role)
        provided = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=rule)])
        ws = apply(
            c,
            ws,
            role,
            ([VERSION] if not ids else []) + [provided, *io.public_function("stdlib", role, sig, src)],
        )
        ids[role] = (ws["identities"][role], ws["identities"]["plain"], ws["identities"][role + "_api"])
    for profile in [CORE, APP]:
        bindings = inventory(BASE / profile / "stdlib", ("x86_64", "linux"))["roles"]
        for role, triple in ids.items():
            binding = bindings["stdlib." + role]
            assert triple == (binding["selected"], binding["contract"], binding["interface"])
    return ws, ids


def name(types, search):
    return ("search_" if search else "second_") + "_".join(types).lower()


def caller(ids, types, search):
    a, b = types
    pair = f"Pair<{a},{b}>"
    params = f"left: Iterator<{a}>, right: IntoIterator<{b}>"

    def call(role, args, values):
        pin, contract, _ = ids[role]
        return f'call::<{args}>("{pin}", "{contract}", {values})'

    zip_call = call("zip", f"{a}, {b}", "left, right")
    if search:
        params += f", predicate: CallableMut<{pair},Bool>"
        result = "Option<USize>"
        tail = call("position_iter", pair, "pairs, predicate")
    else:
        result = f"Option<{pair}>"
        pull = call("next", pair, "pairs")
        tail = f"let previous = {pull}; {pull}"
    return io.linux_function(
        "stdlib", name(types, search), f"({params}) -> {result}", f"{{ let mut pairs = {zip_call}; {tail} }}"
    )


def controls(c, ws, ids):
    for search in [False, True]:
        role = "position_iter" if search else "next"
        other = "next" if search else "position_iter"
        fn, api, bind = caller(ids, MIXED[0], search)
        src = fn["canonical_body"]
        cases = []
        mutations = [
            (ids["zip"][0], "0" * 64),
            (ids[role][0], ids[other][0]),
            (ids[role][1], ids["zip"][1]),
            (ids["zip"][1], ids[role][1]),
            (ids[role][0], "0" * 64),
            ("ByteVec, I32", "I32, ByteVec"),
            ("::<ByteVec, I32>", ""),
            ("::<Pair<ByteVec,I32>>", ""),
            ("Pair<ByteVec,I32>", "Pair<I32,ByteVec>"),
            ("Pair<ByteVec,I32>", "ByteVec"),
            ("left, right", "right, left"),
            ("left, right", "left, left"),
            ("let mut pairs", "let pairs"),
            ("let mut pairs", "let mut left"),
            ("{ ", "{ let alias = &left; "),
            ("pairs =", "pairs = &"),
            ('", pairs', '", &mut pairs'),
            ('", pairs', '", left'),
        ]
        if search:
            mutations.extend(
                [
                    ("pairs, predicate", "pairs, pairs"),
                    ("pairs, predicate", "pairs, &mut predicate"),
                    ("{ ", "{ let saved = predicate; "),
                    ("; call", "; " + src.split("; ")[1][:-2] + "; call"),
                ]
            )
        else:
            mutations.extend(
                [
                    ("let previous", "let pairs"),
                    ("let previous", "let retained = &pairs; let previous"),
                    ("; call", "; drop(previous); call"),
                    ("; call", "; let copy = previous; call"),
                ]
            )
        for old, new in mutations:
            assert old in src
            cases.append([io.PLAIN, dict(fn, canonical_body=src.replace(old, new, 1)), api, bind])
        for old, new in [
            ("Pair<ByteVec,I32>", "Pair<I32,ByteVec>"),
            ("IntoIterator", "Iterator"),
            ("left: Iterator", "left: MutIterator"),
        ]:
            assert old in api["signature"]
            cases.append(
                [io.PLAIN, *io.linux_function("stdlib", "invalid", api["signature"].replace(old, new), src)]
            )
        # The local cursor is not a formal parameter of this caller.
        cases.append(
            [dict(io.PLAIN, rules=[dict(kind="ensures", predicate=provider(role)[2])]), fn, api, bind]
        )
        # Replace every occurrence, preserving the syntactically valid call
        # and using another actual implementation with its own contract.
        for field, replacement in [("zip", other), (role, other)]:
            wrong = caller(dict(ids, **{field: ids[replacement]}), MIXED[0], search)
            err = apply(c, ws, role + "wrong" + field, [io.PLAIN, *wrong], succeeds=False)
            assert "expected exact stdlib." + field in err["message"], err
        assert len(cases) == 26
        for i, ops in enumerate(cases):
            err = apply(c, ws, role + str(i), ops, succeeds=False)
            assert err["code"] in ["InvalidArguments", "ValidationFailed"], err


def author(c, ws, ids, batch):
    ops = [io.PLAIN]
    for types in batch:
        for search in [False, True]:
            ops.extend(caller(ids, types, search))
    stage = apply(c, ws, "batch" + name(batch[0], False), ops)
    ids.update(stage["identities"])
    report = verify(c, stage)["report"]["report"]["sequence_checks"]
    return publish(c, stage), report


def check(c, built, ids, report, batches):
    tables = package_tables(c, "stdlib")
    ledger = []
    expected = {r: [] for r in ["zip", "next", "position_iter"]}
    jobs = {j["implementation_hash"]: j for j in report if j["kind"] == "consume_local_zip"}
    assert len(jobs) == 4 * len(batches)
    for batch in batches:
        for types in batch:
            a, b = types
            for search in [False, True]:
                impl = ids[name(types, search)]
                job = jobs[impl]
                assert job["status"] == "VERIFIED" and job["contract_hash"] == ids["plain"]
                row = tables["functions"][impl]
                tree = row["semanticBody"]
                assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", tree)
                node = tree["body"]
                args = [list(types), [f"Pair<{a},{b}>"]]
                assert node["type_arguments"] == args
                assert node["cleanup"] == (["cursor"] if search else ["previous", "cursor"])
                keys = []
                for i, role in enumerate(["zip", "position_iter" if search else "next"]):
                    pin, contract, _ = ids[role]
                    expected[role].append(impl)
                    assert node["calls"][i] == dict(impl_hash=pin, required_contract_hash=contract)
                    ctx = {
                        k: built["build_inputs"][k]
                        for k in ["language_version", "language_component_registry_digest"]
                    }
                    ctx.update(
                        caller_provided_contract_hash=ids["plain"],
                        callee_provided_contract_hash=contract,
                        dependencies={},
                        type_arguments=args[i],
                    )
                    context = hashed("llmlang-verification-context/v1", ctx)
                    key = hashed(
                        "llmlang-verification-obligation/v1",
                        dict(
                            kind="call_compatibility",
                            caller_impl_hash=impl,
                            callee_impl_hash=pin,
                            caller_required_contract_hash=contract,
                            verification_context_hash=context,
                        ),
                    )
                    assert tables["verification_obligations"][key]["verificationContextHash"] == context
                    keys.append(key)
                    rule = next(
                        j["rule_hash"]
                        for j in report
                        if j["kind"] == "body_conformance" and j["implementation_hash"] == pin
                    )
                    assert job["iterator_providers"][i] == dict(
                        implementation_hash=pin, contract_hash=contract, rule_hash=rule
                    )
                sites = [{"edge": 0, "move": [0, 1], "capture": "cursor"}]
                if search:
                    sites.append({"edge": 1, "exclusive": "cursor", "move": [2], "return": "position"})
                else:
                    sites.extend(
                        [
                            {"edge": 1, "exclusive": "cursor", "move_to": "previous"},
                            {"edge": 1, "exclusive": "cursor", "return": "current"},
                        ]
                    )
                assert node["sites"] == sites and len(job["applications"]) == len(sites)
                hashes = []
                for i, site in enumerate(sites):
                    key = keys[site["edge"]]
                    h = hashed("zip-consumer-site/v1", impl, i, key, site)
                    assert job["applications"][i] == dict(
                        ordinal=i, obligation_hash=key, transition=site, site_hash=h
                    )
                    hashes.append(h)
                ledger.append([impl, row["bodyHash"], keys, hashes, job["iterator_providers"]])
    for role, callers in expected.items():
        pin, contract, _ = ids[role]
        checks = [j for j in report if j["implementation_hash"] == pin]
        assert sorted(j["kind"] for j in checks) == sorted(
            ["body_conformance", "public_refinement"] + ["call_refinement"] * len(callers)
        )
        assert sorted(j["caller_impl_hash"] for j in checks if j["kind"] == "call_refinement") == sorted(
            callers
        )
        assert all(j["status"] == "VERIFIED" and j["contract_hash"] == contract for j in checks)
    return ledger


def witness(work, built, store, extended):
    assert built["verification_status"] == "unchecked"
    names = [name(t, s) for t in (MIXED + SAME if extended else MIXED) for s in [False, True]]
    imports = "".join(f"use restored::{built['exports']['stdlib.'+n]} as {n};\n" for n in names)
    source = imports + r"""
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
use std::cell::RefCell;
static OWNER:[AtomicUsize;2]=[AtomicUsize::new(0),AtomicUsize::new(0)];
static DROPS:[AtomicUsize;2]=[AtomicUsize::new(0),AtomicUsize::new(0)];
struct Watch;
#[global_allocator] static ALLOCATOR:Watch=Watch;
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {System.alloc(l)}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){
        for i in 0..2 {
            if OWNER[i].compare_exchange(p as usize,0,SeqCst,SeqCst).is_ok() {
                DROPS[i].fetch_add(1,SeqCst);
            }
        }
        System.dealloc(p,l)
    }
}
fn main(){
    // Two possible left yields and two potential right responses. A left
    // miss must leave the next right response untouched.
    for mask in 0..16u32{
        let trace=RefCell::new(String::with_capacity(8));
        let mut live=[false;2];
        let mut items=std::array::from_fn::<_,2,_>(|i|{
            DROPS[i].store(0,SeqCst);
            live[i]=mask&(1<<i)!=0;
            live[i].then(||{
                let v=vec![42u8;13001];
                OWNER[i].store(v.as_ptr() as usize,SeqCst);
                v
            })
        }).into_iter();
        let mut right=[(mask&4!=0).then_some(-3),(mask&8!=0).then_some(7)].into_iter();
        let a=std::iter::from_fn(||{trace.borrow_mut().push('L');items.next().unwrap()});
        let b=std::iter::from_fn(||{trace.borrow_mut().push('R');right.next().unwrap()});
        let returned=second_bytevec_i32(a,b);
        let expected=[-3,7];
        let j=usize::from(live[0]);
        let hit=live[1] && mask&(4<<j)!=0;
        assert_eq!(returned.as_ref().map(|(_,x)|*x),hit.then_some(expected[j]));
        let log=match live{[true,true]=>"LRLR",[true,false]=>"LRL",[false,true]=>"LLR",_=>"LL"};
        assert_eq!(&*trace.borrow(),log);
        assert_eq!(DROPS[0].load(SeqCst),usize::from(live[0]));
        assert_eq!(DROPS[1].load(SeqCst),usize::from(live[1]&&!hit));
        if let Some((v,_))=&returned{assert_eq!(v.as_ptr() as usize,OWNER[1].load(SeqCst));}
        drop(returned);
        assert_eq!(DROPS[1].load(SeqCst),usize::from(live[1]));
    }
    let mut a=[4,5,6].into_iter();
    let mut b=[vec![1],vec![2],vec![3]].into_iter();
    assert_eq!(second_i32_bytevec(&mut a,&mut b),Some((5,vec![2])));
    assert_eq!((a.next(),b.next()),(Some(6),Some(vec![3])));
    // Vary each terminal case and the first accepted pair position.
    for stop in 0..=3usize {
        for short_left in [false,true] {
            let mut x=(0..if short_left {3}else{4}).map(|i|vec![i as u8]);
            let mut y=10..if short_left {14}else{13};
            let mut taken=Vec::new();
            let index=search_bytevec_i32(&mut x,&mut y,|p|{taken.push(p);taken.len()==stop+1});
            assert_eq!(index,(stop<3).then_some(stop as u64));
            let n=(stop+1).min(3);
            assert_eq!(taken,(0..n).map(|j|(vec![j as u8],10+j as i32)).collect::<Vec<_>>());
            assert_eq!(x.len(),(if short_left{3}else{4})-n-usize::from(stop==3&&!short_left));
            assert_eq!(y.len(),(if short_left{4}else{3})-n);
        }
    }
    let mut events=[Some(1),None,Some(3)].into_iter();
    let mut a=std::iter::from_fn(||events.next().unwrap());
    let mut b=[vec![7],vec![8]].into_iter();
    let mut saved=vec![];
    assert_eq!(search_i32_bytevec(&mut a,&mut b,|p|{saved.push(p);false}),None);
    assert_eq!(saved,[(1,vec![7])]);
    assert_eq!(search_i32_bytevec(&mut a,&mut b,|p|{saved.push(p);true}),Some(0));
    assert_eq!(saved,[(1,vec![7]),(3,vec![8])]);
"""
    if extended:
        source += r"""
    for search in [false,true]{
        let a=vec![1];let b=vec![1];let addresses=(a.as_ptr(),b.as_ptr());
        let left=[vec![0],a].into_iter();let right=[vec![0],b];
        let (x,y)=if search{
            let mut pairs=vec![];
            assert_eq!(search_bytevec_bytevec(left,right,|p|{pairs.push(p);pairs.len()==2}),Some(1));
            pairs.pop().unwrap()
        }else{second_bytevec_bytevec(left,right).unwrap()};
        assert_eq!((x.as_ptr(),y.as_ptr()),addresses);
    }
    assert_eq!(second_i32_i32([4,5].into_iter(),[6,7]),Some((5,7)));
    assert_eq!(search_i32_i32([4,5].into_iter(),[6,7],|p|p==(5,7)),Some(1));
"""
    exe = io.compile_witness(
        work, built, "O3" if store == "sqlite" else "O0", "consumer" + str(int(extended)), source + "}\n"
    )
    subprocess.run([exe], check=True, timeout=30)


def run(server, work, store):
    ledger = replay(server, work, store, providers, controls, author, check, witness, MIXED, SAME)
    assert ledger[0][1] == ledger[1][1][:4]
    assert len({k for row in ledger[1][1] for k in row[2]}) == 16
    assert len({h for row in ledger[1][1] for h in row[3]}) == 20
    print(store, [r[0] for r in ledger], hashed("zip-consumer", ledger))
    return ledger


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ["file", "sqlite"]]
        assert results[0] == results[1]
        assert (
            hashed("zip-consumer", results[0])
            == "ee45b36fe970b90f3ae7cf0be06238bdd94e83b987d495ab14c6ddb954b96003"
        )
