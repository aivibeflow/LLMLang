//! U018 source-to-native evidence for the archived table-driven renderers.
use super::{
    bootstrap_calls, callable_source,
    bootstrap_lengths::WIRE_FIELD,
    bootstrap_path::{self, EXTEND, PUSH, TO_VEC},
    bootstrap_projector_equivalence::historical_body,
    framing_projection::{emitted, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{ScalarBody, ScalarType};
use quote::{quote, ToTokens};
use syn::{parse_quote, visit_mut::VisitMut, Expr, Lit, Stmt};

mod cardinality;
mod values;

// The third column counts all outgoing provider obligations, including the
// clone, append and push operations shared by the renderers.
const RENDERERS: [(&str, usize, usize); 10] = [
    ("0fbbeeabeabd11017d2640e4bb32e29928d3ea0554ce2b1513a63c31b33b9f36", 1, 9),
    ("511e67e98575eefc489ce9ea3fa2beeb8730faf80ee4dcd915c58c521a4567a7", 1, 10),
    ("6ec7526b361df0cad58bdd6a350814334d4e02b98e0ff25e43afc42c69525b3d", 2, 10),
    ("8004ea00af9376696ddb97a1fee110d4542e400ea646e36dbc8674966e33e3f9", 1, 9),
    ("877d265053498029f6b2e3b1a661ab31fc84e0d6576ade70ad894098e544b133", 1, 8),
    ("970249afa0cc164d0e6f6d4d260c991fb473a52f76d3c1ec86bb5eaa5802bc2d", 1, 10),
    ("a81e2688e986d4fb3f5e6231acfa386e11533b524aba594566cc6382cc368852", 2, 8),
    ("e2c7a5f268e8edd90d5ef82444f6c88853fee71124074b6cd5c3eeed6a3539ba", 1, 9),
    ("f3e694fc1aa6ad3ea887f2b4cec91a748f38460ad4edbe0246f1fed9909e4178", 1, 9),
    ("f899d4d0f546ef147a542a47e810b045afe3d1ac9988d143f0e9d284b5b8c26a", 1, 9),
];

/// Restore only primitive type names changed by the historical Rust emitter.
struct HistoricalTypes;

impl VisitMut for HistoricalTypes {
    fn visit_type_path_mut(&mut self, ty: &mut syn::TypePath) {
        if ty.qself.is_none() {
            if let Some(name) = ty.path.get_ident() {
                let historical = match name.to_string().as_str() {
                    "u8" => Some("U8"),
                    "u64" => Some("U64"),
                    _ => None,
                };
                if let Some(historical) = historical {
                    ty.path.segments[0].ident = syn::Ident::new(historical, name.span());
                }
            }
        }
        syn::visit_mut::visit_type_path_mut(self, ty);
    }
}

/// Read an immutable literal table from its checked declaration.
fn literal_table<'a>(block: &'a syn::Block, slot: usize, name: &str) -> Result<&'a syn::ExprArray> {
    let Some(Stmt::Local(table)) = block.stmts.get(slot) else {
        return Err(validation(format!("missing renderer table: {name}")));
    };
    let (syn::Pat::Ident(binding), Some(initializer)) = (&table.pat, &table.init) else {
        return Err(validation(format!("invalid renderer table binding: {name}")));
    };
    let Expr::Array(array) = initializer.expr.as_ref() else {
        return Err(validation(format!("renderer table must be a literal array: {name}")));
    };
    if binding.ident != name || binding.mutability.is_some()
        || binding.by_ref.is_some() || binding.subpat.is_some() || !table.attrs.is_empty()
        || initializer.diverge.is_some() || !array.attrs.is_empty() || array.elems.is_empty()
    {
        return Err(validation(format!("changed renderer table declaration: {name}")));
    }
    Ok(array)
}

/// Read the renderer's first direct loop at the specified nesting level.
fn first_loop(block: &syn::Block) -> Result<&syn::ExprWhile> {
    block.stmts.iter().find_map(|stmt| match stmt {
        Stmt::Expr(Expr::While(scan), None) => Some(scan),
        _ => None,
    }).ok_or_else(|| validation("missing renderer loop"))
}

/// Read the literal tuple table under its original guarded positional access.
fn widths(block: &syn::Block) -> Result<Vec<[u8; 3]>> {
    let array = literal_table(block, 2, "widths")?;
    let scan = first_loop(block)?;
    if !scan.attrs.is_empty() || scan.label.is_some()
        || scan.cond.to_token_stream().to_string() != quote!(item < slice::len(widths)).to_string()
    {
        return Err(validation("changed renderer tuple selection bound"));
    }
    let expected = [
        quote!(let spec = widths[item];),
        quote!(let key = spec.0;),
        quote!(let kind = spec.1;),
        quote!(let mode = spec.2;),
        quote!(let name = names[item];),
    ];
    let selection = scan.body.stmts.get(..expected.len())
        .ok_or_else(|| validation("missing renderer tuple field selection"))?;
    if selection.iter().zip(expected).any(|(actual, expected)| {
        actual.to_token_stream().to_string() != expected.to_string()
    }) {
        return Err(validation("changed renderer tuple field selection"));
    }

    array.elems.iter().map(|element| {
        let Expr::Tuple(tuple) = element else {
            return Err(validation("missing renderer schema tuple"));
        };
        if !tuple.attrs.is_empty() || tuple.elems.len() != 3 {
            return Err(validation("renderer schema requires three ordered fields"));
        }
        let mut entry = [0; 3];
        for (field, value) in entry.iter_mut().zip(&tuple.elems) {
            let Expr::Lit(literal) = value else {
                return Err(validation("renderer schema fields must be literals"));
            };
            let Lit::Int(integer) = &literal.lit else {
                return Err(validation("renderer schema fields must be byte integers"));
            };
            if !literal.attrs.is_empty() || integer.suffix() != "u8" {
                return Err(validation("renderer schema fields require explicit u8 types"));
            }
            *field = integer.base10_parse::<u8>().map_err(validation)?;
        }
        Ok(entry)
    }).collect()
}

/// Extract whole shared name literals with one entry for each guarded tuple.
fn names(block: &syn::Block, count: usize) -> Result<Vec<Vec<u8>>> {
    let array = literal_table(block, 3, "names")?;
    if array.elems.len() != count {
        return Err(validation("renderer name table length differs from its tuple table"));
    }
    array.elems.iter().map(|element| {
        let Expr::Reference(reference) = element else {
            return Err(validation("renderer name requires a shared literal view"));
        };
        let Expr::Index(index) = reference.expr.as_ref() else {
            return Err(validation("renderer name requires a whole literal slice"));
        };
        if reference.mutability.is_some() || !reference.attrs.is_empty() || !index.attrs.is_empty()
            || index.index.to_token_stream().to_string() != quote!(..).to_string()
        {
            return Err(validation("changed renderer name slice extent or role"));
        }
        let Expr::Lit(literal) = index.expr.as_ref() else {
            return Err(validation("renderer name must be a byte string"));
        };
        let Lit::ByteStr(bytes) = &literal.lit else {
            return Err(validation("renderer name must be a byte string"));
        };
        if !literal.attrs.is_empty() || !bytes.suffix().is_empty() {
            return Err(validation("changed renderer name literal"));
        }
        Ok(bytes.value())
    }).collect()
}

/// Project bounds-checked length and byte observations for the literal names.
fn project_names(package: &Package, names: &[Vec<u8>]) -> Result<[ScalarBody; 2]> {
    let mut bytes = Vec::new();
    let mut offsets = vec![0];
    for name in names {
        bytes.extend_from_slice(name);
        offsets.push(bytes.len());
    }
    let offsets = offsets.into_iter().map(proc_macro2::Literal::usize_suffixed);
    let count = proc_macro2::Literal::usize_suffixed(names.len());
    let setup = quote! {
        let offsets = [#(#offsets),*];
        if position >= #count { return None; }
        let start = offsets[position];
        let length = offsets[position + 1] - start;
    };
    let byte_lookup = if bytes.is_empty() {
        quote!({ None })
    } else {
        let content = bytes.into_iter().map(proc_macro2::Literal::u8_suffixed);
        quote!({
            #setup
            if offset >= length { return None; }
            let bytes = [#(#content),*];
            Some(bytes[start + offset])
        })
    };
    let project = |signature, source: proc_macro2::TokenStream| {
        let signature = llmlang_spg::parse_function_signature(&package.manifest, signature)
            .map_err(validation)?;
        callable_source::project_with_imports(
            package, signature, &source.to_string(), &Default::default(),
        )
    };
    Ok([
        project("(position: Usize) -> Option<Usize>", quote!({ #setup Some(length) }))?,
        project("(position: Usize, offset: Usize) -> Option<U8>", byte_lookup)?,
    ])
}

/// Compare typed name lookups, including empty entries and invalid positions.
fn check_names(package: &Package, historical: &[Vec<u8>], stored: &[Vec<u8>]) -> Result<()> {
    use super::float_oracle::{run, Outcome, Value};

    let old = project_names(package, historical)?;
    let new = project_names(package, stored)?;
    for (prior, candidate) in old.iter().zip(&new) {
        if prior.body_hash().map_err(validation)? != candidate.body_hash().map_err(validation)? {
            return Err(validation("archived renderer name projection changed"));
        }
    }
    let evaluate = |body: &ScalarBody, arguments: &[Value], expected: Option<Value>| -> Result<()> {
        let actual = run(body, arguments, &Default::default())
            .map_err(|error| validation(format!("renderer name oracle refused: {error:?}")))?;
        if actual != Outcome::Returned(Value::OptionValue(expected.map(Box::new))) {
            return Err(validation(format!("changed renderer name observation at {arguments:?}")));
        }
        Ok(())
    };
    let index = |value: u64| Value::Integer(ScalarType::Usize, i128::from(value));
    let positions = (0..stored.len() as u64).chain([stored.len() as u64, u64::MAX]);
    for position in positions {
        let name = usize::try_from(position).ok().and_then(|position| stored.get(position));
        evaluate(&old[0], &[index(position)], name.map(|bytes| index(bytes.len() as u64)))?;
        let length = name.map_or(0, |name| name.len() as u64);
        for offset in (0..length).chain([length, u64::MAX]) {
            let byte = if offset < length {
                name.and_then(|name| name.get(offset as usize)).copied()
            } else {
                None
            };
            evaluate(
                &old[1], &[index(position), index(offset)],
                byte.map(|byte| Value::Integer(ScalarType::U8, i128::from(byte))),
            )?;
        }
    }
    Ok(())
}

/// Lower the three constant columns to guarded lookups in fixed U8 arrays.
fn project_widths(package: &Package, rows: &[[u8; 3]]) -> Result<[ScalarBody; 3]> {
    let signature = llmlang_spg::parse_function_signature(
        &package.manifest, "(position: Usize) -> Option<U8>",
    ).map_err(validation)?;
    let project = |column: usize| {
        let elements = rows.iter().map(|entry| proc_macro2::Literal::u8_suffixed(entry[column]));
        let source = quote!({
            let values = [#(#elements),*];
            if position >= slice::len(values) { return None; }
            Some(values[position])
        });
        callable_source::project_with_imports(
            package, signature.clone(), &source.to_string(), &Default::default(),
        )
    };
    Ok([project(0)?, project(1)?, project(2)?])
}

/// Compare the partial typed projections and observe the schema table entries.
fn check_schema_tables(package: &Package, archive: &syn::Block, stored: &syn::Block) -> Result<()> {
    use super::float_oracle::{run, Outcome, Value};

    let tuples = widths(stored)?;
    let archived_tuples = widths(archive)?;
    check_names(package, &names(archive, archived_tuples.len())?, &names(stored, tuples.len())?)?;
    let historical = project_widths(package, &archived_tuples)?;
    let candidate = project_widths(package, &tuples)?;
    for (column, (old, new)) in historical.iter().zip(&candidate).enumerate() {
        if old.body_hash().map_err(validation)? != new.body_hash().map_err(validation)? {
            return Err(validation("archived schema column projection changed"));
        }
        let positions = (0..tuples.len() as u64).chain([tuples.len() as u64, u64::MAX]);
        for position in positions {
            let expected = if position < tuples.len() as u64 {
                let [key, kind, mode] = tuples[position as usize];
                let byte = match column {
                    0 => key,
                    1 => kind,
                    _ => mode,
                };
                Some(Box::new(Value::Integer(ScalarType::U8, i128::from(byte))))
            } else {
                None
            };
            let actual = run(old, &[Value::Integer(ScalarType::Usize, i128::from(position))], &Default::default())
                .map_err(|error| validation(format!("schema column oracle refused: {error:?}")))?;
            if actual != Outcome::Returned(Value::OptionValue(expected)) {
                return Err(validation(format!("changed schema column {column} at {position}")));
            }
        }
    }
    Ok(())
}

/// Cut the scalar state updates out of the checked provider and rendering boundaries.
fn project_scan(package: &Package, block: &syn::Block) -> Result<[ScalarBody; 4]> {
    let scan = first_loop(&first_loop(block)?.body)?;
    if scan.label.is_some() || !scan.attrs.is_empty()
        || scan.cond.to_token_stream().to_string() != quote!(cursor < slice::len(input) && mode != 5).to_string()
    {
        return Err(validation("changed renderer wire scan guard"));
    }
    let [reader, invalid, read_tag, descending, previous, start, number, end, matching, advance] =
        scan.body.stmts.as_slice()
    else {
        return Err(validation("changed renderer wire scan statements"));
    };
    let contract = bootstrap_path::CONTRACT;
    let expected = [
        (reader, quote!(let field = call(#WIRE_FIELD, #contract, input, cursor);)),
        (invalid, quote!(if field == 0 { return stdlib::to_vec(&b""[..]); })),
        (descending, quote!(if tag < previous { return stdlib::to_vec(&b""[..]); })),
        (previous, quote!(previous = tag;)),
        (end, quote!(let end = if tag & 7 == 2 { start + (number as Usize) } else { start };)),
        (advance, quote!(cursor = end;)),
    ];
    if expected.into_iter().any(|(actual, expected)| {
        actual.to_token_stream().to_string() != expected.to_string()
    }) {
        return Err(validation("changed renderer field reader, refusal or cursor update"));
    }
    let Stmt::Expr(Expr::If(matching), None) = matching else {
        return Err(validation("missing renderer matching-field branch"));
    };
    if matching.else_branch.is_some() || !matching.attrs.is_empty()
        || matching.cond.to_token_stream().to_string() != quote!(tag == key).to_string()
        || !matching.then_branch.stmts.first().is_some_and(|stmt| {
            stmt.to_token_stream().to_string() == quote!(accounted += end - cursor;).to_string()
        })
    {
        return Err(validation("changed renderer byte accounting"));
    }
    let [_, entry, .., terminal, result] = block.stmts.as_slice() else {
        return Err(validation("missing renderer length boundary"));
    };
    if entry.to_token_stream().to_string()
        != quote!(if slice::len(input) > 32768 { return stdlib::to_vec(&b""[..]); }).to_string()
        || terminal.to_token_stream().to_string()
            != quote!(if accounted != slice::len(input) { return stdlib::to_vec(&b""[..]); }).to_string()
        || result.to_token_stream().to_string() != "output"
    {
        return Err(validation("changed renderer entry or final accounting check"));
    }
    let project = |signature, source: proc_macro2::TokenStream| {
        let signature = llmlang_spg::parse_function_signature(&package.manifest, signature)
            .map_err(validation)?;
        callable_source::project_with_imports(
            package, signature, &source.to_string(), &Default::default(),
        )
    };
    let step = quote! {
        if cursor >= length || mode == 5 || field == 0 { return None; }
        #read_tag
        if tag < previous { return None; }
        #start
        #number
        let mut end = start;
        if tag & 7u8 == 2 { end += number as Usize; }
    };
    Ok([
        project("(length: Usize, cursor: Usize, mode: U8, field: U64, previous: U8) -> Option<Usize>",
            quote!({ #step Some(end) }))?,
        project("(length: Usize, cursor: Usize, mode: U8, field: U64, previous: U8) -> Option<U8>",
            quote!({ #step Some(tag) }))?,
        project("(length: Usize, cursor: Usize, mode: U8, field: U64, previous: U8, key: U8, accounted: Usize) -> Option<Usize>",
            quote!({
                #step
                let mut total = accounted;
                if tag == key { total += end - cursor; }
                Some(total)
            }))?,
        project("(length: Usize, accounted: Usize) -> Bool",
            quote!({ length <= 32768 && accounted == length }))?,
    ])
}

/// Compare typed scan fragments under the exact archived field-reader boundary.
fn check_scan(package: &Package, archive: &syn::Block, stored: &syn::Block) -> Result<()> {
    use super::float_oracle::{run, Outcome, Value};
    use ScalarType::{Usize, U64, U8};

    let old = project_scan(package, archive)?;
    let new = project_scan(package, stored)?;
    for (historical, candidate) in old.iter().zip(&new) {
        if historical.body_hash().map_err(validation)? != candidate.body_hash().map_err(validation)? {
            return Err(validation("changed renderer scan projection"));
        }
    }
    let check = |body: &ScalarBody, args: &[Value], result: Value| -> Result<()> {
        let actual = run(body, args, &Default::default())
            .map_err(|error| validation(format!("renderer scan oracle refused: {error:?}")))?;
        if actual != Outcome::Returned(result) {
            return Err(validation(format!("renderer scan disagrees at {args:?}: {actual:?}")));
        }
        Ok(())
    };
    let usize_value = |value| Value::Integer(Usize, value);
    let byte = |value| Value::Integer(U8, value);
    // Tuples encode a reader result with explicit little-endian layout.
    let size_field = u64::from_le_bytes([10, 6, 0, 3, 0, 0, 0, 0]);
    let varint = u64::from_le_bytes([8, 6, 0, 0, 0, 0, 0, 0]);
    for (length, mode, field, previous, key, expected) in [
        (9, 1, size_field, 10, 10, Some((9, 10, 8))),
        (9, 1, size_field, 8, 18, Some((9, 10, 3))),
        (9, 1, varint, 0, 8, Some((6, 8, 5))),
        (9, 1, size_field, 11, 10, None),
        (9, 1, 0, 0, 10, None),
        (9, 5, size_field, 0, 10, None),
        (4, 1, size_field, 0, 10, None),
    ] {
        let args = [
            usize_value(length), usize_value(4), byte(mode),
            Value::Integer(U64, i128::from(field)), byte(previous),
        ];
        let option = |value: Option<Value>| Value::OptionValue(value.map(Box::new));
        check(&old[0], &args, option(expected.map(|(end, _, _)| usize_value(end))))?;
        check(&old[1], &args, option(expected.map(|(_, tag, _)| byte(tag))))?;
        let args = [args.as_slice(), &[byte(key), usize_value(3)]].concat();
        check(&old[2], &args, option(expected.map(|(_, _, total)| usize_value(total))))?;
    }
    for (length, accounted, expected) in [
        (0, 0, true), (32768, 32768, true), (32769, 32769, false),
        (9, 8, false), (9, 10, false),
    ] {
        check(&old[3], &[usize_value(length), usize_value(accounted)], Value::Bool(expected))?;
    }
    Ok(())
}

/// Check complete source correspondence with exact bindings and direct pins.
pub(super) fn check(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<()> {
    let imports = bootstrap_calls::verification_vectors(package)?;
    for (id, callers, providers) in RENDERERS {
        bootstrap_path::check_private(
            package, bootstrap, OWNER, id, "(input: ByteSlice, prefix: ByteSlice) -> ByteVec",
            callers, providers,
        )?;
        for (pin, name, signature) in [
            (TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>"),
            (EXTEND, "stdlib.extend_from_slice", "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit"),
            (PUSH, "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit"),
        ] {
            if bootstrap_path::requirement(bootstrap, id, pin, name, signature)? != imports[name] {
                return Err(validation(format!("changed renderer package requirement: {id} {name}")));
            }
        }
        let mut direct = Vec::new();
        for edge in &bootstrap.output.calls[id] {
            if edge.binding.is_none() {
                let callee = edge.callee_impl_hash.as_str();
                if !bootstrap_path::direct(bootstrap, id, callee) {
                    return Err(validation(format!("changed renderer direct call: {id} {callee}")));
                }
                let row = &package.tables["functions"][callee];
                let signature = package.function_signature(row).map_err(validation)?;
                let parameters = signature.typed["parameters"].as_array()
                    .ok_or_else(|| validation("missing renderer callee parameters"))?;
                direct.push((callee, parameters.len()));
            }
        }
        let symbol = native::source_symbol(id);
        let item = emitted(file, symbol.clone())?;
        let head: syn::Signature = parse_quote!(fn #symbol(input: &[u8], prefix: &[u8]) -> Vec<u8>);
        if item.sig.to_token_stream().to_string() != head.to_token_stream().to_string() {
            return Err(validation(format!("changed renderer signature: {id}")));
        }
        let source = package.tables["functions"][id]["canonical_body"].as_str()
            .ok_or_else(|| validation("missing renderer source"))?;
        let stored: syn::Block = syn::parse_str(source).map_err(validation)?;
        let mut archive = historical_body(item, &direct)?;
        HistoricalTypes.visit_block_mut(&mut archive);
        check_schema_tables(package, &archive, &stored)?;
        check_scan(package, &archive, &stored)?;
        cardinality::check(package, &archive, &stored)?;
        values::check(package, &archive, &stored)?;
        let stored = stored.to_token_stream().to_string();
        let archive = archive.to_token_stream().to_string();
        if archive != stored {
            let offset = archive.bytes().zip(stored.bytes()).take_while(|(a, b)| a == b).count();
            return Err(validation(format!("changed renderer body: {id} at byte {offset}")));
        }
    }
    Ok(())
}

/// Refuse changes to a schema table and to the bounded frame scan.
#[test]
fn archived_schema_renderers_keep_tables_and_bounds() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};
    use std::path::Path;

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    check(&package, &bootstrap, &file)?;
    let symbol = native::source_symbol(RENDERERS[0].0);
    for (before, after) in [
        ("32768", "32769"),
        ("18_u8 , 10_u8 , 1_u8", "18_u8 , 10_u8 , 0_u8"),
        ("let key = spec . 0", "let key = spec . 1"),
        ("let name = names [item]", "let name = names [0]"),
        ("b\"clause\"", "b\"clauses\""),
        ("tag < previous", "tag <= previous"),
        ("accounted += end - cursor", "accounted += end - start"),
        ("cursor = end", "cursor = start"),
        ("if mode == 1", "if mode == 0"),
        ("mode != 2 && mode != 3", "mode != 2 || mode != 3"),
        ("numeric > 4294967295", "numeric >= 4294967295"),
        ("shift >= 35", "shift > 35"),
    ] {
        let mut file = file.clone();
        let item = file.items.iter_mut().find_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
            _ => None,
        }).expect("emitted schema renderer");
        let original = item.block.to_token_stream().to_string();
        let changed = original.replacen(before, after, 1);
        assert_ne!(original, changed, "{before}");
        item.block = Box::new(syn::parse_str(&changed).map_err(validation)?);
        assert!(check(&package, &bootstrap, &file).is_err(), "{before}");
    }
    Ok(())
}

/// Check independently specified outputs for scalar and repeated string fields.
#[test]
fn archived_schema_renderers_observe_wire_order_and_cardinality() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let trap = native::source_symbol(RENDERERS[4].0);
    let text = native::source_symbol(RENDERERS[6].0);
    let witness = quote! {
        #[test]
        fn renderer_examples() {
            let prefix = b"prefix:";
            assert_eq!(#trap(b"\x0a\x04trap", prefix),
                br#"prefix:{"kind":"trap"}"#);
            assert_eq!(#trap(b"\x0a\x04trap\x12\x02id", prefix),
                br#"prefix:{"kind":"trap","trap_implementation_hash":"id"}"#);
            assert_eq!(#text(b"\x0a\x05paper", prefix),
                br#"prefix:{"sources":[],"text":"paper"}"#);
            assert_eq!(#text(b"\x0a\x05paper\x12\x06manual\x12\x05proof", prefix),
                br#"prefix:{"sources":["manual","proof"],"text":"paper"}"#);
            assert_eq!(#text(b"\x0a\x02\n\"", prefix),
                br#"prefix:{"sources":[],"text":"\n\""}"#);

            for invalid in [
                b"".as_slice(), b"\x12\x02id", b"\x0a\x04tra",
                b"\x0a\x01a\x0a\x01b", b"\x12\x01a\x0a\x01b",
                b"\x0a\x01a\x1a\x01b", b"\x0a\x01\xff",
            ] {
                assert!(#trap(invalid, prefix).is_empty());
                assert!(#text(invalid, prefix).is_empty());
            }
            assert!(#trap(&[0; 32769], prefix).is_empty());
            assert!(#text(&[0; 32769], prefix).is_empty());
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("renderers.rs");
    let binary = directory.path().join("renderers");
    std::fs::write(&source, format!("{}\n{witness}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("renderer_examples").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
