/* Compute line evidence from supplied Git blobs. Not a full Rust reachability analysis. */
function audit(bundle) {
 const lines = (s, pattern) => s.split("\n").flatMap((l,i)=>pattern.test(l)?[{line:i+1,source:l.trim()}]:[]);
 const output={};
 for(const [label,entry] of Object.entries(bundle)){
  const f=p=>entry.files[p].content;
  const lib=f("draft/src/server/lib.rs"), native=f("draft/src/server/native.rs");
  const scheduler=f("draft/src/server/native_local_tasks.rs");
  const traceTest=f("draft/build/server/tests/interval_trace.rs");
  const accountingTest=f("draft/build/server/tests/interval_accounting.rs");
  const ci=f(".github/workflows/llmlang-server-build.yml");
  const patterns={
    managed_scheduler_inclusion:lines(native,/include_str!\("native_local_tasks\.rs"\)/),
    ordinary_accounting_references:[
      ...lines(lib,/interval_accounting|interval_trace/).map(x=>({...x,file:"lib.rs"})),
      ...lines(native,/interval_accounting|interval_trace/).map(x=>({...x,file:"native.rs"})),
      ...lines(scheduler,/interval_accounting|interval_trace|ThreadCPUTime|CLOCK_THREAD_CPUTIME_ID/).map(x=>({...x,file:"native_local_tasks.rs"}))],
    trace_harness:lines(traceTest,/^\s*(?:#\[path.+interval_|mod interval_|include!\(|use rustix::time|let reading = clock_gettime)/),
    accounting_harness:lines(accountingTest,/interval_accounting\.rs/),
    ci_test_routes:lines(ci,/--test interval_accounting|--test interval_trace/),
    ledger_roles:lines(f("draft/src/server/interval_accounting.rs"),/struct Owner|struct Clock|fn delegate\(|enum Work|fn exact_cpu_ns|enum Event/),
    trace_roles:lines(f("draft/src/server/interval_trace.rs"),/enum Boundary|fn replay\(/)
  };
  if (["managed_scheduler_inclusion","accounting_harness","trace_harness","ci_test_routes","trace_roles","ledger_roles"].some(k=>!patterns[k].length)) throw new Error("Missing positive source control "+label);
  output[label]={commit:entry.commit,blobs:Object.fromEntries(Object.entries(entry.files).map(([k,v])=>[k,v.sha])),patterns};
 }
 return output;
}
if(typeof require==="function" && typeof module!=="undefined" && require.main===module){
 const input=JSON.parse(require("node:fs").readFileSync(process.argv[2],"utf8"));
 process.stdout.write(JSON.stringify(audit(input),null,2)+"\n");
}
