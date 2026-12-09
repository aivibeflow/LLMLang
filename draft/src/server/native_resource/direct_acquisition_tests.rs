use super::direct_acquisition_exit;

const RECORD: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const ACCESS: &str = "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b";

fn source() -> String {
    format!(r#"{{
        match resource::acquire(
            Record_{RECORD} {{ access: Constant_{ACCESS}::ReadOnly }},
            unsafe {{ syscalls::fcntl(0u32, 1030u32, 3u64) }},
        ) {{
            Ok(file) => return -37i32,
            Err(_) => return -9i32,
        }}
    }}"#)
}

fn assert_unsupported(source: &str) {
    let body = syn::parse_str(source).expect("valid parser input");
    assert!(direct_acquisition_exit(&body, 0, RECORD).is_none(), "{source}");
}

#[test]
fn extracts_exact_owner_and_both_exit_sites() {
    let body = syn::parse_str(&source()).unwrap();
    let fact = direct_acquisition_exit(&body, 0, RECORD).expect("direct acquisition");
    assert_eq!(fact.record_impl_hash, RECORD);
    assert_eq!(fact.owner, "file");
    assert_eq!(fact.acquisition.args.len(), 2);
    let exit_value = |value: &syn::ExprReturn| {
        let Some(syn::Expr::Unary(negated)) = value.expr.as_deref() else { panic!("negative return"); };
        let syn::Expr::Lit(literal) = negated.expr.as_ref() else { panic!("literal return"); };
        let syn::Lit::Int(value) = &literal.lit else { panic!("integer return"); };
        value.base10_parse::<i32>().unwrap()
    };
    assert_eq!(exit_value(fact.success_exit), 37);
    assert_eq!(exit_value(fact.failure_exit), 9);

    let braced = source().replace(
        "Ok(file) => return -37i32",
        "Ok(stream) => { return -37i32; }",
    );
    let body = syn::parse_str(&braced).unwrap();
    assert_eq!(direct_acquisition_exit(&body, 0, RECORD).unwrap().owner, "stream");
}

#[test]
fn rejects_moved_borrowed_or_released_owners() {
    for arm in [
        "Ok(file) => { let moved = file; return -37i32; }",
        "Ok(file) => return file",
        "Ok(ref file) => return -37i32",
        "Ok(file) => { let alias = &file; return -37i32; }",
        "Ok(file) => { stdlib::io::close(file); return -37i32; }",
    ] {
        assert_unsupported(&source().replace("Ok(file) => return -37i32", arm));
    }
}

#[test]
fn rejects_intervening_calls_and_nonterminal_arms() {
    for arm in [
        "Ok(file) => { observe(); return -37i32; }",
        "Ok(file) => return observe(&file)",
        "Ok(file) if ready() => return -37i32",
        "Ok(file) => -37i32",
        "#[cfg(not(test))] Ok(file) => return -37i32",
    ] {
        assert_unsupported(&source().replace("Ok(file) => return -37i32", arm));
    }
    assert_unsupported(&source().replace("Err(_) => return -9i32", "Err(_) => -9i32"));
}

#[test]
fn rejects_multiple_owners_or_an_incoming_parameter() {
    assert_unsupported(&source().replacen(
        "match resource::acquire",
        "let other = stdlib::io::stdin(); match resource::acquire",
        1,
    ));
    assert_unsupported(&source().replace(
        "Ok(file) => return -37i32",
        &format!("Ok(file) => {{ let second = resource::acquire(
            Record_{RECORD} {{ access: Constant_{ACCESS}::ReadOnly }},
            unsafe {{ syscalls::fcntl(0u32, 1030u32, 3u64) }}
        ); return -37i32; }}"),
    ));
    assert!(direct_acquisition_exit(&syn::parse_str(&source()).unwrap(), 1, RECORD).is_none());
}

#[test]
fn rejects_unestablished_initialization() {
    for (from, to) in [
        ("resource::acquire", "make_owner"),
        ("syscalls::fcntl(0u32, 1030u32, 3u64)", "syscalls::fcntl(0u32, 3u32, 3u64)"),
        ("syscalls::fcntl(0u32, 1030u32, 3u64)", "3i32"),
        ("syscalls::fcntl", "other::fcntl"),
        ("Ok(file)", "Ok(_)"),
        ("Ok(file)", "Err(file)"),
        ("Err(_)", "Err(other)"),
        ("ReadOnly", "ReadWrite"),
        ("access:", "fd: -1i32, access:"),
    ] {
        assert_unsupported(&source().replace(from, to));
    }
    let forged = format!(
        "{{ match Ok(Record_{RECORD} {{ access: Constant_{ACCESS}::ReadOnly }}) {{
            Ok(file) => return -37i32, Err(_) => return -9i32,
        }} }}",
    );
    assert_unsupported(&forged);
    let body = syn::parse_str(&source()).unwrap();
    assert!(direct_acquisition_exit(&body, 0, &"a".repeat(64)).is_none());
}
