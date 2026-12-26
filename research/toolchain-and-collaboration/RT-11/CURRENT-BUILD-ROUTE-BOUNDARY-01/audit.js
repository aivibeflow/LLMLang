/* Line-oriented independent checks on pinned Rust source, not a Rust parser. */
function audit(bundle) {
    const scan = (s, re) => s.split("\n").flatMap((l,i)=>re.test(l)?[i+1]:[]);
    const slice = (s, start, stop) => {
        const a=s.indexOf(start), b=s.indexOf(stop,a+start.length);
        if(a<0 || b<a) throw new Error("missing function boundary "+start);
        return [s.slice(a,b),s.slice(0,a).split("\n").length-1];
    };
    const bias = (s, re, off) => scan(s,re).map(i=>i+off);
    const output={};
    for(const [label,row] of Object.entries(bundle)){
        const body = Object.fromEntries(Object.entries(row.files).map(([k,v])=>[k,v.content]));
        const l=body["draft/src/server/lib.rs"];
        const n=body["draft/src/server/native.rs"];
        const h=body["draft/src/server/http.rs"];
        const [build,bo]=slice(l,"    fn build(&self, args: Build)", "    fn store(");
        const [compile,co]=slice(n,"pub(super) fn compile(","\n}\n");
        const buildFields = l.match(/#\[serde\(deny_unknown_fields\)\]\s*struct Build \{([\s\S]*?)\n\}/);
        if(!buildFields) throw new Error("strict Build declaration missing");
        const fields = [...buildFields[1].matchAll(/^\s+([a-z_]+): /gm)].map(x=>x[1]);
        output[label]={
            commit: row.commit,
            blobs: Object.fromEntries(Object.entries(row.files).map(([k,v])=>[k,v.sha])),
            strict_build_fields: fields,
            locations: {
                public_tool: scan(body["draft/src/server/main.rs"], /^\s+"build_package",/),
                ordinary_dispatch: scan(l, /"build_package" => self\.build/),
                request_auth: scan(h,/if !authorized\(&headers/),
                request_dispatch: scan(h,/service\.dispatch\(session_id/),
                staging: bias(build,/tempdir_in|let staged =/,bo),
                lower: bias(build,/self\.native_output_for\(/,bo),
                compile: bias(build,/native::compile\(/,bo),
                published_receipt: bias(build,/"verification_status": "unchecked"/,bo),
                output_write: bias(build,/fs::rename\(|fs::write\(/,bo),
                output_names: bias(build,/^ *let (name|soname|destination|runtime|artifact|debug) = |format!\("libllmlang_/,bo),
                staged_archive: bias(compile,/c_abi::stage_archives\(/,co),
                generated_rust: bias(compile,/fs::write\(&source, &output\.source\)/,co),
                selected_compiler: bias(compile,/var_os\("RUSTC"\)|Command::new\(&rustc\)/,co),
                execute_compiler: bias(compile,/run_build_tool\(compiler/,co),
                cache_candidate_terms_in_build_compile: [
                  ...bias(build,/remote.?cache|cache.?hit|action.?result|result.?offer|builder.?authority/i,bo),
                  ...bias(compile,/remote.?cache|cache.?hit|action.?result|result.?offer|builder.?authority/i,co)
                ],
                archive_route: scan(body["draft/src/server/c_abi.rs"],/fn stage_archives\(|fn (validate|check)_(archive|static)|static_libraries|C import requires a regular static archive/),
            },
        };
    }
    return output;
}
if(typeof require==="function" && typeof module!=="undefined" && require.main===module){
    const input=JSON.parse(require("node:fs").readFileSync(process.argv[2],"utf8"));
    process.stdout.write(JSON.stringify(audit(input),null,2)+"\n");
}
