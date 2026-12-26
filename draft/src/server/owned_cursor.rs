//! Replay before admission and emission. Each exit moves or drops every
//! initialized owner exactly once. No shape admits a user-defined call.
use super::{byte_reservation, native, unified_source, validation, Package, Result};
use llmlang_spg::{
    named_function_text::owned_cursor::{self, Operation},
    FunctionSignature,
};
use serde_json::Value;
use syn::{parse_quote, Block, Ident};

pub(super) fn check_row(
    package: &Package,
    row: &Value,
    declaration: &FunctionSignature,
) -> Result<Operation> {
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing byte cursor contract"))?;
    byte_reservation::check_contract(
        package,
        contract,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    let text = serde_json::from_value::<llmlang_spg::named_function_text::NamedFunctionText>(
        row["named_text"].clone(),
    )?;
    let (printed, body, op) = owned_cursor::author(&text.text, declaration).map_err(validation)?;
    if printed != text || body != unified_source::decode_row(package, row)? {
        return Err(validation(
            "named byte cursor differs from the checked body",
        ));
    }
    Ok(op)
}

pub(super) fn check_intrinsics(
    package: &Package,
    catalog: &native::Catalog,
    op: &Operation,
) -> Result<()> {
    let calls: &[&str] = match op {
        Operation::Choose => &[
            native::ITERATOR_INTO_ITER,
            native::ITERATOR_FROM_FN,
            "allocation::pop",
        ],
        Operation::Transfer => &[
            "allocation::try_values",
            "allocation::pop",
            "allocation::push",
        ],
        Operation::Pop => &["allocation::pop"],
        Operation::Reverse => &[native::ITERATOR_FROM_FN, "allocation::pop"],
        Operation::ForwardAllocation | Operation::ForwardVector | Operation::ForwardArray(_) => {
            &[native::ITERATOR_INTO_ITER]
        }
    };
    for call in calls {
        if !native::collection_operation_is_intrinsic(
            call,
            &package.manifest.language_version,
            catalog,
        ) {
            return Err(validation(format!(
                "byte cursor requires unshadowed {call}"
            )));
        }
    }
    Ok(())
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    declaration: &FunctionSignature,
    catalog: &native::Catalog,
) -> Result<Block> {
    let op = check_row(package, row, declaration)?;
    check_intrinsics(package, catalog, &op)?;
    // Transfer the initialized Vec, never the spare capacity. Rust drops
    // the remaining prefix/suffix and storage even on early cursor drop.
    let input = |index: usize| -> Result<Ident> {
        let input: Ident = syn::parse_str(
            declaration.typed["parameters"][index]["name"]
                .as_str()
                .ok_or_else(|| validation("missing byte cursor parameter"))?,
        )
        .map_err(validation)?;
        Ok(input)
    };
    Ok(match op {
        Operation::Choose => {
            let (left, right, take_left) = (input(0)?, input(1)?, input(2)?);
            // One opaque native return type for both constructors. Select
            // before capture so the unchosen owner dies at function exit.
            parse_quote!({
                let (left,right,take_left) = (#left,#right,#take_left);
                let first = ::core::iter::IntoIterator::into_iter(crate::llmlang_allocation_into_values(left));
                let mut state = right;
                let last = ::core::iter::from_fn(move || crate::llmlang_allocation_pop(&mut state));
                let mut selected = if take_left { Ok(first) } else { Err(last) };
                Ok(::core::iter::from_fn(move || match &mut selected {
                    Ok(cursor) => ::core::iter::Iterator::next(cursor),
                    Err(cursor) => ::core::iter::Iterator::next(cursor),
                }))
            })
        }
        Operation::Transfer => {
            let (source, capacity, failure, cancel) = (input(0)?, input(1)?, input(2)?, input(3)?);
            // Keep the pending owner in its own drop scope until the
            // match. The cancellation edge drops pending before state.
            parse_quote!({
                let (mut state, capacity, failure, cancel) = (#source,#capacity,#failure,#cancel);
                let pending = crate::llmlang_allocate_values::<u8>(capacity as usize);
                Ok(if cancel { Err(failure) } else {
                    match pending {
                        Some(mut output) => match crate::llmlang_allocation_pop(&mut state) {
                            Some(item) => match crate::llmlang_allocation_push(&mut output,item) {
                                Ok(()) => Ok(output),
                                Err(rejected) => Err(rejected),
                            },
                            None => Err(failure),
                        },
                        None => Err(failure),
                    }
                })
            })
        }
        Operation::ForwardArray(bytes) => parse_quote!({
            Ok(::core::iter::IntoIterator::into_iter([#(#bytes),*]))
        }),
        Operation::Pop => {
            let input = input(0)?;
            parse_quote!({ Ok(crate::llmlang_allocation_pop(#input)) })
        }
        Operation::ForwardAllocation => {
            let input = input(0)?;
            parse_quote!({
                Ok(::core::iter::IntoIterator::into_iter(crate::llmlang_allocation_into_values(#input)))
            })
        }
        Operation::ForwardVector => {
            let input = input(0)?;
            parse_quote!({ Ok(::core::iter::IntoIterator::into_iter(#input)) })
        }
        Operation::Reverse => {
            let input = input(0)?;
            parse_quote!({
                let mut state = #input;
                Ok(::core::iter::from_fn(move || crate::llmlang_allocation_pop(&mut state)))
            })
        }
    })
}
