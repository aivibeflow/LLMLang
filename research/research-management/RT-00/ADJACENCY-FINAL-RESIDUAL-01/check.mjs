export function check(v) {
  const root="build/bazel/remote/execution/v2/remote_execution.proto";
  const reached=new Set(), arcs=new Set(), work=[root];
  while(work.length){
    const p=work.pop(); if(reached.has(p))continue;
    const input=v.inputs[p];
    if(!input||!Array.isArray(input.imports)) throw new Error("unresolved input");
    reached.add(p);
    for(const use of input.imports){
      const arc=JSON.stringify([p,use]);
      if(arcs.has(arc))throw new Error("duplicate import");
      arcs.add(arc); work.push(use);
    }
  }
  if(reached.size!==15||arcs.size!==23||v.inputs[root].imports.length!==8||
     reached.size!==Object.keys(v.inputs).length||v.protoc.file_descriptors!==reached.size)
    throw new Error("archive graph does not match the declared closure");
  const controls=Object.entries(v.protoc.omission_controls);
  if(controls.length!==3||controls.some(([p,x])=>!reached.has(p)||x.exit<=0||x.missing_import_reported!==true))
    throw new Error("wrong reported omission status");
  return {root_direct:8,files:reached.size,non_root_files:reached.size-1,edges:arcs.size,archived_omissions:controls.length};
}
import {execFileSync} from "node:child_process";
const value=JSON.parse(execFileSync("git",["show","153976c60f209f761da543f3a8b7e3e3760287f9:research/research-management/RT-00/REAPI-IMPORT-CLOSURE-01/evidence.json"],{encoding:"utf8"}));
console.log(JSON.stringify(check(value),null,2));
