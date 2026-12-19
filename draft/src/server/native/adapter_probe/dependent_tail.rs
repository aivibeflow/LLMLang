//! Lower a restored dependent tail-call tree for the native comparison.
use super::*;
use llmlang_spg::{
    canonical_ast::{dependent_call, AstEnvelope, BodyType, BorrowRole, Expression, ScalarType, Statement},
    named_function_text::NamedFunctionText,
    FunctionSignature,
};

struct Binding {
    signature: FunctionSignature,
    symbol: syn::Ident,
}

/// Resolve each exact requirement and type-check its operands before emission.
fn emit(
    body: &AstEnvelope, signature: &FunctionSignature, links: &BTreeMap<PackageCall, Binding>,
) -> Result<TokenStream> {
    dependent_call::check_prototypes(&body.body, signature, |reference| {
        links.get(reference).map(|binding| binding.signature.clone())
            .ok_or_else(|| llmlang_spg::Error::Invalid("missing exact dependent native link".into()))
    }).map_err(validation)?;
    let parameters: Vec<_> = (0..body.body.parameters.len()).map(|index| format_ident!("arg_{index}")).collect();
    let types = body.body.parameters.iter().map(|ty| match ty {
        BodyType::DependentBytes { role: BorrowRole::Shared, .. } => Ok(quote!(&[u8])),
        BodyType::DependentBytes { role: BorrowRole::Exclusive, .. } => Ok(quote!(&mut [u8])),
        BodyType::Scalar(ScalarType::Bool) => Ok(quote!(bool)),
        BodyType::Scalar(ScalarType::U32) => Ok(quote!(u32)),
        BodyType::Scalar(ScalarType::Usize) => Ok(quote!(usize)),
        _ => Err(validation("unsupported dependent native comparison parameter")),
    }).collect::<Result<Vec<_>>>()?;
    if body.body.result != BodyType::Scalar(ScalarType::I64) {
        return Err(validation("unsupported dependent native comparison result"));
    }
    let tail = emit_branch(&body.body.statements, &parameters, links)?;
    Ok(quote!(fn transfer(#(#parameters: #types),*) -> i64 { #tail }))
}

/// Emit the checked Boolean arms and preserve the selected operand order.
fn emit_branch(
    statements: &[Statement], parameters: &[syn::Ident], links: &BTreeMap<PackageCall, Binding>,
) -> Result<TokenStream> {
    let binding = |expr: &Expression| match expr {
        Expression::Binding { id } => parameters.get(*id as usize)
            .ok_or_else(|| validation("dependent native argument out of scope")),
        _ => Err(validation("expected a direct dependent native argument")),
    };
    match statements {
        [Statement::If { condition, then_branch, else_branch }] => {
            let condition = match condition {
                Expression::Bool { value } => quote!(#value),
                condition => { let name = binding(condition)?; quote!(#name) }
            };
            let then_branch = emit_branch(then_branch, parameters, links)?;
            let else_branch = emit_branch(else_branch, parameters, links)?;
            Ok(quote!(if #condition { #then_branch } else { #else_branch }))
        }
        [Statement::Return { value: Expression::PackageCall { reference, arguments, .. } }] => {
            let symbol = &links.get(reference).ok_or_else(|| validation("missing exact dependent native link"))?.symbol;
            let arguments = arguments.iter().map(binding).collect::<Result<Vec<_>>>()?;
            Ok(quote!(#symbol(#(#arguments),*)))
        }
        _ => Err(validation("unsupported dependent native tail")),
    }
}

/// Build the comparison caller around the selected offline syscall wrappers.
/// The bridges give the raw words their checked slice and descriptor types.
pub(super) fn comparison(
    provider: &Program, io: &BTreeMap<String, (syn::Ident, String, String)>,
) -> Result<TokenStream> {
    let mut package = provider.package();
    let mut links = BTreeMap::new();
    let mut bridges = TokenStream::new();
    for (name, (wrapper, _, contract)) in io {
        let (kind, slice, pointer) = match name.as_str() {
            "read" => ("WriteBuffer", quote!(&mut [u8]), quote!(bytes.as_mut_ptr())),
            "write" => ("ReadBuffer", quote!(&[u8]), quote!(bytes.as_ptr())),
            _ => return Err(validation("unexpected dependent I/O provider")),
        };
        let signature = llmlang_spg::parse_authored_function_signature(&package.manifest,
            &format!("(fd: U32, bytes: {kind}<n>, n: USize) -> I64"), |_| unreachable!(),
        ).map_err(validation)?;
        let function_signature_hash = package.stage_function_signature(&signature.typed).map_err(validation)?;
        let qualified_interface = format!("syscalls.{name}");
        let required_interface_hash = llmlang_spg::semantic_identity::interface_hash(
            &qualified_interface, contract, &function_signature_hash,
        ).map_err(validation)?;
        let symbol = format_ident!("{}_borrow", wrapper);
        bridges.extend(quote! {
            fn #symbol(fd: u32, bytes: #slice, count: usize) -> i64 {
                assert!(count <= bytes.len());
                unsafe { #wrapper(fd as usize, #pointer as usize, count) }
            }
        });
        links.insert(PackageCall {
            package_slot: "syscalls".into(), qualified_interface, required_interface_hash,
            required_contract_hash: contract.clone(), function_signature_hash,
        }, Binding { signature, symbol });
    }

    let signature = llmlang_spg::parse_authored_function_signature(&package.manifest,
        "(dst: WriteBuffer<n>, input: ReadBuffer<n>, n: USize, pick_read: Bool, fd: U32) -> I64",
        |_| unreachable!(),
    ).map_err(validation)?;
    let mut requirements: Vec<_> = links.keys().cloned().collect();
    requirements.sort_by(|left, right| left.qualified_interface.cmp(&right.qualified_interface));
    let text: NamedFunctionText = serde_json::from_value(json!({
        "version": 1,
        "text": "{\n    if pick_read {\n        syscalls::read(fd, dst, n)\n    } else {\n        syscalls::write(fd, input, n)\n    }\n}",
        "scalar_signature": llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?,
        "package_references": requirements,
    }))?;
    let body = text.dependent_comparison_body(&signature, |reference| {
        links.get(reference).map(|binding| binding.signature.clone())
            .ok_or_else(|| llmlang_spg::Error::Invalid("unexpected dependent comparison requirement".into()))
    }).map_err(validation)?;
    let caller = emit(&body, &signature, &links)?;
    assert!(emit(&body, &signature, &BTreeMap::new()).is_err());
    let read = &requirements[0];
    let removed = links.remove(read).expect("comparison read link");
    let write = &requirements[1];
    links.insert(read.clone(), Binding {
        signature: links[write].signature.clone(), symbol: removed.symbol,
    });
    assert!(emit(&body, &signature, &links).is_err());
    Ok(quote!(#bridges #caller))
}
