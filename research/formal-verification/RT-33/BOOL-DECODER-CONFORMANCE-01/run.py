#!/usr/bin/env python3
"""Build the exact dependency-free stock Boolean decoder/checker slice."""
import argparse, hashlib, json, pathlib, re, subprocess, tempfile

ap=argparse.ArgumentParser()
ap.add_argument("--source", required=True, type=pathlib.Path)
ap.add_argument("--rustc", required=True, type=pathlib.Path)
ap.add_argument("--protocol", type=pathlib.Path, default=pathlib.Path(__file__).with_name("protocol.json"))
a=ap.parse_args()
b=a.source.read_bytes()
p=json.loads(a.protocol.read_text())
git_blob=subprocess.check_output(["git","hash-object","--no-filters",str(a.source)],text=True).strip()
assert git_blob==p["source_blob"],(git_blob,p["source_blob"])
source=b.decode("utf-8")
const=[re.search(rf"(?m)^const {name}: usize = [^;]+;",source)[0] for name in ("MAX_VARIABLES","MAX_INPUT")]
first=source.index("enum Term {")
end=source.index("\npub(super) fn key(",first)
stock=source[first:end]
driver=r'''
fn main() {
    let mut args=std::env::args().skip(1);
    let wire=args.next().unwrap();
    let proof_arg=args.next().unwrap();
    let key="a".repeat(64);
    let mut bytes=key.as_bytes().to_vec();
    if !proof_arg.is_empty() {
        bytes.extend(proof_arg.split(',').map(|x| x.parse::<u8>().unwrap()));
    }
    let result=Query::parse(&wire);
    match result {
        None => print!("0 0 NA"),
        Some(q) => {
            let checked=u8::from(q.check(&key,&bytes));
            let issue=q.issue(&key).map(|p| p[64..].iter().map(u8::to_string).collect::<Vec<_>>().join(","));
            print!("1 {} {}", checked, issue.as_deref().unwrap_or("NA"));
        }
    }
}
'''
base="(declare-const x Bool)(assert x)(assert (not x))"
def fixture(name):
    if name=="x-contradiction": return base
    if name=="x-twice": return "(declare-const x Bool)(assert x)(assert x)"
    if name=="square-close": return base[:-1]+"]"
    if name=="missing-close": return base[:-1]
    if name=="undeclared": return "(declare-const x Bool)(assert x)(assert (not z))"
    if name.startswith("bounded:"):
        n=int(name.split(":")[1])
        return "".join(f"(declare-const x{i} Bool)" for i in range(n))+"(assert false)"
    if name.startswith("padded:"): return base.ljust(int(name.split(":")[1]))
    raise ValueError(name)
def proof(value):
    if value.startswith("zeros:"): return ",".join(["0"]*int(value.split(":")[1]))
    return value
def sha(data): return hashlib.sha256(data).hexdigest()
a.rustc=a.rustc.resolve(strict=True)
obs={"source_commit":p["source_commit"],"source_blob":git_blob,"source_sha256":sha(b),
     "extracted_sha256":sha(stock.encode()),"rustc_sha256":sha(a.rustc.read_bytes()),
     "rustc_version":subprocess.check_output([a.rustc,"-vV"],text=True),"runs":[]}
with tempfile.TemporaryDirectory() as d:
    d=pathlib.Path(d)
    rs=d/"check.rs"
    exe=d/"check"
    rs.write_text("use std::collections::BTreeMap;\n"+"\n".join(const)+"\n"+stock+driver)
    for opt in ("0","3"):
        cmd=[a.rustc,"--edition=2021","-C","opt-level="+opt,rs,"-o",exe]
        subprocess.run(cmd,check=True,timeout=30)
        for case in p["roster"]:
            wire=fixture(case["fixture"])
            payload=proof(case["proof"])
            output=subprocess.check_output([exe,wire,payload],text=True,timeout=3)
            obs["runs"].append({"opt":opt,"id":case["id"],"wire":wire,"proof":payload,"stdout":output})
print(json.dumps(obs,indent=2))
