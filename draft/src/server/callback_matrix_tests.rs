// One ordinary package pair per input kind. Each C provider calls both
// the local and imported target for every result kind, in ABI slot order.
use super::*;
use std::process::Command;

const TYPES: [&str; 9] = ["Bool","I8","I16","I32","I64","U8","U16","U32","U64"];
const POLICIES: [(&str, &str); 2] = [
    ("archive","static_library_only"), ("dynamic","shared_library_only")
];

fn scalar(kind: &str) -> &'static str {
    llmlang_spg::c_scalar_type(kind).unwrap().0
}

// Use a high byte of each result. The imported implementation returns the
// opposite mapping so swapping same-signature callbacks is observable.
fn values(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "Bool" => ("false","true"),
        "I8" => ("2","119"),
        "I16" => ("3","32000"),
        "I32" => ("4","2000000000"),
        "I64" => ("5","8000000000000000000"),
        "U8" => ("6","249"),
        "U16" => ("7","65000"),
        "U32" => ("8","4000000000"),
        "U64" => ("9","16000000000000000000"),
        _ => unreachable!(),
    }
}

fn literal(kind: &str, number: &str) -> String {
    if kind == "Bool" { number.into() } else { format!("{number}{}", kind.to_ascii_lowercase()) }
}

fn scalar_body(input: &str, output: &str, imported: bool) -> String {
    let (low, high) = values(output);
    let (a, b) = if imported { (high, low) } else { (low, high) };
    let condition = if input == "Bool" { "value".into() } else { format!("value == {}", literal(input,"1")) };
    format!("{{ if {condition} {{ return {}; }} else {{ return {}; }} }}",
        literal(output,a), literal(output,b))
}

fn signature(input: &str) -> String {
    let mut parameters = vec![format!("n: {input}")];
    for output in TYPES {
        for origin in ["local","remote"] {
            parameters.push(format!("{origin}_{output}: CFunction<{input},{output}>"));
        }
    }
    format!("unsafe ({}) -> CFunction<{input},Bool>", parameters.join(", "))
}

fn provider(directory: &std::path::Path, input: &str, name: &str) {
    let ty = scalar(input);
    let mut parameters = vec![format!("{ty} n")];
    let mut checks = String::new();
    for output in TYPES {
        let (a,b) = values(output);
        let suffix = if output == "U64" { "ULL" } else { "" };
        for (origin, one, zero) in [("local",a,b), ("remote",b,a)] {
            let cb = format!("{origin}_{output}");
            parameters.push(format!("{} (*{cb})({ty})",scalar(output)));
            checks.push_str(&format!(
                "if (!{cb} || {cb}(n) != (n ? {one}{suffix} : {zero}{suffix})) return 0;\n"));
        }
    }
    let chosen = if name == "archive" { "local_Bool" } else { "remote_Bool" };
    let source = directory.join(format!("{name}.c"));
    fs::write(&source,format!("#include <stdint.h>\n#include <stdbool.h>\n\
        typedef bool (*Fn)({ty});\nFn matrix_{name}({}) {{\n{checks}return {chosen};\n}}",parameters.join(", "))).unwrap();
    let object = directory.join(format!("{name}.o"));
    assert!(Command::new("cc").args(["-Werror","-fPIC","-c"]).arg(source).arg("-o")
        .arg(&object).status().unwrap().success());
    let mut command = if name == "archive" {
        let mut cmd = Command::new("ar");
        cmd.arg("rcs").arg(directory.join("libmatrix_archive.a")).arg(object);
        cmd
    } else {
        let mut cmd = Command::new("cc");
        cmd.arg("-shared").arg(object).arg("-o").arg(directory.join("libmatrix_dynamic.so"));
        cmd
    };
    assert!(command.status().unwrap().success());
}

fn edit(server: &mut Server, workspace: &Value, key: &str, ops: Vec<Value>) -> Result<Value> {
    server.call("apply_change_set", json!({"workspace_id":workspace["workspace_id"],
        "expected_revision":workspace["revision"],"idempotency_key":key,"operations":ops}))
}

fn publish(server: &mut Server, workspace: &Value) -> Result<Value> {
    let scope = json!({"workspace_id":workspace["workspace_id"],"expected_revision":workspace["revision"]});
    let report = server.call("verify_workspace",scope.clone())?;
    assert_eq!(report["report"]["ok"],true,"{}",report["failures"]);
    server.call("commit_workspace",scope)?;
    Ok(report)
}

fn start(server: &mut Server, owner: &str) -> Result<Value> {
    server.call("create_package",json!({"name":owner,"unified":true,
        "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION}))
}

fn matrix(input: &str) -> Result<()> {
    let state = private_state_directory();
    let mut server = Server::open(state.path())?;
    let dir = state.path().join("native-libraries/linux-x86_64");
    fs::create_dir_all(&dir)?;
    let base = || vec![json!({"op":"put_contract","id":"plain","rules":[]}),
        json!({"op":"set_version","version":"1","expected_version":null})];
    let compute = |output:&str| json!({"op":"put_interface","id":format!("api_{output}"),
        "name":format!("vendor.compute_{output}"),"signature":format!("(value: {input}) -> {output}"),
        "public_contract":{"local":"plain"}});
    let foreign = |name:&str| json!({"op":"put_interface","id":format!("api_{name}"),
        "name":format!("vendor.matrix_{name}"),"signature":signature(input),"public_contract":{"local":"plain"}});
    let vendor = start(&mut server,"vendor")?;
    let mut ops = base();
    for output in TYPES {
        ops.extend([compute(output),
            json!({"op":"put_function","id":output,"signature":format!("(value: {input}) -> {output}"),
                "canonical_body":scalar_body(input,output,true),"provided_contract":{"local":"plain"}}),
            json!({"op":"bind","interface":{"local":format!("api_{output}")},
                "implementation":{"local":output},"expected_implementation":null})]);
    }
    for (name,policy) in POLICIES {
        provider(&dir,input,name);
        let lib = format!("matrix_{name}");
        ops.extend([json!({"op":"put_import","library":lib,"type":policy}),foreign(name),
            json!({"op":"put_function","id":name,"signature":signature(input),
                "canonical_body":{"foreign":{"library":lib,"symbol":lib,"type":policy,"callingConvention":"C"}},
                "provided_contract":{"local":"plain"},"arch":"x86_64","os":"linux"}),
            json!({"op":"bind","interface":{"local":format!("api_{name}")},"implementation":{"local":name},
                "expected_implementation":null,"arch":"x86_64","os":"linux"})]);
    }
    let vendor = edit(&mut server,&vendor,"vendor",ops)?;
    publish(&mut server,&vendor)?;
    let version = Server::unified_version_hash(server.active_unified("vendor")?.unwrap().1)?.to_owned();
    let client = start(&mut server,"client")?;
    let mut ops = base();
    ops.push(json!({"op":"put_import","library":"vendor","type":"native_package","version":version}));
    ops.extend(TYPES.map(compute));
    ops.extend(POLICIES.map(|(name,_)| foreign(name)));
    let retained = edit(&mut server,&client,"requirements",ops)?;
    let plain = retained["identities"]["plain"].as_str().unwrap();
    let mut ops = vec![];
    for output in TYPES {
        ops.extend([
            json!({"op":"put_function","id":output,"signature":format!("(value: {input}) -> {output}"),
                "canonical_body":scalar_body(input,output,false),"provided_contract":plain}),
            json!({"op":"put_function","id":format!("apply_{output}"),
                "signature":format!(r#"(x: {input}, cb: Callable<(value: {input}) -> {output}, "{plain}">) -> {output}"#),
                "canonical_body":"{ cb(x) }","provided_contract":plain})]);
    }
    let defs = edit(&mut server,&retained,"definitions",ops)?;
    let mut ops = vec![];
    for output in TYPES {
        let apply = defs["identities"][format!("apply_{output}")].as_str().unwrap();
        let leaf = defs["identities"][output].as_str().unwrap();
        for target in [format!(r#"call("{leaf}", "{plain}", v)"#), format!("vendor::compute_{output}(v)")] {
            ops.push(json!({"op":"put_function","id":format!("app_{}",ops.len()),
                "signature":format!("(x: {input}) -> {output}"),"provided_contract":plain,
                "canonical_body":format!(r#"{{ call("{apply}", "{plain}", x, |v| {target}) }}"#)}));
        }
    }
    let apps = edit(&mut server,&defs,"applications",ops)?;
    let mut args = vec!["n".to_owned()];
    for i in 0..18 {
        let hash = apps["identities"][format!("app_{i}")].as_str().unwrap();
        args.push(format!(r#"CFunction(|v| call("{hash}", "{plain}", v))"#));
    }
    let mut ops = vec![];
    let sig = format!("unsafe (n: {input}) -> CFunction<{input},Bool>");
    for (name,_) in POLICIES {
        ops.extend([
            json!({"op":"put_function","id":name,"signature":sig,"arch":"x86_64","os":"linux",
                "canonical_body":format!("{{ return unsafe {{ vendor::matrix_{name}({}) }}; }}",args.join(", ")),
                "provided_contract":plain}),
            json!({"op":"put_interface","id":format!("out_{name}"),"signature":sig,
                "name":format!("client.run_{name}"),"public_contract":plain}),
            json!({"op":"bind","interface":{"local":format!("out_{name}")},"implementation":{"local":name},
                "expected_implementation":null,"arch":"x86_64","os":"linux"}),
            json!({"op":"put_export","interface":{"local":format!("out_{name}")},
                "declaration":{"abi":"linux-x86_64-sysv","symbol":format!("llmlang_c_{name}")}})]);
    }
    let staged = edit(&mut server,&apps,"bound",ops)?;
    let report = publish(&mut server,&staged)?;
    let mut expected = Vec::new();
    for check in report["dependency_upgrade"]["checks"].as_array().unwrap() {
        let proof = &check["implementation_proof"];
        if let Some(receipt) = proof.get("native_resolution") {
            assert_eq!(receipt["owners"]["vendor"],version);
            let slots = proof["checked_callback"].as_array().unwrap();
            assert_eq!(slots.len(),18);
            for (i,slot) in slots.iter().enumerate() {
                assert_eq!(slot["abi"]["slot"],json!({"parameter":i+1}));
                assert_eq!(slot["application"]["impl_hash"],apps["identities"][format!("app_{i}")]);
            }
            expected.push(receipt.clone());
        }
    }
    assert_eq!(expected.len(),2);
    expected.sort_by_key(|r|r["impl_hash"].as_str().unwrap().to_owned());
    let args = json!({"package_name":"client","target":"linux-x86_64","artifact_kind":"c_shared",
        "expected_native_resolutions":expected});
    let built = server.call("build_package",args.clone())?;
    let mut stale = args;
    stale["expected_native_resolutions"][0]["contract"]["callbacks"].as_array_mut().unwrap().swap(15,16);
    assert_eq!(server.call("build_package",stale).unwrap_err().code,"MissingDependency");
    let source = dir.join("client.c");
    let binary = dir.join("client");
    fs::write(&source,format!("int main(void){{for (int n=0; n<=1; ++n) {{
        bool (*a)({ty})=llmlang_c_archive(n), (*b)({ty})=llmlang_c_dynamic(n);
        if(!a || !b || a(1) || !a(0) || !b(1) || b(0)) return 1;
    }} return 0; }}",ty=scalar(input)))?;
    assert!(Command::new("cc").args(["-Werror","-include"]).arg(built["header"].as_str().unwrap())
        .arg(source).arg(built["artifact"].as_str().unwrap()).arg("-o").arg(&binary).status()?.success());
    assert!(Command::new(binary).status()?.success(),"{input}");
    Ok(())
}

macro_rules! rows {
    ($($name:ident => $kind:literal),*) => {$(
        #[test]
        fn $name() -> Result<()> { matrix($kind) }
    )*};
}
rows!(matrix_bool=>"Bool",matrix_i8=>"I8",matrix_i16=>"I16",matrix_i32=>"I32",matrix_i64=>"I64",
      matrix_u8=>"U8",matrix_u16=>"U16",matrix_u32=>"U32",matrix_u64=>"U64");

// Exercise two different closed sites with the same C prototype. The
// imported target uses a distinct signature pin (parameter name).
fn pointer_matrix(kind: &str, c_type: &str, local: &str) -> Result<()> {
    let state = private_state_directory();
    let mut server = Server::open_with_store(state.path(),StateStore::File)?;
    let dir = state.path().join("native-libraries/linux-x86_64");
    fs::create_dir_all(&dir)?;
    let cb = format!("CFunction<{kind},{kind}>");
    let foreign = format!("unsafe (a: {cb}, b: {cb}, n: {kind}) -> {cb}");
    let api = format!("unsafe (n: {kind}) -> {cb}");
    let unary = |arg:&str| format!("unsafe ({arg}: {kind}) -> {kind}");
    let base = || vec![json!({"op":"put_contract","id":"plain","rules":[]}),
        json!({"op":"set_version","version":"1","expected_version":null}),
        json!({"op":"put_interface","id":"pick","name":"vendor.pick","signature":unary("remote"),
            "public_contract":{"local":"plain"}})];
    let slot = |name:&str| json!({"op":"put_interface","id":format!("api_{name}"),
        "name":format!("vendor.ptr_{name}"),"signature":foreign,"public_contract":{"local":"plain"}});
    let vendor = start(&mut server,"vendor")?;
    let mut ops = base();
    ops.extend([json!({"op":"put_function","id":"remote","signature":unary("remote"),
        "canonical_body":"{ return remote; }","provided_contract":{"local":"plain"}}),
        json!({"op":"bind","interface":{"local":"pick"},"implementation":{"local":"remote"},"expected_implementation":null})]);
    for (name,policy) in POLICIES {
        let lib = format!("ptr_{name}");
        let chosen = if name=="archive" { "a" } else { "b" };
        let source = dir.join(format!("{name}.c"));
        let object = dir.join(format!("{name}.o"));
        fs::write(&source, format!("#include <stdint.h>\n#include <stdbool.h>\ntypedef {c_type} P; typedef P (*Fn)(P);
            Fn {lib}(Fn a, Fn b, P n) {{
                if (!a || !b || a(n)!=n || b(n)!=n || a(0) || b(0)) return 0;
                return {chosen};
            }}"))?;
        assert!(Command::new("cc").args(["-fPIC","-Werror","-c"]).arg(source).arg("-o").arg(&object).status()?.success());
        let status = if name == "archive" {
            Command::new("ar").arg("rcs").arg(dir.join(format!("lib{lib}.a"))).arg(object).status()?
        } else {
            Command::new("cc").arg("-shared").arg(object).arg("-o").arg(dir.join(format!("lib{lib}.so"))).status()?
        };
        assert!(status.success());
        ops.extend([slot(name),json!({"op":"put_import","library":lib,"type":policy}),
            json!({"op":"put_function","id":name,"signature":foreign,
                "canonical_body":{"foreign":{"library":lib,"symbol":lib,"type":policy,"callingConvention":"C"}},
                "provided_contract":{"local":"plain"},"arch":"x86_64","os":"linux"}),
            json!({"op":"bind","interface":{"local":format!("api_{name}")},"implementation":{"local":name},
                "expected_implementation":null,"arch":"x86_64","os":"linux"})]);
    }
    let vendor = edit(&mut server,&vendor,"vendor",ops)?;
    publish(&mut server,&vendor)?;
    let version = Server::unified_version_hash(server.active_unified("vendor")?.unwrap().1)?.to_owned();
    let client = start(&mut server,"client")?;
    let mut ops = base();
    ops.push(json!({"op":"put_import","library":"vendor","type":"native_package","version":version}));
    ops.extend(POLICIES.map(|(name,_)| slot(name)));
    let setup = edit(&mut server,&client,"requirements",ops)?;
    let plain = setup["identities"]["plain"].as_str().unwrap();
    let mut defs = vec![json!({"op":"put_function","id":"identity","signature":unary("leaf"),
        "canonical_body":"{ return leaf; }","provided_contract":plain})];
    for arg in ["leaf","remote"] {
        defs.push(json!({"op":"put_function","id":arg,
            "signature":format!(r#"unsafe (x: {kind}, cb: Callable<{}, "{plain}">) -> {kind}"#,unary(arg)),
            "canonical_body":"{ unsafe { cb(x) } }","provided_contract":plain}));
    }
    for (key, index, text) in [("access",0,"{ return *leaf; }"), ("no_scope",1,"{ cb(x) }"),
        ("capture",2,"{ unsafe { cb(y) } }")] {
        let mut bad = defs.clone();
        bad[index]["canonical_body"] = json!(text);
        assert!(edit(&mut server,&setup,key,bad).is_err(),"{key}");
    }
    let mut wrong = defs.clone();
    let other = if kind == "CConstPtr<U8>" { "CMutPtr<U8>" } else { "CConstPtr<U8>" };
    wrong[1]["signature"] = json!(wrong[1]["signature"].as_str().unwrap().replacen(kind,other,1));
    assert!(edit(&mut server,&setup,"wrong_type",wrong).is_err());
    let mut wrong = defs.clone();
    wrong[1]["signature"] = json!(wrong[1]["signature"].as_str().unwrap().replace(plain,&"b".repeat(64)));
    assert!(edit(&mut server,&setup,"wrong_contract",wrong).is_err());
    let defs = edit(&mut server,&setup,"defs",defs)?;
    let leaf = defs["identities"]["identity"].as_str().unwrap();
    let mut ops = vec![];
    for (arg,target) in [("leaf",format!(r#"call("{leaf}", "{plain}", v)"#)),("remote","vendor::pick(v)".into())] {
        let apply = defs["identities"][arg].as_str().unwrap();
        ops.push(json!({"op":"put_function","id":arg,"signature":unary("x"),"provided_contract":plain,
            "canonical_body":format!(r#"{{ unsafe {{ call("{apply}", "{plain}", x, |v| {target}) }} }}"#)}));
    }
    let mut bad = ops.clone();
    bad[0]["canonical_body"] = json!(bad[0]["canonical_body"].as_str().unwrap().replace(leaf,&"f".repeat(64)));
    assert!(edit(&mut server,&defs,"missing",bad).is_err());
    let apps = edit(&mut server,&defs,"apps",ops)?;
    let thunk = |arg:&str| format!(r#"CFunction(|v| call("{}", "{plain}", v))"#,apps["identities"][arg].as_str().unwrap());
    let mut ops = vec![];
    for (name,_) in POLICIES {
        ops.extend([
            json!({"op":"put_function","id":name,"signature":api,"arch":"x86_64","os":"linux",
                "canonical_body":format!("{{ return unsafe {{ vendor::ptr_{name}({}, {}, n) }}; }}",thunk("leaf"),thunk("remote")),
                "provided_contract":plain}),
            json!({"op":"put_interface","id":format!("out_{name}"),"signature":api,
                "name":format!("client.run_{name}"),"public_contract":plain}),
            json!({"op":"bind","interface":{"local":format!("out_{name}")},"implementation":{"local":name},
                "expected_implementation":null,"arch":"x86_64","os":"linux"}),
            json!({"op":"put_export","interface":{"local":format!("out_{name}")},
                "declaration":{"abi":"linux-x86_64-sysv","symbol":format!("llmlang_c_{name}")}})]);
    }
    let staged = edit(&mut server,&apps,"bound",ops)?;
    let report = publish(&mut server,&staged)?;
    let program = server.active_unified("client")?.unwrap().1;
    let members = publication::target_members(&server,program,native::LINUX_X86_64,true)?;
    assert!(members.reaches(leaf) && members.reaches(vendor["identities"]["remote"].as_str().unwrap()));
    let closures = publication::build_closures(&server,program);
    assert!(closures["targets"]["x86_64-linux"]["lifecycle_feature_requirements"].as_array().unwrap()
        .contains(&json!("lang.indirect_call")));
    let mut receipts = Vec::new();
    let mut checked_import = false;
    for check in report["dependency_upgrade"]["checks"].as_array().unwrap() {
        let proof = &check["implementation_proof"];
        if check["qualified_interface"] == "vendor.pick" {
            checked_import = true;
            assert_eq!(proof["backend"],"pointer_identity");
            assert_eq!(check["impl_hash"],vendor["identities"]["remote"]);
        }
        if let Some(receipt) = proof.get("native_resolution") {
            assert_eq!(receipt["contract"]["callbacks"].as_array().unwrap().len(),3);
            let pins = receipt["pointer_callbacks"].as_object().unwrap().values().next().unwrap();
            assert_eq!(pins["0"]["impl_hash"],apps["identities"]["leaf"]);
            assert_eq!(pins["1"]["impl_hash"],apps["identities"]["remote"]);
            receipts.push(receipt.clone());
        }
    }
    assert!(checked_import);
    assert_eq!(receipts.len(),2);
    receipts.sort_by_key(|r|r["impl_hash"].as_str().unwrap().to_owned());
    drop(server);
    let mut server = Server::open_with_store(state.path(),StateStore::File)?;
    let args = json!({"package_name":"client","target":"linux-x86_64","artifact_kind":"c_shared",
        "expected_native_resolutions":receipts});
    let mut bad = args.clone();
    bad["expected_native_resolutions"][0]["pointer_callbacks"] = json!({});
    assert_eq!(server.call("build_package",bad).unwrap_err().code,"MissingDependency");
    let mut bad = args.clone();
    bad["expected_native_resolutions"][1]["contract"]["callbacks"][0]["spelling"] = json!("CFunction<I32,I32>");
    assert_eq!(server.call("build_package",bad).unwrap_err().code,"MissingDependency");
    let built = server.call("build_package",args)?;
    let source = dir.join("client.c");
    let binary = dir.join("client");
    fs::write(&source,format!("typedef {c_type} P; typedef P (*Fn)(P);
        int main(void) {{ {local} Fn a=llmlang_c_archive(p), b=llmlang_c_dynamic(p);
            return !a || !b || a(p)!=p || b(p)!=p || a(0) || b(0) ||
                !llmlang_c_archive(0) || !llmlang_c_dynamic(0); }}"))?;
    assert!(Command::new("cc").args(["-Werror","-include"]).arg(built["header"].as_str().unwrap())
        .arg(source).arg(built["artifact"].as_str().unwrap()).arg("-o").arg(&binary).status()?.success());
    assert!(Command::new(binary).status()?.success());
    Ok(())
}

fn pointer_types(constructor: &str, qualifier: &str) -> Result<()> {
    for ty in TYPES.into_iter().chain(["F32","F64","Void"]) {
        let leaf = if ty == "Void" { "void" } else { scalar(ty) };
        let value = if ty == "Void" { "int" } else { leaf };
        pointer_matrix(&format!("{constructor}<{ty}>"), &format!("{qualifier}{leaf} *"),
            &format!("{value} x=1; P p=&x;"))?;
    }
    Ok(())
}

#[test]
fn checked_callback_pointer_const() -> Result<()> {
    pointer_types("CConstPtr","const ")
}

#[test]
fn checked_callback_pointer_mutable() -> Result<()> {
    pointer_types("CMutPtr","")
}

#[test]
fn checked_callback_pointer_indirect() -> Result<()> {
    pointer_matrix("CMutPtr<CMutPtr<Void>>", "void **", "void *x=0; P p=&x;")
}
