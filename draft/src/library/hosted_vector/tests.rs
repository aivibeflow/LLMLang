//! Maintained Linux input and host only. The tests drive the production
//! package reader and selected bindings. No Python grammar supplies the IR.
use super::*;
use std::path::Path;
use std::process::Command;

const PREFIX: &str = "2ed6c12e450fc5347b7c2716aff80786f13282c7a79c430592fed640519a01bc";
const JOIN: &str = "48d7620156df9f6ed5e478b58ca4103449627845fa3edfb0dcfc54009c9e6125";

fn read(name: &str) -> Package {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages").join(name);
    crate::load(&path, &[crate::CALLABLE_EFFECTS_LANGUAGE_VERSION], Default::default()).unwrap()
}

fn compile(cmd: &mut Command) {
    let result = cmd.output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

// Link-wrap only the host release. Report every destruction, including an
// empty or already moved slot. Dispose of the caller's result separately.
const DRIVER: &str = r#"
#include <stdio.h>
void __real_llmlang_buffer_release(llmlang_buffer *);
void __wrap_llmlang_buffer_release(llmlang_buffer *b) {
    fputc('|', stderr);
    if (b->length) fwrite(b->data, 1, b->length, stderr);
    __real_llmlang_buffer_release(b);
}
int main(int argc, char **argv) {
    (void)argc;
    llmlang_buffer out = run(ARGUMENTS);
    if (out.length) fwrite(out.data, 1, out.length, stdout);
    __real_llmlang_buffer_release(&out);
}
"#;

fn compare(c: String, source: &str, args: &[&str], cases: &[(&[&str], &str)]) {
    let work = tempfile::tempdir().unwrap();
    let host = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/bootstrap/host-boundary");
    let c_args = (1..=args.len()).map(|i|
        format!("(view){{(uint8_t *)argv[{i}],strlen(argv[{i}])}}")
    ).collect::<Vec<_>>().join(",");
    let c_checked = c.contains("int checked_run(");
    let driver = if c_checked {
        DRIVER.replace("llmlang_buffer out = run(ARGUMENTS);",
            "llmlang_buffer out = LLMLANG_BUFFER_EMPTY; int rc = checked_run(&out, ARGUMENTS); if (rc) return rc;")
    } else { DRIVER.to_string() };
    std::fs::write(work.path().join("body.c"), c + &driver.replace("ARGUMENTS", &c_args)).unwrap();
    let params = args.iter().map(|a| format!("{a}: &[u8]")).collect::<Vec<_>>().join(",");
    let inputs = (1..=args.len()).map(|i| format!("a[{i}].as_bytes()")).collect::<Vec<_>>().join(",");
    // Only supply Rust's explicit mutable borrow at each stdlib append.
    let block = source.replace("stdlib :: extend_from_slice (", "stdlib :: extend_from_slice (&mut ");
    let rust = format!(r#"
        mod stdlib {{
            pub fn to_vec(s: &[u8]) -> Vec<u8> {{ s.to_vec() }}
            pub fn extend_from_slice(v: &mut Vec<u8>, s: &[u8]) {{ v.extend_from_slice(s) }}
        }}
        mod slice {{ pub fn len(s: &[u8]) -> usize {{ s.len() }} }}
        fn run({params}) -> Vec<u8> {block}
        fn main() {{
            use std::io::Write;
            let a: Vec<_> = std::env::args().collect();
            std::io::stdout().write_all(&run({inputs})).unwrap();
        }}
    "#);
    std::fs::write(work.path().join("body.rs"), rust).unwrap();
    for level in ["0", "3"] {
        compile(Command::new("cc").current_dir(work.path())
            .args(["-std=c11", "-Wall", "-Werror", "-D_POSIX_C_SOURCE=200809L", "-I"])
            .arg(&host).arg(format!("-O{level}")).arg("body.c").arg(host.join("owned_host.c"))
            .args(["-Wl,--wrap=llmlang_buffer_release", "-o", "c"]));
        compile(Command::new("rustc").current_dir(work.path()).args(["--edition=2021", "-C"])
            .arg(format!("opt-level={level}")).args(["body.rs", "-o", "rust"]));
        for (inputs, drops) in cases {
            let run = |name| Command::new(work.path().join(name)).args(*inputs).output().unwrap();
            let expected = run("rust");
            let actual = run("c");
            assert!(expected.status.success() && actual.status.success());
            if c_checked { assert_eq!(expected.stdout.is_empty(), drops.is_empty()); }
            assert_eq!(actual.stdout, expected.stdout);
            assert_eq!(actual.stderr, drops.as_bytes());
        }
    }
}

fn full_join(caller: &Publication, version: &str, stdlib: &Package, builtin: &Package) {
    let member = |leaf: &str| {
        let interface = caller.package.tables["interfaces"].iter()
            .find(|(_, api)| api["name"] == format!("bootstrap_rust_compiller.{leaf}"))
            .unwrap().0;
        caller.select(interface).unwrap()
    };
    let layout = member("layout").named_text.unwrap().text;
    let pins = ["stride", "signed_read"].map(|n| {
        let f = member(n);
        format!("{}{}", f.impl_hash, f.provided_contract_hash)
    });
    let links = pins.concat();
    let drops = format!("|pinned_{}_{}|pinned_{}_{}", &links[128..192], &links[192..],
        &links[..64], &links[64..128]);
    let scan = member("scan");
    let quoted = member("quoted_pin");
    // Compile the maintained named bodies independently. Adapt each direct
    // call only if both string pins match the actual selected function.
    let resolve = |mut source: String| {
        for (name, f) in [("scan", &scan), ("quoted", &quoted)] {
            let call = format!("call (\"{}\" , \"{}\" ,", f.impl_hash, f.provided_contract_hash);
            source = source.replace(&call, &format!("{name}("));
        }
        source
    };
    let reference = format!(
        "{}\ntype USize = usize;\nfn scan(input:&[u8],start:usize,token:&[u8])->usize {}\n\
        fn quoted(input:&[u8],start:usize,expected:&[u8])->usize {}",
        resolve(member("emit_join").named_text.unwrap().text),
        scan.named_text.as_ref().unwrap().text,
        resolve(quoted.named_text.as_ref().unwrap().text.clone())
    );
    let c = lower(caller.package, version, JOIN, stdlib, builtin).unwrap();
    let broken = format!("g{}", &links[1..]);
    let duplicate = pins[0].repeat(2);
    let wrong = format!("{}{}", pins[1], pins[0]);
    let spaced = format!(" \r\n\t{layout}");
    let short = &layout[..layout.len()-1];
    let extra = format!("{layout}!");
    let word = layout.replacen("count", "countX", 1);
    let quote = layout.replacen('"', "!", 1);
    compare(c, &reference, &["input", "links"], &[
        (&[&layout, &links], &drops), (&[&spaced, &links], &drops),
        (&[&layout, ""], ""), (&[&layout, &links[..255]], ""),
        (&[&layout, &broken], ""), (&[&layout, &duplicate], ""),
        (&[&layout, &wrong], ""), (&["", &links], ""), (&[short, &links], ""),
        (&[&extra, &links], ""), (&[&word, &links], ""), (&[&quote, &links], ""),
    ]);
    for f in [scan, quoted] {
        let mut changed = caller.package.clone();
        let row = changed.tables.get_mut("functions").unwrap().get_mut(&f.impl_hash).unwrap();
        row["provided_contract_hash"] = version.into();
        assert!(lower(&changed, version, JOIN, stdlib, builtin).is_err());
        changed.tables.get_mut("functions").unwrap().remove(&f.impl_hash);
        assert!(lower(&changed, version, JOIN, stdlib, builtin).is_err());
    }
}

#[test]
fn selected_compiler_vectors() {
    let profiles = crate::record::registered_profiles();
    let version = profiles["packages/bootstrap_rust_compiller"]["version"].as_str().unwrap();
    let root = read("bootstrap_rust_compiller");
    let stdlib = read("stdlib");
    let builtin = read("builtin");
    let caller = Publication::new(&root, version).unwrap();
    let prefix = caller.select(PREFIX).unwrap();
    let text = prefix.named_text.unwrap().text;
    let c = lower(&root, version, PREFIX, &stdlib, &builtin).unwrap();
    let pin = "a".repeat(64);
    compare(c, &text, &["source", "implementation", "contract"], &[
        (&["", &pin, &pin], ""),
        (&["pub fn scalar", &pin, &pin], ""),
        (&["pub fn other()", &pin, &pin], ""),
        (&["pub fn scalar(input)", &pin, &pin], ""),
    ]);
    assert!(lower(&root, version, PREFIX, &builtin, &stdlib).is_err());
    let mut stale = root.clone();
    stale.tables.get_mut("imports").unwrap().get_mut("stdlib:native_package").unwrap()["version"]
        = version.into();
    assert!(lower(&stale, version, PREFIX, &stdlib, &builtin).is_err());

    let mut stale = stdlib.clone();
    stale.tables.get_mut("imports").unwrap().get_mut("builtin:native_package").unwrap()["version"]
        = version.into();
    assert!(lower(&root, version, PREFIX, &stale, &builtin).is_err());

    full_join(&caller, version, &stdlib, &builtin);

    // Additional internal controls at partial initialization frontiers.
    let join = caller.select(JOIN).unwrap();
    let ast: AstEnvelope = serde_json::from_value(join.canonical_body).unwrap();
    ast.validate().unwrap();
    let text = join.named_text.unwrap().text;
    let suffix = format!("{{ {}", &text[text.find("let mut offset_name").unwrap()..]);
    let vectors = caller.dependency("stdlib", &stdlib).unwrap();
    let builtin = vectors.primitive_dependency(&builtin).unwrap();
    let providers = Providers { vectors, builtin };
    let slots = Slots { views: [0, 1].into(), ..Default::default() };
    let statements = &ast.body.statements[7..];
    let steps = slots.clone().schedule(statements, &providers).unwrap();
    let links: String = ["a", "b", "c", "d"].map(|s| s.repeat(64)).concat();
    let drops = format!("|pinned_{}_{}|pinned_{}_{}", &links[128..192], &links[192..],
        &links[..64], &links[64..128]);
    compare(c11::render(2, &steps), &suffix, &["input", "links"], &[(&["", &links], &drops)]);

    // Move the maintained prefix's empty return into the construction
    // suffix as an exit control. Exercise both sides at each init frontier.
    let prefix_ast: AstEnvelope = serde_json::from_value(prefix.canonical_body).unwrap();
    let S::If { then_branch, .. } = &prefix_ast.body.statements[2] else { panic!() };
    let guard = S::If {
        condition: E::Compare {
            operator: Comparison::Equal,
            left: Box::new(E::SliceLen { operand: Box::new(E::Binding { id: 1 }) }),
            right: Box::new(E::Integer { ty: ScalarType::Usize, value: "256".into() }),
        },
        then_branch: then_branch.clone(),
        else_branch: vec![],
    };
    let longer = format!("{links}x");
    let one = format!("|pinned_{}_{}", &links[..64], &links[64..128]);
    for (index, point, early) in [(4, "let mut read_name", &one), (8, "let mut output", &drops)] {
        let mut controlled = statements.to_vec();
        controlled.insert(index, guard.clone());
        let steps = slots.clone().schedule(&controlled, &providers).unwrap();
        let reference = suffix.replace(point, &format!(
            "if slice::len(links) == 256 {{ return stdlib::to_vec(b\"\"); }} {point}"
        ));
        compare(c11::render(2, &steps), &reference, &["input", "links"],
                &[(&["", &links], early), (&["", &longer], &drops)]);
    }

    let mut stale = statements.to_vec();
    let S::Let { initializer: E::PackageCall { reference, .. }, .. } = &mut stale[0] else { panic!() };
    reference.required_contract_hash = version.into();
    assert!(slots.clone().schedule(&stale, &providers).is_err());
    let mut alias = statements.to_vec();
    let S::Discard { value: E::PackageCall { arguments, .. } } = &mut alias[9] else { panic!() };
    let E::RangeSlice { base, .. } = &mut arguments[1] else { panic!() };
    **base = E::Binding { id: 9 };
    assert!(slots.schedule(&alias, &providers).is_err());
}
