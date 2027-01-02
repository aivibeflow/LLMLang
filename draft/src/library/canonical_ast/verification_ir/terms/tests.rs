use super::*;
use crate::canonical_ast::{AstEnvelope, Comparison, Expression, Statement};
use sha2::{Digest, Sha256};

fn subject() -> Result<(AstEnvelope, crate::FunctionSignature)> {
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let signature = crate::parse_function_signature(
        &manifest, "(bytes: ByteSlice, needle: U8) -> Option<USize>",
    )?;
    let ast = AstEnvelope {
        encoding_version: crate::canonical_ast::AST_ENCODING_VERSION,
        body: crate::named_function_text::byte_search_body(),
    };
    Ok((AstEnvelope::decode(&serde_json::to_vec(&ast)?)?, signature))
}

const TARGET: (&str, &str) = ("x86_64", "linux");

#[test]
fn ordinary_typed_scan_and_changed_comparison() -> Result<()> {
    let (mut ast, signature) = subject()?;
    let reference = scan::project(&ast, &signature, TARGET)?;
    assert_eq!(
        reference.phases,
        ["usize", "init", "read", "return", "usize", "usize", "preserve", "progress", "exit"]
    );
    let bytes = reference.obligation.encode()?;
    assert_eq!(Obligation::decode(&bytes)?, reference.obligation);
    // Digests of the canonical common terms independently produced by
    // 2f03aa28e6963e6e6bf0e966c0dda6f72aca39ca from the retained ordinary
    // reference and wrong_comparison inputs. Neither is a proof.
    assert_eq!(
        hex::encode(Sha256::digest(&bytes)),
        "35a48508cd21ee08d138e7412329046809d59be88d9b6ea2cd278f222d9da399"
    );
    let Statement::While { body, .. } = &mut ast.body.statements[2] else {
        panic!()
    };
    let Statement::If {
        condition: Expression::Compare { operator, .. },
        ..
    } = &mut body[0]
    else {
        panic!()
    };
    *operator = Comparison::NotEqual;
    let changed = scan::project(&ast, &signature, TARGET)?;
    assert_ne!(reference.digest, changed.digest);
    assert_eq!(
        hex::encode(Sha256::digest(changed.obligation.encode()?)),
        "484e5df0c1827000e799429da1a3d2a36eb38257339968bd5fa05a6f7c61c37f"
    );
    Ok(())
}

#[test]
fn reject_stale_source_and_unsupported_shapes() -> Result<()> {
    let (mut ast, signature) = subject()?;
    assert!(scan::project(&ast, &signature, ("aarch64", "linux")).is_err());
    let mut different = signature.clone();
    different.typed["parameters"][1]["type"] = "U16".into();
    assert!(scan::project(&ast, &different, TARGET).is_err());
    let Statement::While { body, .. } = &mut ast.body.statements[2] else {
        panic!()
    };
    let Statement::If {
        condition: Expression::Compare { left, .. },
        ..
    } = &mut body[0]
    else {
        panic!()
    };
    let Expression::Index { index, .. } = left.as_mut() else {
        panic!()
    };
    **index = Expression::Binding { id: 3 };
    assert!(scan::project(&ast, &signature, TARGET).is_err());
    Ok(())
}

#[test]
fn reject_version_scope_arity_and_noncanonical_bytes() -> Result<()> {
    let (ast, signature) = subject()?;
    let q = scan::project(&ast, &signature, TARGET)?.obligation;
    let text = String::from_utf8(q.encode()?).unwrap();
    for bad in [
        text.replace(VERSION, "llmlang.qf_lia.relational-query/2"),
        text.replace(VERSION, "llmlang.relational-obligation/4"),
        text.replace("violation", "validity"),
        text.replace("Array:BV8", "Array:Int"),
        text.replace("prefix", "and"),
        text.replace("select", "store"),
        text.replace("bound", "symbol"),
        format!(" {text}"),
    ] {
        assert_ne!(bad, text);
        assert!(Obligation::decode(bad.as_bytes()).is_err());
    }
    let slot = Term::apply("bound", Sort::Int, vec![]);
    let eq = Term::apply("eq", Sort::Bool, vec![slot.clone(), slot]);
    let prefix = |body| Term::apply("prefix", Sort::Bool, vec![Term::integer(1), body]);
    assert!(Obligation::new(vec![], vec![], eq.clone()).is_err());
    assert!(Obligation::new(vec![], vec![], prefix(prefix(eq))).is_err());
    Ok(())
}

#[test]
fn check_array_sorts_and_reject_array_equality() -> Result<()> {
    use Sort::*;
    for (array, scalar) in [(Bools, Bool), (Ints, Int), (Bytes, BV8)] {
        let vars = vec![("a".into(), array), ("v".into(), scalar)];
        let a = Term::symbol("a", array);
        let v = Term::symbol("v", scalar);
        let write = Term::apply("store", array, vec![a.clone(), Term::integer(0), v.clone()]);
        let read = Term::apply("select", scalar, vec![write.clone(), Term::integer(0)]);
        Obligation::new(vars.clone(), vec![], Term::apply("eq", Bool, vec![read, v]))?;
        assert!(Obligation::new(vars, vec![], Term::apply("eq", Bool, vec![write, a])).is_err());
    }
    Ok(())
}
