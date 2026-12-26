//! Private consumer checks only. No example or diagnostic is admitted by this test.
use super::*;
use quote::ToTokens;
use std::process::Command;
use syn::{parse_quote, Ident, Item};

const NUMERIC: &str = "5d7ae928a4221368b15f96b8042eef5c481bbb2bc42ae2d4cc6bf6b7fac8a9aa";

fn historical(path: &str, digest: &str) -> Result<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
        .join("functions.json");
    let rows: Value = serde_json::from_slice(&std::fs::read(path)?)?;
    let mut matches = rows
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["canonicalBody"].as_str())
        .filter(|s| format!("{:x}", Sha256::digest(s.as_bytes())) == digest);
    let source = matches
        .next()
        .ok_or_else(|| validation("missing archived source"))?;
    assert!(matches.next().is_none());
    Ok(source.into())
}

fn owner(file: &syn::File, pin: &str) -> Result<Ident> {
    let name = native::source_symbol(pin);
    let mut found = file.items.iter().filter_map(|item| {
        let Item::Mod(module) = item else { return None };
        let (_, items) = module.content.as_ref()?;
        items
            .iter()
            .any(|item| matches!(item,Item::Fn(f) if f.sig.ident==name))
            .then(|| module.ident.clone())
    });
    let module = found
        .next()
        .ok_or_else(|| validation(format!("missing native owner for {name}")))?;
    assert!(found.next().is_none());
    Ok(module)
}

fn install(output: &mut native::Output) -> Result<()> {
    let mut file = syn::parse_file(&output.source).map_err(validation)?;
    let symbol = |pin: &str| -> Result<syn::Path> {
        let name = native::source_symbol(pin);
        if file
            .items
            .iter()
            .any(|item| matches!(item,Item::Fn(f) if f.sig.ident==name))
        {
            return Ok(parse_quote!(crate::#name));
        }
        let module = owner(&file, pin)?;
        Ok(parse_quote!(crate::#module::#name))
    };
    let read = symbol("ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627")?;
    let write = symbol("65e6369cadcce500030242b786c7380541fe5cc3064e6feb1703dd655ea2f97c")?;
    let open = symbol("16ed5b5bd490177652aaecbef79ed4815a697e760cc999b8caf381ecff601d06")?;
    let close = symbol("7b792bc42d2d36f1c6b0cd4a8e1910ac91f5c740d775c073811dd15d177cbcba")?;
    let trap = symbol("211017b738173b852d702f73b7b2626c5e0acbea3a37d408198be12f49d7f8a2")?;
    let export = |name: &str| -> Result<syn::Path> {
        let pin = output.exports[format!("stdlib.{name}")]
            .as_str()
            .unwrap()
            .strip_prefix("llmlang_source_")
            .unwrap();
        symbol(pin)
    };
    let abs = export("unsigned_abs")?;
    let digits = export("decimal_digits")?;
    let trim = export("write_decimal_digits")?;
    let append = export("append_bytes")?;
    let cstring = export("cstring_from_bytes")?;
    let module = owner(&file, READ)?;
    let archived = historical(
        "packages/libc",
        "6bc4cbab673cc8ad96693d84b5eb4e0410cf41423aaa557efe2f480fbd226578",
    )?;
    let diagnostic: syn::Block = syn::parse_str(
        &archived
            .replace("stdlib::unsigned_abs", &abs.to_token_stream().to_string())
            .replace(
                "stdlib::decimal_digits",
                &digits.to_token_stream().to_string(),
            )
            .replace(
                "stdlib::write_decimal_digits",
                &trim.to_token_stream().to_string(),
            )
            .replace("errno as I64", "errno as i64")
            .replace("buffer[start..]", "buffer[start as usize..]")
            .replace(
                "stdlib::append_bytes",
                &append.to_token_stream().to_string(),
            )
            .replace(
                ") { builtin::trap(); }",
                ").unwrap() { unsafe { selected_trap() }; }",
            )
            .replace("Allocation<U8>", "Allocation<u8>")
            .replace("allocation::values", "llmlang_allocate_values_or_abort")
            .replace("allocation::into_values", "llmlang_allocation_into_values"),
    )
    .map_err(validation)?;
    let body = |path, digest| -> Result<syn::Block> {
        syn::parse_str(
            &historical(path, digest)?
                .replace("Usize", "USize")
                .replace("slice::len(buffer)", "slice::len(&buffer)")
                .replace("slice::len(diagnostic)", "slice::len(&diagnostic)")
                .replace("AT_FDCWD, source,", "AT_FDCWD, &source,")
                .replace("AT_FDCWD, destination,", "AT_FDCWD, &destination,"),
        )
        .map_err(validation)
    };
    let echo = body(
        "examples/0004-syscall-echo",
        "21f36abd78a620743c46dfd1c52171298ca1a76847fd4938db59f190381aefec",
    )?;
    let copy = body(
        "examples/0005-syscall-copy",
        "b1538a63b2f323f78fcca783307e4d99da09a2eccf5ec96f7bc8eb3668fb333e",
    )?;
    let hello = body(
        "examples/0009-syscall-hello-world",
        "61b260aa0a6e95944c7adc4e147ac7a0306a22d0d9fded3ad6da2ef0976dfef5",
    )?;
    let push = export("push_value")?;
    let stdout = export("io.stdout")?;
    let write_all = export("io.write_all")?;
    let join: syn::Block = syn::parse_str(
        &historical(
            "packages/stdlib",
            "8cca50dac10ceb934a9fdb8b46962cba19f9228897c34dc7cf841757047423e2",
        )?
        .replace("Usize", "USize")
        .replace("Allocation<U8>", "Allocation<u8>")
        .replace("allocation::values", "llmlang_allocate_values_or_abort")
        .replace("allocation::push", "llmlang_allocation_push")
        .replace("allocation::into_values", "llmlang_allocation_into_values")
        .replace("builtin::trap();", "unsafe { selected_trap() };")
        .replace(
            "stdlib::append_bytes(&mut output, value)",
            &format!("{}(&mut output, value).unwrap()", append.to_token_stream()),
        ),
    )
    .map_err(validation)?;
    let argv: syn::Block = syn::parse_str(
        &historical(
            "examples/0002-echo",
            "7e44828025cddeceba4ad91608b37138ec895ec8b22118eab936b1c2d66114e0",
        )?
        .replace("stdlib::join", "join")
        .replace(
            "stdlib::push_value(output,",
            &format!("{}(&mut output,", push.to_token_stream()),
        )
        .replace(
            "stdlib::io::stdout()",
            &format!("{}().unwrap()", stdout.to_token_stream()),
        )
        .replace(
            "stdlib::io::write_all(&mut stream, &output[..])",
            &format!(
                "{}(&mut stream,&output[..]).unwrap()",
                write_all.to_token_stream()
            ),
        ),
    )
    .map_err(validation)?;
    let probe: Item = parse_quote! {
      pub(crate) mod consumer {
        use super::*;
        use #trap as selected_trap;
        type USize=usize;
        type U32=u32;
        const EINTR:i64=4;
        const AT_FDCWD:i32=-100;
        const O_RDONLY:i32=0;
        const O_WRONLY:i32=1;
        const O_CREAT:i32=64;
        const O_EXCL:i32=128;
        const O_CLOEXEC:i32=0x80000;
        mod slice { pub fn len<T>(v:&[T])->usize {v.len()} }
        mod syscalls {
            pub unsafe fn read(fd:u32,b:&mut [u8],n:usize)->i64 {#read(fd,b,n as u64).unwrap()}
            pub unsafe fn write(fd:u32,b:&[u8],n:usize)->i64 {#write(fd,b,n as u64).unwrap()}
            pub unsafe fn close(fd:u32)->i64 {#close(fd).unwrap()}
            pub unsafe fn openat(fd:i32,p:&std::ffi::CStr,f:i32,m:u16)->i64 {#open(fd,p,f,m).unwrap()}
        }
        use syscalls::write;
        mod stdlib {
            pub fn cstring_from_bytes(v:&[u8])->Result<std::ffi::CString,std::ffi::NulError>{#cstring(v).unwrap()}
        }
        pub(crate) mod libc {
            use super::*;
            pub fn errno_message(errno:i64)->Vec<u8> #diagnostic
        }
        fn join(values:&[Vec<u8>],separator:u8)->Vec<u8> #join
        pub(crate) fn argv(args:&[Vec<u8>])->i32 #argv
        pub(crate) fn hello()->i32 #hello
        pub(crate) fn echo()->i32 #echo
        pub(crate) fn copy(args:&[Vec<u8>])->i32 #copy
      }
    };
    let items = file
        .items
        .iter_mut()
        .find_map(|item| match item {
            Item::Mod(m) if m.ident == module => Some(&mut m.content.as_mut().unwrap().1),
            _ => None,
        })
        .unwrap();
    items.push(probe);
    file.items.push(parse_quote!{
        fn main(){
            use #module::consumer::*;
            use std::os::unix::ffi::OsStringExt;
            let mut args=std::env::args_os();
            if std::path::Path::new(&args.next().unwrap()).file_name().unwrap()=="argv" {
                std::process::exit(argv(&args.map(|s|s.into_vec()).collect::<Vec<_>>()));
            }
            let count=||std::fs::read_dir("/proc/self/fd").unwrap().count();
            let before=count();
            let code=match args.next().unwrap().to_str().unwrap(){
                "hello"=>hello(),"echo"=>echo(),
                "copy"=>copy(&args.map(|s|s.into_vec()).collect::<Vec<_>>()),
                "errno"=>{for e in [i64::MIN,-4095,-4,0,2,9,28,4095,i64::MAX]{assert_eq!(libc::errno_message(e),format!("Error: Kernel(Errno({}))\n",e).as_bytes());}0},
                _=>unreachable!()
            };
            assert_eq!(count(),before);
            std::process::exit(code)
        }
    });
    output.source = file.into_token_stream().to_string();
    output.executable = true;
    Ok(())
}

#[test]
#[ignore = "requires LLMLANG_NUMERIC_CATALOG from check_linux_arithmetic.py"]
fn active_numeric_provider_examples() -> Result<()> {
    let work = tempfile::tempdir()?;
    let mut server = Server::open(&work.path().join("state"))?;
    provider::restore(&mut server, "LLMLANG_NUMERIC_CATALOG", NUMERIC)?;
    let stdlib = server.active_unified("stdlib")?.unwrap().1;
    let mut linked = server.validate(stdlib)?;
    let mut output = server.native_output(stdlib, &mut linked, native::LINUX_X86_64)?;
    install(&mut output)?;
    let (example, snapshot) = Server::load_snapshot(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/0002-echo"
    )))?;
    assert_eq!(
        snapshot,
        "95c6189649409d0a4b3b00ef1e9dca8f9b1ebe7f214fcd254755b5c37b5741f5"
    );
    let mut archived = Server::open(&work.path().join("archived"))?;
    crate::stdio_entry_projection::load_dependencies(&mut archived)?;
    let cases = crate::process_contract::cases(&example, &archived.validate(&example)?)?;
    assert_eq!(cases.len(), 9);
    for level in ["O0", "O3"] {
        let root = work.path().join(level);
        std::fs::create_dir(&root)?;
        let exe = root.join("probe");
        native::compile(
            &output,
            &exe,
            native::LINUX_X86_64,
            false,
            level == "O3",
            None,
        )?;
        let argv = root.join("argv");
        std::fs::hard_link(&exe, &argv)?;
        for case in &cases {
            let result = crate::process_contract::check(&argv, case)?;
            assert_eq!(result["status"], "PASSED", "{result}");
        }
        let command = |name: &str| {
            let mut cmd = Command::new(&exe);
            cmd.current_dir(&root).arg(name);
            cmd
        };
        assert!(command("errno").status()?.success());
        let greeting = command("hello").output()?;
        assert!(greeting.status.success() && greeting.stderr.is_empty());
        assert_eq!(greeting.stdout, b"Hello, world!\n");
        let data = (0..33001).map(|n| n as u8).collect::<Vec<_>>();
        std::fs::write(root.join("input"), &data)?;
        let echo = command("echo")
            .stdin(std::fs::File::open(root.join("input"))?)
            .output()?;
        assert!(echo.status.success() && echo.stderr.is_empty());
        assert_eq!(echo.stdout, data);
        for name in ["hello", "echo"] {
            let failed = command(name)
                .stdin(std::fs::File::open(root.join("input"))?)
                .stdout(std::fs::OpenOptions::new().write(true).open("/dev/full")?)
                .output()?;
            assert_eq!(failed.status.code(), Some(1));
            assert_eq!(
                failed.stderr,
                if name == "hello" {
                    &b""[..]
                } else {
                    &b"Error: Kernel(Errno(28))\n"[..]
                }
            );
        }
        let missing = command("copy").args(["missing", "output"]).output()?;
        assert_eq!(missing.status.code(), Some(1));
        assert_eq!(missing.stderr, b"Error: Kernel(Errno(2))\n");
        assert!(!root.join("output").exists());
        let copy = || command("copy").args(["input", "output"]).output();
        assert!(copy()?.status.success());
        let exists = copy()?;
        assert_eq!(exists.status.code(), Some(1));
        assert_eq!(exists.stderr, b"Error: Kernel(Errno(17))\n");
        assert_eq!(std::fs::read(root.join("output"))?, data);
        assert_eq!(command("copy").status()?.code(), Some(2));
    }
    Ok(())
}
